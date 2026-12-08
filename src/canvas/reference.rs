//! A locked reference image shown under the canvas (GUI + previews).
//! It is never part of exports, layers or undo history.

use std::io::Cursor;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::layer::blend_over;
use super::palette::RgbaColor;

pub const MAX_STORED_REF_DIM: u32 = 256;

/// A reference image embedded inside a `.pivxel` project so every sprite
/// preserves the visual provenance (silhouette, palette, detail refs) it was
/// created from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectReference {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub source_url: String,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swatches: Vec<String>,
}

impl ProjectReference {
    /// Load a PNG file, cap its dimensions to `MAX_STORED_REF_DIM`, and embed it as Base64 PNG.
    pub fn from_png_file(
        path: &Path,
        id: String,
        title: String,
        role: String,
        notes: String,
        source_url: String,
        swatches: Vec<String>,
    ) -> Result<Self, String> {
        let img = image::open(path)
            .map_err(|e| format!("Failed to read reference PNG '{}': {}", path.display(), e))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let resized = if w > MAX_STORED_REF_DIM || h > MAX_STORED_REF_DIM {
            let s = (MAX_STORED_REF_DIM as f64 / w as f64).min(MAX_STORED_REF_DIM as f64 / h as f64);
            let nw = ((w as f64 * s).round() as u32).clamp(1, MAX_STORED_REF_DIM);
            let nh = ((h as f64 * s).round() as u32).clamp(1, MAX_STORED_REF_DIM);
            image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let (rw, rh) = resized.dimensions();
        let mut png_bytes = Vec::new();
        image::DynamicImage::ImageRgba8(resized)
            .write_to(&mut Cursor::new(&mut png_bytes), image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode embedded reference PNG: {}", e))?;

        Ok(Self {
            id,
            title,
            role,
            notes,
            source_url,
            width: rw,
            height: rh,
            png_base64: encode_base64(&png_bytes),
            swatches,
        })
    }

    pub fn decode_pixels(&self) -> Result<(u32, u32, Vec<RgbaColor>), String> {
        let bytes = decode_base64(&self.png_base64)?;
        let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to decode embedded reference PNG '{}': {}", self.title, e))?
            .to_rgba8();
        let (w, h) = img.dimensions();
        let pixels = img
            .pixels()
            .map(|p| RgbaColor::new(p.0[0], p.0[1], p.0[2], p.0[3]))
            .collect();
        Ok((w, h, pixels))
    }

    /// Build a live canvas underlay `ReferenceImage` fitted to `canvas_w x canvas_h`.
    pub fn to_canvas_reference(&self, canvas_w: u32, canvas_h: u32, opacity: u8) -> Result<ReferenceImage, String> {
        let (width, height, pixels) = self.decode_pixels()?;
        let mut r = ReferenceImage {
            path: format!("embedded:{}", self.title),
            width,
            height,
            pixels,
            x: 0,
            y: 0,
            opacity,
            visible: true,
        };
        r.fit_to_canvas(canvas_w, canvas_h);
        Ok(r)
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut vals = Vec::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            vals.push(64u8);
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(format!("Invalid base64 byte: {}", b)),
        };
        vals.push(v);
    }
    if vals.len() % 4 != 0 {
        return Err("Invalid base64 length".to_string());
    }
    let mut out = Vec::with_capacity(vals.len() / 4 * 3);
    for chunk in vals.chunks_exact(4) {
        let (a, b, c, d) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        if a == 64 || b == 64 {
            return Err("Invalid base64 padding".to_string());
        }
        out.push((a << 2) | (b >> 4));
        if c != 64 {
            out.push((b << 4) | (c >> 2));
            if d != 64 {
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReferenceImage {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<RgbaColor>,
    /// Canvas position of the reference's top-left pixel.
    pub x: i32,
    pub y: i32,
    /// 0..=255 multiplier applied when drawn under the canvas.
    pub opacity: u8,
    pub visible: bool,
}

pub fn load_png_pixels(path: &Path) -> Result<(u32, u32, Vec<RgbaColor>), String> {
    let img = image::open(path)
        .map_err(|e| format!("Failed to read image '{}': {}", path.display(), e))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let pixels = img
        .pixels()
        .map(|p| RgbaColor::new(p.0[0], p.0[1], p.0[2], p.0[3]))
        .collect();
    Ok((w, h, pixels))
}

impl ReferenceImage {
    pub fn load(path: &Path, x: i32, y: i32, opacity: u8) -> Result<Self, String> {
        let (width, height, pixels) = load_png_pixels(path)?;
        Ok(Self {
            path: path.display().to_string(),
            width,
            height,
            pixels,
            x,
            y,
            opacity,
            visible: true,
        })
    }

    /// Shrink (never enlarge) to fit inside a `w` x `h` canvas, keeping the aspect
    /// ratio, and center it. Downscaling averages pixels so detail stays readable.
    pub fn fit_to_canvas(&mut self, w: u32, h: u32) {
        if self.width > w || self.height > h {
            let s = (w as f64 / self.width as f64).min(h as f64 / self.height as f64);
            let nw = ((self.width as f64 * s).round() as u32).clamp(1, w);
            let nh = ((self.height as f64 * s).round() as u32).clamp(1, h);
            let raw: Vec<u8> = self.pixels.iter().flat_map(|c| [c.r, c.g, c.b, c.a]).collect();
            if let Some(img) = image::RgbaImage::from_raw(self.width, self.height, raw) {
                let small = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
                self.pixels = small.pixels().map(|p| RgbaColor::new(p.0[0], p.0[1], p.0[2], p.0[3])).collect();
                self.width = nw;
                self.height = nh;
            }
        }
        self.x = (w as i32 - self.width as i32) / 2;
        self.y = (h as i32 - self.height as i32) / 2;
    }

    pub fn pixel(&self, x: u32, y: u32) -> RgbaColor {
        self.pixels[(y * self.width + x) as usize]
    }

    /// Reference pixels aligned to a canvas of `w` x `h`, opacity applied.
    pub fn aligned(&self, w: u32, h: u32) -> Vec<RgbaColor> {
        let mut out = vec![RgbaColor::TRANSPARENT; (w as usize) * (h as usize)];
        for cy in 0..h as i32 {
            let ry = cy - self.y;
            if ry < 0 || ry >= self.height as i32 {
                continue;
            }
            for cx in 0..w as i32 {
                let rx = cx - self.x;
                if rx < 0 || rx >= self.width as i32 {
                    continue;
                }
                let mut c = self.pixel(rx as u32, ry as u32);
                c.a = ((c.a as u32 * self.opacity as u32) / 255) as u8;
                out[(cy as usize) * (w as usize) + cx as usize] = c;
            }
        }
        out
    }
}

/// Composite `canvas` over an aligned reference (reference sits underneath).
pub fn under(canvas: &[RgbaColor], reference: &[RgbaColor]) -> Vec<RgbaColor> {
    canvas
        .iter()
        .zip(reference)
        .map(|(&top, &bottom)| blend_over(bottom, top))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_reference_shrinks_to_fit_and_centers() {
        let mut r = ReferenceImage {
            path: "x".into(),
            width: 200,
            height: 100,
            pixels: vec![RgbaColor::rgb(10, 20, 30); 200 * 100],
            x: 0,
            y: 0,
            opacity: 255,
            visible: true,
        };
        r.fit_to_canvas(32, 32);
        assert_eq!((r.width, r.height), (32, 16));
        assert_eq!((r.x, r.y), (0, 8));
        assert_eq!(r.pixels.len(), 32 * 16);
        let a = r.aligned(32, 32);
        assert_eq!(a[0], RgbaColor::TRANSPARENT);
        assert_eq!(a[8 * 32 + 5], RgbaColor::rgb(10, 20, 30));
    }
}
