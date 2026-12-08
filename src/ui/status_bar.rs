use crate::canvas::{SharedStudioState, ToolKind};

use super::font::{measure_text, GLYPH_H};
use super::pixui::{PixUi, Rect};
use super::skin::{COL_STATUS_OK, COL_STATUS_WARN, COL_TEXT, COL_TEXT_DIM};
use super::{tool_label, CanvasViewportState, McpStatus};

pub const MCP_AGENT_NOTICE: &str =
    "Connect any MCP-compatible AI agent via Streamable HTTP (/mcp) or --mcp-bridge";

pub fn show_status_bar(
    ui: &mut PixUi<'_>,
    rect: Rect,
    shared_state: &SharedStudioState,
    active_tool: ToolKind,
    viewport: &CanvasViewportState,
    mcp_status: &McpStatus,
    notice: Option<&Result<String, String>>,
) {
    ui.panel(rect);
    let prev_clip = ui.buf.clip_rect();
    ui.buf.set_clip(rect.inset(2));

    let (width, height, mode, frame, frames, layer) = {
        let guard = shared_state.lock().expect("studio state lock");
        (
            guard.doc.width,
            guard.doc.height,
            guard.doc.color_mode,
            guard.doc.active_frame,
            guard.doc.frames.len(),
            guard.doc.active_layer_ref().name.clone(),
        )
    };
    let tile_pos = viewport.hovered_pixel.and_then(|(px, py)| {
        let g = shared_state.lock().expect("studio state lock");
        g.doc.tile_at(px, py)
    });

    let ty = rect.y + (rect.h - GLYPH_H) / 2;
    let mut x = rect.x + 6;

    let dims = format!("{}x{}", width, height);
    ui.buf.draw_text(x, ty, &dims, COL_TEXT);
    x += measure_text(&dims) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    ui.buf.draw_text(x, ty, mode.label(), COL_TEXT_DIM);
    x += measure_text(mode.label()) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    let pos = match (tile_pos, viewport.hovered_pixel) {
        (Some((c, r, 0)), _) => format!("Cell {},{} empty", c, r),
        (Some((c, r, id)), _) => format!("Cell {},{} tile {}", c, r, id),
        (None, hp) => match hp {
        Some((px, py)) => format!("({},{})", px, py),
        None => "(-,-)".to_string(),
        },
    };
    ui.buf.draw_text(x, ty, &pos, COL_TEXT);
    x += measure_text(&pos) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    let frame_str = format!("Frame {}/{}", frame + 1, frames);
    ui.buf.draw_text(x, ty, &frame_str, COL_TEXT);
    x += measure_text(&frame_str) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    ui.buf.draw_text(x, ty, &layer, COL_TEXT);
    x += measure_text(&layer) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    let tool_str = tool_label(active_tool);
    ui.buf.draw_text(x, ty, tool_str, COL_TEXT);
    x += measure_text(tool_str) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    let zoom_str = format!("{}%", (viewport.zoom * 100.0).round() as i32);
    ui.buf.draw_text(x, ty, &zoom_str, COL_TEXT);
    x += measure_text(&zoom_str) + 6;
    ui.separator_v(x, rect.y + 3, rect.h - 6);
    x += 6;

    match mcp_status {
        McpStatus::Listening(port) => {
            let s = format!("MCP :{}", port);
            ui.buf.draw_text(x, ty, &s, COL_STATUS_OK);
            let r = Rect::new(x, rect.y + 2, measure_text(&s), rect.h - 4);
            if ui.hovered(r) {
                ui.set_tooltip(format!("MCP HTTP/SSE: http://127.0.0.1:{}
{}", port, MCP_AGENT_NOTICE));
            }
            x += measure_text(&s) + 8;
        }
        McpStatus::Off => {
            let s = "MCP: Off";
            ui.buf.draw_text(x, ty, s, COL_TEXT_DIM);
            x += measure_text(s) + 8;
        }
        McpStatus::Unavailable(reason) => {
            let s = "MCP: Err";
            ui.buf.draw_text(x, ty, s, COL_STATUS_WARN);
            let r = Rect::new(x, rect.y + 2, measure_text(s), rect.h - 4);
            if ui.hovered(r) {
                ui.set_tooltip(reason.clone());
            }
            x += measure_text(s) + 8;
        }
    }

    if let Some(n) = notice {
        let (t, c) = match n {
            Ok(m) => (m.as_str(), COL_STATUS_OK),
            Err(e) => (e.as_str(), super::skin::COL_STATUS_ERR),
        };
        let nx = (rect.right() - measure_text(t) - 6).max(x + 6);
        ui.buf.draw_text(nx, ty, t, c);
        ui.buf.set_clip(prev_clip);
        return;
    }

    // Right side: keyboard hints.
    let hint = "Ctrl+N new  Ctrl+O open  Ctrl+S save  Ctrl+E export  Alt+click pick";
    let hx = rect.right() - measure_text(hint) - 6;
    if hx >= x + 6 {
        ui.buf.draw_text(hx, ty, hint, COL_TEXT_DIM);
    }

    ui.buf.set_clip(prev_clip);
}
