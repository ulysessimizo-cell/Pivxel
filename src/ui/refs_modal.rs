//! Project Reference Gallery modal: view all embedded reference images saved
//! inside the `.pivxel` project, pick colors directly from thumbnails/swatches,
//! pin any reference semi-transparently under the canvas, or add/remove PNGs.

use crate::canvas::{parse_hex_color, ProjectReference, RgbaColor, SharedStudioState};

use super::pixui::{PixUi, Rect};
use super::skin::{IconKind, COL_ACCENT_GOLD, COL_STATUS_ERR, COL_STATUS_OK, COL_TEXT, COL_TEXT_DIM};

#[derive(Clone, Debug)]
struct CachedThumb {
    width: u32,
    height: u32,
    pixels: Vec<RgbaColor>,
}

#[derive(Clone, Debug, Default)]
pub struct RefsModalState {
    pub open: bool,
    pub scroll_y: i32,
    pub status: Option<Result<String, String>>,
    cached_revision: Option<u64>,
    thumbs: Vec<Option<CachedThumb>>,
}

impl RefsModalState {
    fn ensure_cache(&mut self, revision: u64, refs: &[ProjectReference]) {
        if self.cached_revision == Some(revision) && self.thumbs.len() == refs.len() {
            return;
        }
        self.thumbs = refs
            .iter()
            .map(|r| {
                r.decode_pixels()
                    .ok()
                    .map(|(width, height, pixels)| CachedThumb { width, height, pixels })
            })
            .collect();
        self.cached_revision = Some(revision);
    }
}

