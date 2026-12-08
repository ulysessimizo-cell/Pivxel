use crate::canvas::{
    parse_hex_color, RgbaColor, SharedStudioState, ToolController, ToolKind,
};

use super::pixui::{PixUi, Rect};
use super::skin::IconKind;
use super::{CanvasViewportState, ExportModalState, NewCanvasModalState};

#[allow(clippy::too_many_arguments)]
pub fn show_toolbar(
    ui: &mut PixUi<'_>,
    rect: Rect,
    shared_state: &SharedStudioState,
    tool_ctrl: &mut ToolController,
    active_tool: &mut ToolKind,
    viewport: &mut CanvasViewportState,
    ui_scale: &mut u32,
    primary_hex_buf: &mut String,
    last_synced_primary: &mut RgbaColor,
    new_canvas_modal: &mut NewCanvasModalState,
    export_modal: &mut ExportModalState,
    refs_modal: &mut super::refs_modal::RefsModalState,
) {
    ui.panel(rect);

    let (primary_color, can_undo, can_redo, doc_w, doc_h, mirror_x, mirror_y, tile_layer, ref_count) = {
        let guard = shared_state.lock().expect("studio state lock");
        (
            guard.primary_color,
            guard.history.can_undo(),
            guard.history.can_redo(),
            guard.doc.width,
            guard.doc.height,
            guard.mirror_x,
            guard.mirror_y,
            guard.doc.is_tile_layer(),
            guard.doc.references.len(),
        )
    };

    if primary_color != *last_synced_primary {
        *last_synced_primary = primary_color;
        *primary_hex_buf = primary_color.to_hex();
    }

    let y = rect.y + 4;
    let h = rect.h - 8;
    let mut x = rect.x + 5;

    let tools = [
        (ToolKind::Pencil, IconKind::Pencil, "Pencil (B)"),
        (ToolKind::Eraser, IconKind::Eraser, "Eraser (E)"),
        (ToolKind::Eyedropper, IconKind::Eyedropper, "Eyedropper (I)"),
        (ToolKind::BucketFill, IconKind::Bucket, "Bucket Fill (G)"),
        (ToolKind::Line, IconKind::Line, "Line (L)  Shift: snap to 45 degrees"),
        (ToolKind::Rect, IconKind::Rect, "Rectangle (U)  Shift: square, Ctrl: filled"),
        (ToolKind::Ellipse, IconKind::Ellipse, "Ellipse (O)  Shift: circle, Ctrl: filled"),
        (ToolKind::Select, IconKind::Select, "Select (M)  Ctrl+A all, Esc clears"),
        (ToolKind::Move, IconKind::Move, "Move (V)  Drag or arrow keys"),
        (ToolKind::Shade, IconKind::Shade, "Shade (D)  Darken along the palette, Shift: lighten"),
    ];
    for (kind, icon, tip) in tools {
        if ui.button(
            Rect::new(x, y, 18, h),
            "",
            Some(icon),
            *active_tool == kind,
            true,
            Some(tip),
        ) {
            *active_tool = kind;
        }
        x += 20;
    }

    x += 2;
    ui.separator_v(x, y + 1, h - 2);
    x += 5;

    // Active color swatch + hex input
    let swatch_rect = Rect::new(x, y + 1, h - 2, h - 2);
    ui.draw_color_swatch(swatch_rect, primary_color, false);
    x += h + 2;

    let hex_rect = Rect::new(x, y, 56, h);
    let hex_resp = ui.text_input("primary_hex", hex_rect, primary_hex_buf, "#RRGGBB", 9);
    if hex_resp.committed {
        if let Ok(parsed) = parse_hex_color(primary_hex_buf) {
            let mut guard = shared_state.lock().expect("studio state lock");
            guard.primary_color = parsed;
            *last_synced_primary = parsed;
            *primary_hex_buf = parsed.to_hex();
        } else {
            *primary_hex_buf = primary_color.to_hex();
        }
    } else if hex_resp.changed {
        if let Ok(parsed) = parse_hex_color(primary_hex_buf) {
            let mut guard = shared_state.lock().expect("studio state lock");
            guard.primary_color = parsed;
            *last_synced_primary = parsed;
        }
    }
    x += 60;

    ui.separator_v(x, y + 1, h - 2);
    x += 5;

    if ui.button(
        Rect::new(x, y, 18, h),
        "",
        Some(IconKind::Undo),
        false,
        can_undo,
        Some("Undo (Ctrl+Z)"),
    ) {
        tool_ctrl.abort_stroke();
        let mut guard = shared_state.lock().expect("studio state lock");
        guard.undo();
    }
    x += 20;

    if ui.button(
        Rect::new(x, y, 18, h),
        "",
        Some(IconKind::Redo),
        false,
        can_redo,
        Some("Redo (Ctrl+Y)"),
    ) {
        tool_ctrl.abort_stroke();
        let mut guard = shared_state.lock().expect("studio state lock");
        guard.redo();
    }
    x += 22;

    ui.separator_v(x, y + 1, h - 2);
    x += 5;

    if ui.button(
        Rect::new(x, y, 18, h),
        "",
        Some(IconKind::Grid),
        viewport.show_grid,
        true,
        Some("Toggle 1x1 Pixel Grid"),
    ) {
        viewport.show_grid = !viewport.show_grid;
    }
    x += 20;

    if ui.button(
        Rect::new(x, y, 18, h),
        "",
        Some(IconKind::Onion),
        viewport.onion_skin,
        true,
        Some("Onion Skin: show previous (red) and next (blue) frames"),
    ) {
        viewport.onion_skin = !viewport.onion_skin;
    }
    x += 20;

    for (label, on, tip, mx) in [
        ("MX", mirror_x, "Symmetry: mirror strokes left/right across the canvas center (H)", true),
        ("MY", mirror_y, "Symmetry: mirror strokes up/down across the canvas center (J)", false),
    ] {
        if ui.button(Rect::new(x, y, 20, h), label, None, on, !tile_layer, Some(tip)) {
            let mut guard = shared_state.lock().expect("studio state lock");
            if mx {
                guard.mirror_x = !guard.mirror_x;
            } else {
                guard.mirror_y = !guard.mirror_y;
            }
            guard.revision += 1;
        }
        x += 22;
    }

    if ui.button(
        Rect::new(x, y, 15, h),
        "-",
        None,
        false,
        true,
        Some("Zoom Out"),
    ) {
        viewport.zoom = (viewport.zoom / 1.25).clamp(1.0, 64.0);
    }
    x += 17;

    if ui.button(
        Rect::new(x, y, 15, h),
        "+",
        None,
        false,
        true,
        Some("Zoom In"),
    ) {
        viewport.zoom = (viewport.zoom * 1.25).clamp(1.0, 64.0);
    }
    x += 17;

    if ui.button(
        Rect::new(x, y, 26, h),
        "Fit",
        None,
        false,
        true,
        Some("Reset View"),
    ) {
        viewport.reset_view();
    }
    x += 30;

    ui.separator_v(x, y + 1, h - 2);
    x += 5;

    let scale_label = format!("UI {}x", *ui_scale);
    if ui.button(
        Rect::new(x, y, 36, h),
        &scale_label,
        None,
        false,
        true,
        Some("Toggle Pixel UI Scale (1x / 2x)"),
    ) {
        *ui_scale = if *ui_scale == 2 { 1 } else { 2 };
        viewport.needs_fit = true;
    }

    // Right-aligned Refs, New Canvas & Export PNG buttons
    let export_w = 54;
    let new_w = 42;
    let refs_label = if ref_count > 0 {
        format!("Refs({})", ref_count)
    } else {
        "Refs".to_string()
    };
    let refs_w = if ref_count > 0 { 48 } else { 34 };
    let export_x = rect.right() - export_w - 5;
    let new_x = export_x - new_w - 4;
    let refs_x = new_x - refs_w - 4;

    if refs_x > x + 40 {
        if ui.button(
            Rect::new(refs_x, y, refs_w, h),
            &refs_label,
            None,
            refs_modal.open,
            true,
            Some("Open Project Reference Gallery"),
        ) {
            refs_modal.open = !refs_modal.open;
        }
    }

    if new_x > x + 40 {
        if ui.button(
            Rect::new(new_x, y, new_w, h),
            "New",
            Some(IconKind::NewCanvas),
            false,
            true,
            Some("New / Resize Canvas"),
        ) {
            new_canvas_modal.width_input = doc_w.to_string();
            new_canvas_modal.height_input = doc_h.to_string();
            new_canvas_modal.error = None;
            new_canvas_modal.open_new();
        }
        if ui.button(
            Rect::new(export_x, y, export_w, h),
            "Export",
            Some(IconKind::Export),
            false,
            true,
            Some("Export PNG / Sprite Sheet"),
        ) {
            export_modal.status = None;
            export_modal.open = true;
        }
    }
}
