//! Tools that let an AI client see its work and draw with shapes instead of
//! single pixels: preview, reference images, shape/symmetry/outline tools,
//! color ramps and a cleanliness linter.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::canvas::draw;
use crate::canvas::lint::{lint, LintOptions};
use crate::canvas::reference::load_png_pixels;
use crate::canvas::{parse_hex_color, ReferenceImage, RgbaColor, SharedStudioState, StudioState};
use crate::preview::{base64_encode, render_preview, PreviewOptions, ReferenceMode};

use super::handlers::{
    opt_bool, req_i32, req_non_negative_u32, req_str, tool_err, tool_ok, ToolCallContent,
    ToolCallResult,
};
use super::protocol::INVALID_PARAMS;

type ToolResult = Result<(ToolCallResult, bool), (i64, String)>;

pub(super) fn definitions() -> Vec<Value> {
    let int = json!({ "type": "integer" });
    let hex = json!({ "type": "string", "description": "Hex color (#RGB, #RRGGBB, #RRGGBBAA) or 'transparent'" });
    vec![
        json!({
            "name": "preview",
            "description": "SEE the canvas. Returns a PNG image: pixels scaled up with a grid (strong line every 8px), x/y coordinate rulers, and optionally the reference image underneath or side by side. Call this after every few edits and compare against what you intended.",
            "inputSchema": { "type": "object", "properties": {
                "frames": { "type": "string", "enum": ["active", "all"], "default": "active", "description": "'all' shows every animation frame side by side" },
                "frame_index": { "type": "integer", "minimum": 0, "description": "Show this one frame (overrides 'frames')" },
                "scale": { "type": "integer", "minimum": 1, "maximum": 64, "description": "Screen pixels per canvas pixel; auto when omitted" },
                "grid": { "type": "boolean", "default": true },
                "rulers": { "type": "boolean", "default": true },
                "reference": { "type": "string", "enum": ["auto", "off", "under", "side"], "default": "auto", "description": "auto = side by side when a reference is loaded" },
                "background": { "type": "string", "description": "Hex backdrop instead of the transparency checkerboard" },
                "layer": { "type": "string", "description": "Show only this layer instead of the composite" },
                "columns": { "type": "integer", "minimum": 1, "default": 4 }
            }, "required": [] }
        }),
        json!({
            "name": "load_reference",
            "description": "Load a PNG as a locked reference under the canvas (visible in the GUI and in preview, never exported or edited). Returns its size and the colors it uses so you can match them exactly.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "x": int, "y": int,
                "opacity": { "type": "number", "minimum": 0, "maximum": 1, "default": 0.4 },
                "fit": { "type": "boolean", "default": true, "description": "Shrink to fit the canvas and center it (x/y ignored). false = original size at x,y" }
            }, "required": ["path"] }
        }),
        json!({
            "name": "set_reference",
            "description": "Move, fade, show or hide the loaded reference image.",
            "inputSchema": { "type": "object", "properties": {
                "x": int, "y": int,
                "opacity": { "type": "number", "minimum": 0, "maximum": 1 },
                "visible": { "type": "boolean" }
            }, "required": [] }
        }),
        json!({
            "name": "clear_reference",
            "description": "Remove the active canvas underlay reference image.",
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        }),
        json!({
            "name": "add_reference",
            "description": "Embed a reference PNG image into the project's saved Reference Gallery (persisted in .pivxel files) with role/notes/source_url provenance. Optionally pin it under the canvas.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "title": { "type": "string" },
                "role": { "type": "string", "description": "e.g. silhouette, palette, details, mood" },
                "notes": { "type": "string" },
                "source_url": { "type": "string" },
                "swatches": { "type": "array", "items": { "type": "string" } },
                "pin_under_canvas": { "type": "boolean", "default": false },
                "opacity": { "type": "number", "minimum": 0, "maximum": 1, "default": 0.4 }
            }, "required": ["path"] }
        }),
        json!({
            "name": "list_references",
            "description": "List all reference images embedded in the current .pivxel project (title, role, notes, source_url, swatches, size).",
            "inputSchema": { "type": "object", "properties": {}, "required": [] }
        }),
        json!({
            "name": "remove_reference",
            "description": "Remove an embedded reference image from the project's Reference Gallery by zero-based index.",
            "inputSchema": { "type": "object", "properties": {
                "index": { "type": "integer", "minimum": 0 }
            }, "required": ["index"] }
        }),
        json!({
            "name": "pin_reference",
            "description": "Project one of the project's stored Reference Gallery images semi-transparently under the canvas.",
            "inputSchema": { "type": "object", "properties": {
                "index": { "type": "integer", "minimum": 0 },
                "opacity": { "type": "number", "minimum": 0, "maximum": 1, "default": 0.4 }
            }, "required": ["index"] }
        }),
        json!({
            "name": "import_image",
            "description": "Paste a PNG's pixels onto a layer (editable, unlike a reference). Use it to start a variant from an existing sprite.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "x": int, "y": int,
                "layer": { "type": "string", "description": "Target layer; created if missing. Default: active layer" },
                "fit_canvas": { "type": "boolean", "default": false, "description": "Resize the canvas to the image size first" }
            }, "required": ["path"] }
        }),
        json!({
            "name": "draw_map",
            "description": "Paint a block of pixels from text rows, one character per pixel. 'legend' maps characters to colors; '.' and ' ' (and any unmapped char) leave pixels untouched. Easiest way to draw a whole sprite or a detailed part in one call.",
            "inputSchema": { "type": "object", "properties": {
                "x": int, "y": int,
                "rows": { "type": "array", "items": { "type": "string" } },
                "legend": { "type": "object", "additionalProperties": { "type": "string" }, "description": "e.g. {\"k\":\"#1a1c2c\",\"s\":\"#f4b41b\"}" }
            }, "required": ["rows", "legend"] }
        }),
        json!({
            "name": "draw_line",
            "description": "Draw clean 1px lines through a list of points (Bresenham).",
            "inputSchema": { "type": "object", "properties": {
                "points": { "type": "array", "items": { "type": "array", "items": int, "minItems": 2, "maxItems": 2 }, "description": "[[x,y],[x,y],...]" },
                "closed": { "type": "boolean", "default": false },
                "hex": hex
            }, "required": ["points", "hex"] }
        }),
        json!({
            "name": "draw_rect",
            "description": "Draw a rectangle outline (or filled) covering [x, x+w) x [y, y+h).",
            "inputSchema": { "type": "object", "properties": {
                "x": int, "y": int, "w": int, "h": int, "hex": hex,
                "filled": { "type": "boolean", "default": false }
            }, "required": ["x", "y", "w", "h", "hex"] }
        }),
        json!({
            "name": "draw_ellipse",
            "description": "Draw an ellipse/circle inscribed in the box [x, x+w) x [y, y+h), outline (clean 1px, symmetric) or filled.",
            "inputSchema": { "type": "object", "properties": {
                "x": int, "y": int, "w": int, "h": int, "hex": hex,
                "filled": { "type": "boolean", "default": false }
            }, "required": ["x", "y", "w", "h", "hex"] }
        }),
        json!({
            "name": "mirror",
            "description": "Make the active layer symmetric. axis 'x' copies the left half onto the right (reverse=true: right onto left); axis 'y' copies top onto bottom. 'center' = first column/row of the second half; default is the canvas middle (odd sizes keep the middle column).",
            "inputSchema": { "type": "object", "properties": {
                "axis": { "type": "string", "enum": ["x", "y"] },
                "reverse": { "type": "boolean", "default": false },
                "center": int
            }, "required": ["axis"] }
        }),
        json!({
            "name": "flip_layer",
            "description": "Flip the active layer horizontally (axis 'x') or vertically (axis 'y').",
            "inputSchema": { "type": "object", "properties": {
                "axis": { "type": "string", "enum": ["x", "y"] }
            }, "required": ["axis"] }
        }),
        json!({
            "name": "shift_layer",
            "description": "Move the active layer's pixels by (dx, dy). Handy for bobbing/walk-cycle frames.",
            "inputSchema": { "type": "object", "properties": {
                "dx": int, "dy": int,
                "wrap": { "type": "boolean", "default": false }
            }, "required": ["dx", "dy"] }
        }),
        json!({
            "name": "outline",
            "description": "Add a 1px outline around every shape on the active layer. outside=true draws on the surrounding transparent pixels; false recolors the shapes' own edge pixels. diagonal=true also fills diagonal corners.",
            "inputSchema": { "type": "object", "properties": {
                "hex": hex,
                "outside": { "type": "boolean", "default": true },
                "diagonal": { "type": "boolean", "default": false }
            }, "required": ["hex"] }
        }),
        json!({
            "name": "replace_color",
            "description": "Swap every pixel of one exact color for another on the active layer (optionally across all frames). Use for recolors and palette swaps.",
            "inputSchema": { "type": "object", "properties": {
                "from": hex, "to": hex,
                "all_frames": { "type": "boolean", "default": false }
            }, "required": ["from", "to"] }
        }),
        json!({
            "name": "color_ramp",
            "description": "Build a pixel-art shading ramp from one base color: shadows shift toward blue and gain saturation, highlights shift toward yellow. Returns colors ordered dark to light with the base in the middle.",
            "inputSchema": { "type": "object", "properties": {
                "hex": hex,
                "steps": { "type": "integer", "minimum": 2, "maximum": 16, "default": 5 },
                "hue_shift": { "type": "number", "default": 20, "description": "Max hue rotation in degrees at the ends" },
                "contrast": { "type": "number", "default": 0.6, "description": "Total lightness spread, 0..1" },
                "add_to_palette": { "type": "boolean", "default": false }
            }, "required": ["hex"] }
        }),
        json!({
            "name": "shade",
            "description": "Shade flat color areas on the active layer from a light direction, the pixel-art way: pixels within 'width' of each area's edge on the side away from the light get one darker, hue-shifted step; with highlight=true the edge facing the light gets one lighter step. Areas are same-color regions, so draw flat fills and outlines first, then shade. Reuses palette colors when a close one exists; very dark colors (outlines) are skipped unless named in 'only'. One undo step.",
            "inputSchema": { "type": "object", "properties": {
                "light": { "type": "string", "enum": ["top-left", "top", "top-right", "left", "right", "bottom-left", "bottom", "bottom-right"], "default": "top-left" },
                "width": { "type": "integer", "minimum": 1, "maximum": 8, "default": 2, "description": "Shadow band thickness in pixels" },
                "highlight": { "type": "boolean", "default": false },
                "only": { "type": "string", "description": "Shade just this hex color" },
                "skip": { "type": "array", "items": { "type": "string" }, "description": "Hex colors to leave alone" },
                "add_to_palette": { "type": "boolean", "default": true, "description": "Add new shade colors to the palette" }
            }, "required": [] }
        }),
        json!({
            "name": "transform",
            "description": "Rotate, flip or scale the selection, or the whole active layer when nothing is selected, as one undo step. It stays centered where it was. 'rotate' takes any angle in degrees (clockwise) and uses RotSprite-style rotation, so edges stay crisp and no new colors appear; the box grows to fit. 'scale' needs width and height (nearest-neighbor). Give x, y, w, h to select the region first (the selection is kept afterwards, matching the result's new size).",
            "inputSchema": { "type": "object", "properties": {
                "op": { "type": "string", "enum": ["rotate_cw", "rotate_ccw", "rotate_180", "flip_x", "flip_y", "rotate", "scale"] },
                "angle": { "type": "number", "description": "Degrees clockwise, for op 'rotate'" },
                "width": { "type": "integer", "minimum": 1, "description": "New width, for op 'scale'" },
                "height": { "type": "integer", "minimum": 1, "description": "New height, for op 'scale'" },
                "x": int, "y": int, "w": int, "h": int
            }, "required": ["op"] }
        }),
        json!({
            "name": "load_palette",
            "description": "Replace the palette with colors from a .gpl (GIMP/Aseprite), JASC .pal or plain .hex file (one RRGGBB per line, as downloaded from Lospec). Duplicates are dropped. Returns the colors.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" }
            }, "required": ["path"] }
        }),
        json!({
            "name": "save_palette",
            "description": "Write the current palette to a file. Format comes from the extension (.gpl, .pal, anything else = .hex) unless 'format' is given.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "format": { "type": "string", "enum": ["gpl", "pal", "hex"] }
            }, "required": ["path"] }
        }),
        json!({
            "name": "export_gif",
            "description": "Export all frames as a looping animated GIF (frame delay from the document FPS). Keeps exact colors up to 255; pixels under 50% alpha become transparent.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "scale": { "type": "integer", "minimum": 1, "maximum": 8, "default": 1 }
            }, "required": ["path"] }
        }),
        json!({
            "name": "export_cur",
            "description": "Export a frame as a Windows .cur mouse cursor (32-bit with alpha). hotspot_x/hotspot_y is the pixel that clicks, in sprite pixels (0,0 = top-left, e.g. an arrow tip). Scaled size must stay within 256x256; 16x16 at scale 2 is the usual 32x32 cursor.",
            "inputSchema": { "type": "object", "properties": {
                "path": { "type": "string" },
                "hotspot_x": { "type": "integer", "minimum": 0, "default": 0 },
                "hotspot_y": { "type": "integer", "minimum": 0, "default": 0 },
                "scale": { "type": "integer", "minimum": 1, "maximum": 8, "default": 2 },
                "frame_index": { "type": "integer", "minimum": 0 }
            }, "required": ["path"] }
        }),
        json!({
            "name": "lint",
            "description": "Check for pixel-art mistakes: stray pixels, single-pixel specks, L-shaped double corners in 1px lines, semi-transparent pixels, near-duplicate colors and (optionally) colors outside the palette. Returns coordinates and a hint for each.",
            "inputSchema": { "type": "object", "properties": {
                "target": { "type": "string", "enum": ["composite", "layer"], "default": "composite" },
                "frame_index": { "type": "integer", "minimum": 0 },
                "check_palette": { "type": "boolean", "default": false },
                "max_issues": { "type": "integer", "minimum": 1, "default": 60 }
            }, "required": [] }
        }),
    ]
}