pub fn show_refs_modal(
    ui: &mut PixUi<'_>,
    shared_state: &SharedStudioState,
    modal: &mut RefsModalState,
) {
    if !modal.open {
        return;
    }
    ui.modal_blocking = false;
    ui.draw_dim_overlay();

    let mw = (ui.buf.width as i32 - 24).clamp(240, 380);
    let mh = (ui.buf.height as i32 - 24).clamp(180, 260);
    let win = Rect::new((ui.buf.width as i32 - mw) / 2, (ui.buf.height as i32 - mh) / 2, mw, mh);
    ui.panel(win);

    let title_r = Rect::new(win.x + 2, win.y + 2, win.w - 4, 16);
    ui.titlebar(title_r, "REFERENCE GALLERY");
    if ui.button(
        Rect::new(title_r.right() - 15, title_r.y + 1, 14, 14),
        "",
        Some(IconKind::Close),
        false,
        true,
        Some("Close"),
    ) {
        modal.open = false;
        return;
    }

    let (revision, refs, has_pin) = {
        let g = shared_state.lock().expect("studio state lock");
        (g.revision, g.doc.references.clone(), g.reference.is_some())
    };
    modal.ensure_cache(revision, &refs);

    // Action row
    let bar_y = title_r.bottom() + 4;
    if ui.button(
        Rect::new(win.x + 6, bar_y, 64, 15),
        "+ Add PNG",
        None,
        false,
        true,
        Some("Embed a PNG reference into this .pivxel project"),
    ) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PNG Image", &["png"])
            .pick_file()
        {
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Reference")
                .to_string();
            let mut g = shared_state.lock().expect("studio state lock");
            let id = format!("ref_{}", g.doc.references.len() + 1);
            match ProjectReference::from_png_file(
                &path,
                id,
                title.clone(),
                "reference".into(),
                String::new(),
                String::new(),
                Vec::new(),
            ) {
                Ok(r) => {
                    g.apply_add_project_reference(r);
                    modal.status = Some(Ok(format!("Added '{}'", title)));
                }
                Err(e) => {
                    modal.status = Some(Err(e));
                }
            }
        }
    }

    if ui.button(
        Rect::new(win.x + 74, bar_y, 62, 15),
        "Clear Pin",
        None,
        false,
        has_pin,
        Some("Hide the pinned reference under the canvas"),
    ) {
        let mut g = shared_state.lock().expect("studio state lock");
        g.reference = None;
        g.revision += 1;
        modal.status = Some(Ok("Cleared canvas pin".into()));
    }

    let count_lbl = format!("{} stored (saved in .pivxel)", refs.len());
    ui.buf
        .draw_text(win.x + 142, bar_y + 4, &count_lbl, COL_TEXT_DIM);

    let status_h = if modal.status.is_some() { 13 } else { 0 };
    let well_y = bar_y + 19;
    let well_h = (win.bottom() - well_y - 6 - status_h).max(40);
    let well = Rect::new(win.x + 6, well_y, win.w - 12, well_h);
    ui.sunken(well);

    let inner = well.inset(4);
    let cols = 2i32;
    let gap = 6i32;
    let card_w = (inner.w - gap * (cols - 1)) / cols;
    let card_h = 108i32;
    let rows = ((refs.len() as i32) + cols - 1) / cols;
    let content_h = rows * (card_h + gap);
    let max_scroll = (content_h - inner.h).max(0);
    if ui.hovered(well) && ui.input.scroll_y.abs() > 0.0 {
        modal.scroll_y = (modal.scroll_y - (ui.input.scroll_y * 16.0) as i32).clamp(0, max_scroll);
    }
    modal.scroll_y = modal.scroll_y.clamp(0, max_scroll);

    let mut pick_color: Option<RgbaColor> = None;
    let mut pin_idx: Option<usize> = None;
    let mut del_idx: Option<usize> = None;

    let prev_clip = ui.buf.clip_rect();
    ui.buf.set_clip(inner.intersect(prev_clip));

    if refs.is_empty() {
        ui.buf.draw_text(
            inner.x + 6,
            inner.y + 8,
            "No references stored yet. Click '+ Add PNG' or use MCP add_reference.",
            COL_TEXT_DIM,
        );
    } else {
        for (idx, r) in refs.iter().enumerate() {
            let col = (idx as i32) % cols;
            let row = (idx as i32) / cols;
            let cx = inner.x + col * (card_w + gap);
            let cy = inner.y + row * (card_h + gap) - modal.scroll_y;
            let card = Rect::new(cx, cy, card_w, card_h);
            if card.bottom() < inner.y || card.y > inner.bottom() {
                continue;
            }
            ui.panel(card);

            // Title + role
            let header = if r.role.is_empty() {
                r.title.clone()
            } else {
                format!("[{}] {}", r.role, r.title)
            };
            let max_chars = ((card.w - 8) / 5).max(4) as usize;
            let short: String = header.chars().take(max_chars).collect();
            ui.buf.draw_text(card.x + 4, card.y + 4, &short, COL_ACCENT_GOLD);

            // Thumbnail box
            let thumb_r = Rect::new(card.x + 4, card.y + 15, card.w - 8, 56);
            ui.sunken(thumb_r);
            if let Some(Some(thumb)) = modal.thumbs.get(idx) {
                let inner_t = thumb_r.inset(2);
                let sx = inner_t.w as f32 / thumb.width.max(1) as f32;
                let sy = inner_t.h as f32 / thumb.height.max(1) as f32;
                let scale = sx.min(sy);
                let dw = ((thumb.width as f32 * scale).round() as i32).max(1);
                let dh = ((thumb.height as f32 * scale).round() as i32).max(1);
                let ox = inner_t.x + (inner_t.w - dw) / 2;
                let oy = inner_t.y + (inner_t.h - dh) / 2;
                for py in 0..dh {
                    let ty = ((py as f32 / dh as f32) * thumb.height as f32) as u32;
                    let ty = ty.min(thumb.height.saturating_sub(1));
                    for px in 0..dw {
                        let tx = ((px as f32 / dw as f32) * thumb.width as f32) as u32;
                        let tx = tx.min(thumb.width.saturating_sub(1));
                        let c = thumb.pixels[(ty * thumb.width + tx) as usize];
                        if c.a > 0 {
                            ui.buf.put_pixel(ox + px, oy + py, c);
                        }
                    }
                }
                let draw_r = Rect::new(ox, oy, dw, dh);
                if ui.hovered(draw_r) {
                    ui.set_tooltip("Click to pick color from reference");
                    if ui.input.left_pressed {
                        let mx = (ui.input.mouse_x - ox).clamp(0, dw - 1);
                        let my = (ui.input.mouse_y - oy).clamp(0, dh - 1);
                        let tx = ((mx as f32 / dw as f32) * thumb.width as f32) as u32;
                        let ty = ((my as f32 / dh as f32) * thumb.height as f32) as u32;
                        let c = thumb.pixels[(ty.min(thumb.height - 1) * thumb.width + tx.min(thumb.width - 1)) as usize];
                        if c.a > 0 {
                            pick_color = Some(c);
                        }
                    }
                }
            }

            // Swatches row
            let sw_y = thumb_r.bottom() + 3;
            if !r.swatches.is_empty() {
                let sw_w = ((card.w - 8) / r.swatches.len().min(6) as i32).max(10);
                for (si, hx) in r.swatches.iter().take(6).enumerate() {
                    if let Ok(c) = parse_hex_color(hx) {
                        let sr = Rect::new(card.x + 4 + (si as i32) * sw_w, sw_y, sw_w - 2, 10);
                        ui.draw_color_swatch(sr, c, false);
                        if ui.hovered(sr) {
                            ui.set_tooltip(format!("Pick {}", hx));
                            if ui.input.left_pressed {
                                pick_color = Some(c);
                            }
                        }
                    }
                }
            } else {
                let dim = format!("{}x{}", r.width, r.height);
                ui.buf.draw_text(card.x + 4, sw_y + 1, &dim, COL_TEXT);
            }

            // Pin + Del buttons
            let btn_y = card.bottom() - 18;
            if ui.button(
                Rect::new(card.x + 4, btn_y, 44, 14),
                "Pin",
                None,
                false,
                true,
                Some("Project under canvas"),
            ) {
                pin_idx = Some(idx);
            }
            if ui.button(
                Rect::new(card.right() - 34, btn_y, 30, 14),
                "Del",
                None,
                false,
                true,
                Some("Remove reference"),
            ) {
                del_idx = Some(idx);
            }
        }
    }

    ui.buf.set_clip(prev_clip);

    if let Some(c) = pick_color {
        let mut g = shared_state.lock().expect("studio state lock");
        g.primary_color = c;
        modal.status = Some(Ok(format!("Picked {}", c.to_hex())));
    }
    if let Some(idx) = pin_idx {
        let mut g = shared_state.lock().expect("studio state lock");
        match g.apply_pin_project_reference(idx, 102) {
            Ok(()) => modal.status = Some(Ok(format!("Pinned reference #{} under canvas", idx + 1))),
            Err(e) => modal.status = Some(Err(e)),
        }
    }
    if let Some(idx) = del_idx {
        let mut g = shared_state.lock().expect("studio state lock");
        match g.apply_remove_project_reference(idx) {
            Ok(rem) => modal.status = Some(Ok(format!("Removed '{}'", rem.title))),
            Err(e) => modal.status = Some(Err(e)),
        }
    }

    if let Some(st) = &modal.status {
        let (msg, col) = match st {
            Ok(m) => (m.as_str(), COL_STATUS_OK),
            Err(e) => (e.as_str(), COL_STATUS_ERR),
        };
        ui.buf.draw_text(win.x + 8, win.bottom() - 14, msg, col);
    }
}