pub(super) fn dispatch(name: &str, args: &Map<String, Value>, state: &SharedStudioState) -> Option<ToolResult> {
    Some(match name {
        "preview" => preview(args, state),
        "load_reference" => load_reference(args, state),
        "set_reference" => set_reference(args, state),
        "clear_reference" => clear_reference(state),
        "add_reference" => add_reference(args, state),
        "list_references" => list_references(state),
        "remove_reference" => remove_reference(args, state),
        "pin_reference" => pin_reference(args, state),
        "import_image" => import_image(args, state),
        "draw_map" => draw_map(args, state),
        "draw_line" => draw_line(args, state),
        "draw_rect" => draw_rect(args, state),
        "draw_ellipse" => draw_ellipse(args, state),
        "mirror" => mirror(args, state),
        "flip_layer" => flip_layer(args, state),
        "shift_layer" => shift_layer(args, state),
        "outline" => outline(args, state),
        "replace_color" => replace_color(args, state),
        "color_ramp" => color_ramp(args, state),
        "shade" => shade(args, state),
        "transform" => transform(args, state),
        "load_palette" => load_palette(args, state),
        "save_palette" => save_palette(args, state),
        "export_gif" => export_gif(args, state),
        "export_cur" => export_cur(args, state),
        "lint" => lint_tool(args, state),
        _ => return None,
    })
}

// ---------- helpers ----------

fn lock(state: &SharedStudioState) -> Result<std::sync::MutexGuard<'_, StudioState>, (i64, String)> {
    state.lock().map_err(|_| (INVALID_PARAMS, "StudioState lock poisoned".to_string()))
}

fn opt_i32(args: &Map<String, Value>, key: &str, default: i32) -> Result<i32, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(_) => req_i32(args, key),
    }
}

fn opt_f64(args: &Map<String, Value>, key: &str) -> Result<Option<f64>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_f64()
            .map(Some)
            .ok_or_else(|| (INVALID_PARAMS, format!("Parameter '{}' must be a number", key))),
    }
}

fn opt_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, (i64, String)> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => req_str(args, key).map(Some),
    }
}

fn color(args: &Map<String, Value>, key: &str) -> Result<Result<RgbaColor, String>, (i64, String)> {
    Ok(parse_hex_color(req_str(args, key)?))
}

fn opacity_u8(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Run an undoable edit on the active layer and report how many pixels changed.
fn edit<F>(state: &SharedStudioState, tool: &str, extra: Value, f: F) -> ToolResult
where
    F: FnOnce(&mut crate::canvas::CanvasDocument) -> Result<u32, String>,
{
    let mut g = lock(state)?;
    match g.apply_edit(f) {
        Ok(n) => {
            if n > 0 {
                g.last_mcp_tool = Some(tool.to_string());
            }
            let mut out = json!({ "changed": n, "layer": g.doc.active_layer_ref().name, "frame": g.doc.active_frame });
            if let (Value::Object(o), Value::Object(e)) = (&mut out, extra) {
                o.extend(e);
            }
            Ok((tool_ok(out.to_string()), n > 0))
        }
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn color_summary(pixels: &[RgbaColor], limit: usize) -> Vec<Value> {
    let mut counts: HashMap<RgbaColor, usize> = HashMap::new();
    for p in pixels.iter().filter(|p| p.a > 0) {
        *counts.entry(*p).or_insert(0) += 1;
    }
    let mut v: Vec<(RgbaColor, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_hex().cmp(&b.0.to_hex())));
    v.into_iter().take(limit).map(|(c, n)| json!([c.to_hex(), n])).collect()
}

// ---------- tools ----------

fn preview(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let g = lock(state)?;
    let doc = &g.doc;
    let frames: Vec<usize> = if args.get("frame_index").map_or(false, |v| !v.is_null()) {
        let i = req_non_negative_u32(args, "frame_index")? as usize;
        if i >= doc.frames.len() {
            return Ok((tool_err(format!("Frame index {} out of range (0..{})", i, doc.frames.len())), false));
        }
        vec![i]
    } else {
        match opt_str(args, "frames")?.unwrap_or("active") {
            "all" => (0..doc.frames.len()).collect(),
            "active" => vec![doc.active_frame],
            other => return Ok((tool_err(format!("Unknown frames value '{}'", other)), false)),
        }
    };
    let reference = match opt_str(args, "reference")?.unwrap_or("auto") {
        "off" => ReferenceMode::Off,
        "under" => ReferenceMode::Under,
        "side" => ReferenceMode::Side,
        "auto" => {
            if g.reference.as_ref().map_or(false, |r| r.visible) {
                ReferenceMode::Side
            } else {
                ReferenceMode::Off
            }
        }
        other => return Ok((tool_err(format!("Unknown reference mode '{}'", other)), false)),
    };
    let background = match opt_str(args, "background")? {
        None => None,
        Some(h) => match parse_hex_color(h) {
            Ok(c) => Some(c),
            Err(e) => return Ok((tool_err(e), false)),
        },
    };
    let layer = match opt_str(args, "layer")? {
        None => None,
        Some(name) => match doc.frames[0].layers.iter().position(|l| l.name == name) {
            Some(i) => Some(i),
            None => return Ok((tool_err(format!("Layer '{}' not found", name)), false)),
        },
    };
    let scale = match args.get("scale") {
        None | Some(Value::Null) => None,
        Some(_) => Some(req_non_negative_u32(args, "scale")?.max(1)),
    };
    let columns = match args.get("columns") {
        None | Some(Value::Null) => 4,
        Some(_) => req_non_negative_u32(args, "columns")?.max(1),
    };
    let opts = PreviewOptions {
        frames: frames.clone(),
        scale,
        grid: opt_bool(args, "grid", true)?,
        rulers: opt_bool(args, "rulers", true)?,
        reference,
        background,
        columns,
        layer,
    };
    match render_preview(&g, &opts) {
        Ok(p) => {
            let info = json!({
                "canvas": [doc.width, doc.height],
                "frames_shown": frames,
                "active_frame": doc.active_frame,
                "active_layer": doc.active_layer_ref().name,
                "scale": p.scale,
                "image_size": [p.width, p.height],
                "reference": format!("{:?}", reference).to_lowercase(),
                "note": "Ruler numbers label the pixel column/row directly under/beside them; thick grid lines every 8 px."
            });
            Ok((
                ToolCallResult {
                    content: vec![ToolCallContent::png(base64_encode(&p.png)), ToolCallContent::text(info.to_string())],
                    is_error: false,
                },
                false,
            ))
        }
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn load_reference(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path = req_str(args, "path")?;
    let x = opt_i32(args, "x", 0)?;
    let y = opt_i32(args, "y", 0)?;
    let opacity = opacity_u8(opt_f64(args, "opacity")?.unwrap_or(0.4));
    let fit = opt_bool(args, "fit", true)?;
    let mut r = match ReferenceImage::load(Path::new(path), x, y, opacity) {
        Ok(r) => r,
        Err(e) => return Ok((tool_err(e), false)),
    };
    let original = [r.width, r.height];
    if fit {
        let g = lock(state)?;
        let (w, h) = (g.doc.width, g.doc.height);
        drop(g);
        r.fit_to_canvas(w, h);
    }
    let summary = json!({
        "path": r.path,
        "original_size": original,
        "size": [r.width, r.height],
        "position": [r.x, r.y],
        "opacity": r.opacity as f64 / 255.0,
        "colors": color_summary(&r.pixels, 48),
        "tip": "preview shows it side by side by default; preview reference='under' overlays it."
    });
    let mut g = lock(state)?;
    g.reference = Some(r);
    g.revision += 1;
    g.last_mcp_tool = Some("load_reference".into());
    Ok((tool_ok(summary.to_string()), true))
}

fn set_reference(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let x = match args.get("x") { None | Some(Value::Null) => None, Some(_) => Some(req_i32(args, "x")?) };
    let y = match args.get("y") { None | Some(Value::Null) => None, Some(_) => Some(req_i32(args, "y")?) };
    let opacity = opt_f64(args, "opacity")?;
    let visible = match args.get("visible") { None | Some(Value::Null) => None, Some(_) => Some(opt_bool(args, "visible", true)?) };
    let mut g = lock(state)?;
    let Some(r) = g.reference.as_mut() else {
        return Ok((tool_err("No reference loaded; call load_reference first".into()), false));
    };
    if let Some(v) = x { r.x = v; }
    if let Some(v) = y { r.y = v; }
    if let Some(v) = opacity { r.opacity = opacity_u8(v); }
    if let Some(v) = visible { r.visible = v; }
    let out = json!({ "position": [r.x, r.y], "opacity": r.opacity as f64 / 255.0, "visible": r.visible });
    g.revision += 1;
    Ok((tool_ok(out.to_string()), true))
}

fn clear_reference(state: &SharedStudioState) -> ToolResult {
    let mut g = lock(state)?;
    let had = g.reference.take().is_some();
    if had {
        g.revision += 1;
    }
    Ok((tool_ok(json!({ "cleared": had }).to_string()), had))
}

fn add_reference(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path_str = req_str(args, "path")?;
    let path = Path::new(path_str);
    let default_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Reference")
        .to_string();
    let title = opt_str(args, "title")?.unwrap_or(&default_title).to_string();
    let role = opt_str(args, "role")?.unwrap_or("reference").to_string();
    let notes = opt_str(args, "notes")?.unwrap_or("").to_string();
    let source_url = opt_str(args, "source_url")?.unwrap_or("").to_string();
    let pin = opt_bool(args, "pin_under_canvas", false)?;
    let opacity = opacity_u8(opt_f64(args, "opacity")?.unwrap_or(0.4));
    let swatches: Vec<String> = match args.get("swatches") {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect(),
        _ => Vec::new(),
    };

    let mut g = lock(state)?;
    let id = format!("ref_{}", g.doc.references.len() + 1);
    let proj_ref = match crate::canvas::ProjectReference::from_png_file(
        path,
        id,
        title,
        role,
        notes,
        source_url,
        swatches,
    ) {
        Ok(r) => r,
        Err(e) => return Ok((tool_err(e), false)),
    };
    let summary = json!({
        "index": g.doc.references.len(),
        "id": proj_ref.id,
        "title": proj_ref.title,
        "role": proj_ref.role,
        "size": [proj_ref.width, proj_ref.height],
        "pinned": pin
    });
    let idx = g.apply_add_project_reference(proj_ref);
    if pin {
        if let Err(e) = g.apply_pin_project_reference(idx, opacity) {
            return Ok((tool_err(e), true));
        }
    }
    g.last_mcp_tool = Some("add_reference".into());
    Ok((tool_ok(summary.to_string()), true))
}

fn list_references(state: &SharedStudioState) -> ToolResult {
    let g = lock(state)?;
    let items: Vec<Value> = g
        .doc
        .references
        .iter()
        .enumerate()
        .map(|(i, r)| {
            json!({
                "index": i,
                "id": r.id,
                "title": r.title,
                "role": r.role,
                "notes": r.notes,
                "source_url": r.source_url,
                "size": [r.width, r.height],
                "swatches": r.swatches
            })
        })
        .collect();
    Ok((
        tool_ok(json!({ "count": items.len(), "references": items }).to_string()),
        false,
    ))
}

fn remove_reference(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let idx = req_i32(args, "index")?;
    if idx < 0 {
        return Ok((tool_err("index must be >= 0".into()), false));
    }
    let mut g = lock(state)?;
    match g.apply_remove_project_reference(idx as usize) {
        Ok(removed) => {
            g.last_mcp_tool = Some("remove_reference".into());
            Ok((
                tool_ok(json!({ "removed": removed.title, "remaining": g.doc.references.len() }).to_string()),
                true,
            ))
        }
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn pin_reference(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let idx = req_i32(args, "index")?;
    if idx < 0 {
        return Ok((tool_err("index must be >= 0".into()), false));
    }
    let opacity = opacity_u8(opt_f64(args, "opacity")?.unwrap_or(0.4));
    let mut g = lock(state)?;
    match g.apply_pin_project_reference(idx as usize, opacity) {
        Ok(()) => {
            g.last_mcp_tool = Some("pin_reference".into());
            Ok((
                tool_ok(json!({ "pinned_index": idx, "opacity": opacity as f64 / 255.0 }).to_string()),
                true,
            ))
        }
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn import_image(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path = req_str(args, "path")?;
    let x = opt_i32(args, "x", 0)?;
    let y = opt_i32(args, "y", 0)?;
    let layer = opt_str(args, "layer")?.map(str::to_string);
    let fit = opt_bool(args, "fit_canvas", false)?;
    let (iw, ih, px) = match load_png_pixels(Path::new(path)) {
        Ok(v) => v,
        Err(e) => return Ok((tool_err(e), false)),
    };
    edit(state, "import_image", json!({ "image_size": [iw, ih] }), move |doc| {
        if fit {
            doc.resize(iw, ih, RgbaColor::TRANSPARENT)?;
        }
        if let Some(name) = &layer {
            if !doc.frames[0].layers.iter().any(|l| &l.name == name) {
                doc.manage_layer("create", name)?;
            } else {
                doc.manage_layer("select", name)?;
            }
        }
        let mut n = 0;
        for iy in 0..ih {
            for ix in 0..iw {
                let c = px[(iy * iw + ix) as usize];
                if c.a == 0 {
                    continue;
                }
                let (cx, cy) = (x + ix as i32, y + iy as i32);
                if doc.get_pixel(cx, cy).map_or(false, |old| old != c) {
                    doc.set_pixel(cx, cy, c);
                    n += 1;
                }
            }
        }
        // Resizing or adding a layer is a change even if no pixel differs.
        Ok(n.max(if fit || layer.is_some() { 1 } else { 0 }))
    })
}

fn draw_map(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let x = opt_i32(args, "x", 0)?;
    let y = opt_i32(args, "y", 0)?;
    let rows: Vec<String> = args
        .get("rows")
        .and_then(|v| v.as_array())
        .ok_or_else(|| (INVALID_PARAMS, "Parameter 'rows' must be an array of strings".to_string()))?
        .iter()
        .map(|r| r.as_str().map(str::to_string))
        .collect::<Option<_>>()
        .ok_or_else(|| (INVALID_PARAMS, "Every entry of 'rows' must be a string".to_string()))?;
    let legend_obj = args
        .get("legend")
        .and_then(|v| v.as_object())
        .ok_or_else(|| (INVALID_PARAMS, "Parameter 'legend' must be an object".to_string()))?;
    let mut legend = HashMap::new();
    for (k, v) in legend_obj {
        let mut chars = k.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            return Ok((tool_err(format!("Legend key '{}' must be exactly one character", k)), false));
        };
        let Some(hex) = v.as_str() else {
            return Ok((tool_err(format!("Legend value for '{}' must be a hex string", k)), false));
        };
        match parse_hex_color(hex) {
            Ok(c) => legend.insert(ch, c),
            Err(e) => return Ok((tool_err(e), false)),
        };
    }
    let mut unknown = Vec::new();
    let res = edit(state, "draw_map", json!({}), |doc| {
        let (n, u) = draw::draw_map(doc, x, y, &rows, &legend);
        unknown = u;
        Ok(n)
    })?;
    if unknown.is_empty() {
        Ok(res)
    } else {
        let (mut r, m) = res;
        r.content.push(ToolCallContent::text(format!(
            "warning: characters not in legend were skipped: {:?}",
            unknown
        )));
        Ok((r, m))
    }
}

fn draw_line(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let c = match color(args, "hex")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let closed = opt_bool(args, "closed", false)?;
    let pts: Vec<(i32, i32)> = args
        .get("points")
        .and_then(|v| v.as_array())
        .ok_or_else(|| (INVALID_PARAMS, "Parameter 'points' must be an array".to_string()))?
        .iter()
        .map(|p| {
            let a = p.as_array()?;
            Some((a.first()?.as_i64()? as i32, a.get(1)?.as_i64()? as i32))
        })
        .collect::<Option<_>>()
        .ok_or_else(|| (INVALID_PARAMS, "Each point must be [x, y] integers".to_string()))?;
    edit(state, "draw_line", json!({}), |doc| Ok(draw::polyline(doc, &pts, closed, c)))
}

fn draw_rect(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let (x, y, w, h) = (req_i32(args, "x")?, req_i32(args, "y")?, req_i32(args, "w")?, req_i32(args, "h")?);
    let c = match color(args, "hex")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let filled = opt_bool(args, "filled", false)?;
    edit(state, "draw_rect", json!({}), |doc| {
        Ok(if filled {
            if w <= 0 || h <= 0 { 0 } else { doc.fill_rect(x, y, w as u32, h as u32, c) }
        } else {
            draw::rect_outline(doc, x, y, w, h, c)
        })
    })
}

fn draw_ellipse(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let (x, y, w, h) = (req_i32(args, "x")?, req_i32(args, "y")?, req_i32(args, "w")?, req_i32(args, "h")?);
    let c = match color(args, "hex")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let filled = opt_bool(args, "filled", false)?;
    edit(state, "draw_ellipse", json!({}), |doc| Ok(draw::ellipse(doc, x, y, w, h, filled, c)))
}

fn mirror(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let axis = req_str(args, "axis")?.to_string();
    let reverse = opt_bool(args, "reverse", false)?;
    let center = match args.get("center") { None | Some(Value::Null) => None, Some(_) => Some(req_i32(args, "center")?) };
    edit(state, "mirror", json!({}), |doc| draw::mirror(doc, &axis, reverse, center))
}

fn flip_layer(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let axis = req_str(args, "axis")?.to_string();
    edit(state, "flip_layer", json!({}), |doc| draw::flip(doc, &axis))
}

fn shift_layer(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let (dx, dy) = (req_i32(args, "dx")?, req_i32(args, "dy")?);
    let wrap = opt_bool(args, "wrap", false)?;
    edit(state, "shift_layer", json!({}), |doc| Ok(draw::shift(doc, dx, dy, wrap)))
}

fn outline(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let c = match color(args, "hex")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let outside = opt_bool(args, "outside", true)?;
    let diagonal = opt_bool(args, "diagonal", false)?;
    edit(state, "outline", json!({}), |doc| Ok(draw::outline(doc, c, outside, diagonal)))
}

fn replace_color(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let from = match color(args, "from")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let to = match color(args, "to")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let all = opt_bool(args, "all_frames", false)?;
    edit(state, "replace_color", json!({}), |doc| Ok(draw::replace_color(doc, from, to, all)))
}

fn color_ramp(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let base = match color(args, "hex")? { Ok(c) => c, Err(e) => return Ok((tool_err(e), false)) };
    let steps = match args.get("steps") { None | Some(Value::Null) => 5, Some(_) => req_non_negative_u32(args, "steps")? };
    let hue_shift = opt_f64(args, "hue_shift")?.unwrap_or(20.0);
    let contrast = opt_f64(args, "contrast")?.unwrap_or(0.6).clamp(0.0, 1.0);
    let ramp = draw::color_ramp(base, steps, hue_shift, contrast);
    let hexes: Vec<String> = ramp.iter().map(|c| c.to_hex()).collect();
    let mut mutated = false;
    if opt_bool(args, "add_to_palette", false)? {
        let mut g = lock(state)?;
        let mut pal = g.doc.palette.colors.clone();
        for c in &ramp {
            if !pal.contains(c) {
                pal.push(*c);
            }
        }
        if pal != g.doc.palette.colors {
            g.apply_set_palette(pal).map_err(|e| (INVALID_PARAMS, e))?;
            mutated = true;
        }
    }
    Ok((tool_ok(json!({ "ramp_dark_to_light": hexes, "added_to_palette": mutated }).to_string()), mutated))
}

fn shade(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let light = match draw::parse_light(opt_str(args, "light")?.unwrap_or("top-left")) {
        Ok(l) => l,
        Err(e) => return Ok((tool_err(e), false)),
    };
    let width = match args.get("width") { None | Some(Value::Null) => 2, Some(_) => req_non_negative_u32(args, "width")? };
    if !(1..=8).contains(&width) {
        return Ok((tool_err("width must be between 1 and 8".into()), false));
    }
    let only = match args.get("only") {
        None | Some(Value::Null) => None,
        Some(_) => match color(args, "only")? { Ok(c) => Some(c), Err(e) => return Ok((tool_err(e), false)) },
    };
    let mut skip = Vec::new();
    if let Some(v) = args.get("skip").filter(|v| !v.is_null()) {
        let Some(items) = v.as_array() else { return Err((INVALID_PARAMS, "Parameter 'skip' must be an array".into())) };
        for item in items {
            let Some(s) = item.as_str() else { return Err((INVALID_PARAMS, "'skip' items must be hex strings".into())) };
            match parse_hex_color(s) {
                Ok(c) => skip.push(c),
                Err(e) => return Ok((tool_err(e), false)),
            }
        }
    }
    let opts = draw::ShadeOptions { light, width, highlight: opt_bool(args, "highlight", false)?, only, skip };
    let add = opt_bool(args, "add_to_palette", true)?;

    let mut g = lock(state)?;
    let mut report = draw::ShadeReport::default();
    if let Err(e) = g.apply_edit(|doc| {
        report = draw::shade(doc, &opts);
        Ok(report.changed)
    }) {
        return Ok((tool_err(e), false));
    }
    let mut added = Vec::new();
    if add && report.changed > 0 {
        let mut pal = g.doc.palette.colors.clone();
        for (_, d, l) in &report.colors {
            for c in std::iter::once(*d).chain(*l) {
                if !pal.contains(&c) {
                    pal.push(c);
                    added.push(c.to_hex());
                }
            }
        }
        if !added.is_empty() {
            g.apply_set_palette(pal).map_err(|e| (INVALID_PARAMS, e))?;
        }
    }
    if report.changed > 0 {
        g.last_mcp_tool = Some("shade".into());
    }
    let colors: Vec<Value> = report
        .colors
        .iter()
        .map(|(b, d, l)| json!({ "base": b.to_hex(), "shadow": d.to_hex(), "highlight": l.map(|c| c.to_hex()) }))
        .collect();
    let out = json!({
        "changed": report.changed,
        "layer": g.doc.active_layer_ref().name,
        "frame": g.doc.active_frame,
        "colors": colors,
        "added_to_palette": added,
    });
    Ok((tool_ok(out.to_string()), report.changed > 0))
}

fn lint_tool(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let g = lock(state)?;
    let doc = &g.doc;
    let frame = match args.get("frame_index") {
        None | Some(Value::Null) => doc.active_frame,
        Some(_) => req_non_negative_u32(args, "frame_index")? as usize,
    };
    if frame >= doc.frames.len() {
        return Ok((tool_err(format!("Frame index {} out of range (0..{})", frame, doc.frames.len())), false));
    }
    let pixels = match opt_str(args, "target")?.unwrap_or("composite") {
        "composite" => match doc.composite_frame(frame) {
            Ok(p) => p,
            Err(e) => return Ok((tool_err(e), false)),
        },
        "layer" => doc.frames[frame].layers[doc.active_layer].pixels.clone(),
        other => return Ok((tool_err(format!("Unknown lint target '{}'", other)), false)),
    };
    let max_issues = match args.get("max_issues") { None | Some(Value::Null) => 60, Some(_) => req_non_negative_u32(args, "max_issues")?.max(1) as usize };
    let palette = if opt_bool(args, "check_palette", false)? { Some(doc.palette.colors.as_slice()) } else { None };
    let report = lint(&pixels, doc.width, doc.height, &LintOptions { palette, max_issues });
    let text = serde_json::to_string(&report).map_err(|e| (INVALID_PARAMS, e.to_string()))?;
    Ok((tool_ok(text), false))
}

fn transform(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    use crate::canvas::{Selection, Transform};
    let op_name = req_str(args, "op")?;
    let region = if args.get("x").map_or(false, |v| !v.is_null()) {
        let (x, y, w, h) = (req_i32(args, "x")?, req_i32(args, "y")?, req_i32(args, "w")?, req_i32(args, "h")?);
        if w < 1 || h < 1 {
            return Ok((tool_err("w and h must be at least 1".into()), false));
        }
        Some(Selection { x, y, w: w as u32, h: h as u32 })
    } else {
        None
    };
    let op = match op_name {
        "rotate_cw" => Transform::Rotate90Cw,
        "rotate_ccw" => Transform::Rotate90Ccw,
        "rotate_180" => Transform::Rotate180,
        "flip_x" => Transform::FlipH,
        "flip_y" => Transform::FlipV,
        "rotate" => match opt_f64(args, "angle")? {
            Some(a) => Transform::Rotate(a as f32),
            None => return Ok((tool_err("op 'rotate' needs 'angle' (degrees)".into()), false)),
        },
        "scale" => {
            if !args.contains_key("width") || !args.contains_key("height") {
                return Ok((tool_err("op 'scale' needs 'width' and 'height'".into()), false));
            }
            Transform::ScaleTo(req_non_negative_u32(args, "width")?, req_non_negative_u32(args, "height")?)
        }
        other => return Ok((tool_err(format!("Unknown transform op '{}'", other)), false)),
    };
    let mut g = lock(state)?;
    let previous = g.selection;
    if region.is_some() {
        g.selection = region;
    }
    match g.transform_selection(op) {
        Ok(n) => {
            g.last_mcp_tool = Some("transform".to_string());
            let sel = g.selection.map(|s| json!({ "x": s.x, "y": s.y, "w": s.w, "h": s.h }));
            Ok((tool_ok(json!({ "changed": n, "selection": sel }).to_string()), true))
        }
        Err(e) => {
            g.selection = previous;
            Ok((tool_err(e), false))
        }
    }
}

fn load_palette(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path = req_str(args, "path")?;
    let colors = match crate::canvas::palette::load_palette_file(Path::new(path)) {
        Ok(c) => c,
        Err(e) => return Ok((tool_err(e), false)),
    };
    let mut g = lock(state)?;
    match g.apply_set_palette(colors.clone()) {
        Ok(()) => {
            g.last_mcp_tool = Some("load_palette".to_string());
            let hexes: Vec<String> = colors.iter().map(|c| c.to_hex()).collect();
            Ok((tool_ok(json!({ "count": hexes.len(), "palette": hexes }).to_string()), true))
        }
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn save_palette(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    use crate::canvas::palette::{save_palette_file, PaletteFormat};
    let path = req_str(args, "path")?;
    let format = match opt_str(args, "format")? {
        Some("gpl") => PaletteFormat::Gpl,
        Some("pal") => PaletteFormat::Pal,
        Some("hex") => PaletteFormat::Hex,
        Some(other) => return Ok((tool_err(format!("Unknown palette format '{}'", other)), false)),
        None => PaletteFormat::from_path(Path::new(path)),
    };
    let g = lock(state)?;
    match save_palette_file(Path::new(path), &g.doc.palette.colors, format) {
        Ok(()) => Ok((tool_ok(json!({ "path": path, "format": format.extension(), "count": g.doc.palette.colors.len() }).to_string()), false)),
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn export_gif(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path = req_str(args, "path")?;
    if path.trim().is_empty() {
        return Ok((tool_err("Export path cannot be empty".into()), false));
    }
    let scale = match args.get("scale") { None | Some(Value::Null) => 1, Some(_) => req_non_negative_u32(args, "scale")? };
    if !(1..=8).contains(&scale) {
        return Ok((tool_err("Scale must be between 1 and 8".into()), false));
    }
    let g = lock(state)?;
    match crate::export::export_gif_file(&g.doc, scale, Path::new(path)) {
        Ok(i) => Ok((
            tool_ok(json!({
                "path": path,
                "size": [i.width, i.height],
                "frames": i.frames,
                "colors": i.colors,
                "exact_colors": i.exact_colors,
                "frame_delay_ms": i.delay_cs as u32 * 10
            }).to_string()),
            false,
        )),
        Err(e) => Ok((tool_err(e), false)),
    }
}

fn export_cur(args: &Map<String, Value>, state: &SharedStudioState) -> ToolResult {
    let path = req_str(args, "path")?;
    if path.trim().is_empty() {
        return Ok((tool_err("Export path cannot be empty".into()), false));
    }
    let opt_u32 = |key: &str, default: u32| -> Result<u32, (i64, String)> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(_) => req_non_negative_u32(args, key),
        }
    };
    let scale = opt_u32("scale", 2)?;
    if !(1..=8).contains(&scale) {
        return Ok((tool_err("Scale must be between 1 and 8".into()), false));
    }
    let hot = (opt_u32("hotspot_x", 0)?, opt_u32("hotspot_y", 0)?);
    let g = lock(state)?;
    let frame = match args.get("frame_index") {
        None | Some(Value::Null) => g.doc.active_frame,
        Some(_) => req_non_negative_u32(args, "frame_index")? as usize,
    };
    if frame >= g.doc.frames.len() {
        return Ok((tool_err(format!("frame_index {} out of range (0..{})", frame, g.doc.frames.len())), false));
    }
    match crate::export::export_cur_file(&g.doc, frame, scale, hot, Path::new(path)) {
        Ok(()) => Ok((
            tool_ok(json!({
                "path": path,
                "size": [g.doc.width * scale, g.doc.height * scale],
                "frame": frame,
                "hotspot_px": [hot.0 * scale + scale / 2, hot.1 * scale + scale / 2]
            }).to_string()),
            false,
        )),
        Err(e) => Ok((tool_err(e), false)),
    }
}
