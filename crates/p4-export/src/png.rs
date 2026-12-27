//! Pure-Rust HiDPI software rasterizer and RFC 2083 PNG encoder.
//!
//! Uses `#![forbid(unsafe_code)]`, zero external image dependencies, IEEE CRC-32,
//! Adler-32, and RFC 1951 fixed-Huffman run-length DEFLATE compression so flat
//! phase portrait backgrounds compress cleanly while keeping PNG files valid in
//! every browser and viewer.

use p4_engine::{PolylineDto, SingularityDto, ViewKind};

use crate::geometry::{
    direction_arrow_len, flow_arrow_triangles, format_tick, nice_axis_ticks, separatrix_color,
    singularity_color, singularity_shape, split_screen_runs, world_to_screen, ExportCamera,
    LegendGlyph, Rgb, SingularityShape, PL_ANNULUS_RADIUS,
};
use crate::{ExportError, ExportOptions, ExportScene};

/// Maximum total pixel count permitted for PNG rasterization (~200 MB peak buffer budget,
/// safe on 32-bit `wasm32`).
pub const MAX_PNG_PIXELS: u64 = 33_554_432;

struct Canvas {
    width: usize,
    height: usize,
    clip_h: usize,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(width: usize, height: usize, clip_h: usize, bg: Rgb) -> Self {
        let mut pixels = vec![0u8; width * height * 3];
        for px in pixels.chunks_exact_mut(3) {
            px[0] = bg.r;
            px[1] = bg.g;
            px[2] = bg.b;
        }
        Self {
            width,
            height,
            clip_h,
            pixels,
        }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, color: Rgb, alpha: f64, clipped: bool) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        if clipped && y >= self.clip_h as i32 {
            return;
        }
        let a = alpha.clamp(0.0, 1.0);
        if a <= 1e-4 {
            return;
        }
        let idx = (y as usize * self.width + x as usize) * 3;
        let inv = 1.0 - a;
        self.pixels[idx] = (color.r as f64 * a + self.pixels[idx] as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.pixels[idx + 1] = (color.g as f64 * a + self.pixels[idx + 1] as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
        self.pixels[idx + 2] = (color.b as f64 * a + self.pixels[idx + 2] as f64 * inv)
            .round()
            .clamp(0.0, 255.0) as u8;
    }

    /// Clip a segment to `[0, width] x [0, max_y]` (with margin `pad`) using Liang–Barsky.
    fn clip_segment(
        &self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        pad: f64,
        clipped: bool,
    ) -> Option<(f64, f64, f64, f64)> {
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return None;
        }
        let min_x = -pad;
        let max_x = self.width as f64 + pad;
        let min_y = -pad;
        let max_y = (if clipped { self.clip_h } else { self.height }) as f64 + pad;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let mut t0 = 0.0_f64;
        let mut t1 = 1.0_f64;
        for (p, q) in [
            (-dx, x0 - min_x),
            (dx, max_x - x0),
            (-dy, y0 - min_y),
            (dy, max_y - y0),
        ] {
            if p.abs() < 1e-18 {
                if q < 0.0 {
                    return None;
                }
            } else {
                let r = q / p;
                if p < 0.0 {
                    if r > t1 {
                        return None;
                    }
                    if r > t0 {
                        t0 = r;
                    }
                } else {
                    if r < t0 {
                        return None;
                    }
                    if r < t1 {
                        t1 = r;
                    }
                }
            }
        }
        Some((x0 + t0 * dx, y0 + t0 * dy, x0 + t1 * dx, y0 + t1 * dy))
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_segment(
        &mut self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        color: Rgb,
        width: f64,
        alpha: f64,
        clipped: bool,
    ) {
        let half = (width * 0.5).max(0.5);
        let pad = half + 1.5;
        let Some((cx0, cy0, cx1, cy1)) = self.clip_segment(x0, y0, x1, y1, pad, clipped) else {
            return;
        };
        let dx = cx1 - cx0;
        let dy = cy1 - cy0;
        let len_sq = dx * dx + dy * dy;
        let max_y_lim = if clipped {
            self.clip_h as i32 - 1
        } else {
            self.height as i32 - 1
        };
        let max_x_lim = self.width as i32 - 1;
        let band = pad.ceil() as i32;

        // Sweep along the major axis to keep diagonal segments O(length * stroke_width).
        if dx.abs() >= dy.abs() {
            let (sx0, sx1) = (cx0.min(cx1), cx0.max(cx1));
            let ix0 = (sx0.floor() as i32 - band).max(0);
            let ix1 = (sx1.ceil() as i32 + band).min(max_x_lim);
            for x in ix0..=ix1 {
                let px = x as f64 + 0.5;
                let t = if dx.abs() < 1e-12 {
                    0.0
                } else {
                    ((px - cx0) / dx).clamp(0.0, 1.0)
                };
                let est_y = cy0 + t * dy;
                let iy0 = (est_y.floor() as i32 - band).max(0);
                let iy1 = (est_y.ceil() as i32 + band).min(max_y_lim);
                for y in iy0..=iy1 {
                    let py = y as f64 + 0.5;
                    let dist = if len_sq < 1e-12 {
                        (px - cx0).hypot(py - cy0)
                    } else {
                        let u = (((px - cx0) * dx + (py - cy0) * dy) / len_sq).clamp(0.0, 1.0);
                        (px - (cx0 + u * dx)).hypot(py - (cy0 + u * dy))
                    };
                    let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(x, y, color, alpha * cov, clipped);
                    }
                }
            }
        } else {
            let (sy0, sy1) = (cy0.min(cy1), cy0.max(cy1));
            let iy0 = (sy0.floor() as i32 - band).max(0);
            let iy1 = (sy1.ceil() as i32 + band).min(max_y_lim);
            for y in iy0..=iy1 {
                let py = y as f64 + 0.5;
                let t = if dy.abs() < 1e-12 {
                    0.0
                } else {
                    ((py - cy0) / dy).clamp(0.0, 1.0)
                };
                let est_x = cx0 + t * dx;
                let ix0 = (est_x.floor() as i32 - band).max(0);
                let ix1 = (est_x.ceil() as i32 + band).min(max_x_lim);
                for x in ix0..=ix1 {
                    let px = x as f64 + 0.5;
                    let dist = if len_sq < 1e-12 {
                        (px - cx0).hypot(py - cy0)
                    } else {
                        let u = (((px - cx0) * dx + (py - cy0) * dy) / len_sq).clamp(0.0, 1.0);
                        (px - (cx0 + u * dx)).hypot(py - (cy0 + u * dy))
                    };
                    let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.0 {
                        self.blend_px(x, y, color, alpha * cov, clipped);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_polyline(
        &mut self,
        pts: &[[f64; 2]],
        color: Rgb,
        width: f64,
        alpha: f64,
        dash: Option<&[f64]>,
        clipped: bool,
    ) {
        if pts.len() < 2 {
            return;
        }
        let Some(pattern) = dash.filter(|p| !p.is_empty()) else {
            for pair in pts.windows(2) {
                self.draw_segment(
                    pair[0][0], pair[0][1], pair[1][0], pair[1][1], color, width, alpha, clipped,
                );
            }
            return;
        };
        let pad = (width * 0.5).max(0.5) + 1.5;
        let mut pat_idx = 0usize;
        let mut pat_rem = pattern[0].max(1e-3);
        let mut drawing = true;
        for pair in pts.windows(2) {
            let Some((x0, y0, x1, y1)) =
                self.clip_segment(pair[0][0], pair[0][1], pair[1][0], pair[1][1], pad, clipped)
            else {
                continue;
            };
            let seg_len = (x1 - x0).hypot(y1 - y0);
            if !seg_len.is_finite() || seg_len < 1e-6 {
                continue;
            }
            let mut pos = 0.0;
            let mut guard = 0usize;
            while pos < seg_len && guard < 10_000 {
                guard += 1;
                let step = pat_rem.min(seg_len - pos);
                if drawing {
                    let f0 = pos / seg_len;
                    let f1 = (pos + step) / seg_len;
                    self.draw_segment(
                        x0 + f0 * (x1 - x0),
                        y0 + f0 * (y1 - y0),
                        x0 + f1 * (x1 - x0),
                        y0 + f1 * (y1 - y0),
                        color,
                        width,
                        alpha,
                        clipped,
                    );
                }
                pos += step;
                pat_rem -= step;
                if pat_rem <= 1e-6 {
                    pat_idx = (pat_idx + 1) % pattern.len();
                    pat_rem = pattern[pat_idx].max(1e-3);
                    drawing = !drawing;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn stroke_circle(
        &mut self,
        cx: f64,
        cy: f64,
        r: f64,
        color: Rgb,
        width: f64,
        alpha: f64,
        dash: Option<&[f64]>,
        clipped: bool,
    ) {
        if r <= 0.1 {
            return;
        }
        let segs = ((2.0 * std::f64::consts::PI * r) / 3.0)
            .ceil()
            .clamp(32.0, 512.0) as usize;
        let mut pts = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let th = (i as f64 / segs as f64) * 2.0 * std::f64::consts::PI;
            pts.push([cx + r * th.cos(), cy + r * th.sin()]);
        }
        self.draw_polyline(&pts, color, width, alpha, dash, clipped);
    }

    fn fill_circle(&mut self, cx: f64, cy: f64, r: f64, color: Rgb, alpha: f64, clipped: bool) {
        if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
            return;
        }
        let max_x_lim = (self.width.saturating_sub(1)) as f64;
        let max_y_lim = if clipped {
            self.clip_h.saturating_sub(1)
        } else {
            self.height.saturating_sub(1)
        } as f64;
        let margin = r + 1.5;
        let min_xf = (cx - margin).floor();
        let max_xf = (cx + margin).ceil();
        let min_yf = (cy - margin).floor();
        let max_yf = (cy + margin).ceil();
        if max_xf < 0.0 || min_xf > max_x_lim || max_yf < 0.0 || min_yf > max_y_lim {
            return;
        }
        let min_x = min_xf.max(0.0).min(max_x_lim) as i32;
        let max_x = max_xf.max(0.0).min(max_x_lim) as i32;
        let min_y = min_yf.max(0.0).min(max_y_lim) as i32;
        let max_y = max_yf.max(0.0).min(max_y_lim) as i32;
        for y in min_y..=max_y {
            let py = y as f64 + 0.5;
            for x in min_x..=max_x {
                let px = x as f64 + 0.5;
                let dist = (px - cx).hypot(py - cy);
                let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_px(x, y, color, alpha * cov, clipped);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_rect(
        &mut self,
        x0: f64,
        y0: f64,
        w: f64,
        h: f64,
        color: Rgb,
        alpha: f64,
        clipped: bool,
    ) {
        if !x0.is_finite() || !y0.is_finite() || !w.is_finite() || !h.is_finite() {
            return;
        }
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let max_x_lim = (self.width.saturating_sub(1)) as f64;
        let max_y_lim = if clipped {
            self.clip_h.saturating_sub(1)
        } else {
            self.height.saturating_sub(1)
        } as f64;
        let min_xf = x0.floor();
        let max_xf = (x0 + w).ceil();
        let min_yf = y0.floor();
        let max_yf = (y0 + h).ceil();
        if max_xf < 0.0 || min_xf > max_x_lim || max_yf < 0.0 || min_yf > max_y_lim {
            return;
        }
        let min_x = min_xf.max(0.0).min(max_x_lim) as i32;
        let max_x = max_xf.max(0.0).min(max_x_lim) as i32;
        let min_y = min_yf.max(0.0).min(max_y_lim) as i32;
        let max_y = max_yf.max(0.0).min(max_y_lim) as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                self.blend_px(x, y, color, alpha, clipped);
            }
        }
    }

    fn fill_poly(&mut self, verts: &[[f64; 2]], color: Rgb, alpha: f64, clipped: bool) {
        if verts.len() < 3 {
            return;
        }
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[vx, vy] in verts {
            if !vx.is_finite() || !vy.is_finite() {
                return;
            }
            min_x = min_x.min(vx);
            max_x = max_x.max(vx);
            min_y = min_y.min(vy);
            max_y = max_y.max(vy);
        }
        let max_x_lim = (self.width.saturating_sub(1)) as f64;
        let max_y_lim = if clipped {
            self.clip_h.saturating_sub(1)
        } else {
            self.height.saturating_sub(1)
        } as f64;
        let min_xf = min_x.floor();
        let max_xf = max_x.ceil();
        let min_yf = min_y.floor();
        let max_yf = max_y.ceil();
        if max_xf < 0.0 || min_xf > max_x_lim || max_yf < 0.0 || min_yf > max_y_lim {
            return;
        }
        let x_start = min_xf.max(0.0).min(max_x_lim) as i32;
        let x_end = max_xf.max(0.0).min(max_x_lim) as i32;
        let y_start = min_yf.max(0.0).min(max_y_lim) as i32;
        let y_end = max_yf.max(0.0).min(max_y_lim) as i32;

        let n = verts.len();
        for y in y_start..=y_end {
            let py = y as f64 + 0.5;
            for x in x_start..=x_end {
                let px = x as f64 + 0.5;
                let mut inside = false;
                let mut j = n - 1;
                for i in 0..n {
                    let (xi, yi) = (verts[i][0], verts[i][1]);
                    let (xj, yj) = (verts[j][0], verts[j][1]);
                    if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) {
                        inside = !inside;
                    }
                    j = i;
                }
                if inside {
                    self.blend_px(x, y, color, alpha, clipped);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(
        &mut self,
        x0: f64,
        y0: f64,
        text: &str,
        color: Rgb,
        alpha: f64,
        px_scale: usize,
        clipped: bool,
    ) {
        if text.is_empty() || !x0.is_finite() || !y0.is_finite() {
            return;
        }
        let s = px_scale.max(1);
        let max_x_lim = self.width as f64;
        let max_y_lim = if clipped { self.clip_h } else { self.height } as f64;
        let glyph_w = (6 * s) as f64;
        let glyph_h = (7 * s) as f64;
        let total_w = (text.chars().count() as f64) * glyph_w;
        if y0 + glyph_h < 0.0 || y0 >= max_y_lim || x0 + total_w < 0.0 || x0 >= max_x_lim {
            return;
        }
        let top = y0.round() as i32;
        let si = s as i32;
        for (idx, ch) in text.chars().enumerate() {
            let cx_f = (x0 + (idx as f64) * glyph_w).round();
            if cx_f + glyph_w < 0.0 || cx_f >= max_x_lim {
                continue;
            }
            let cursor = cx_f as i32;
            let rows = glyph_5x7(ch);
            for (ry, &bits) in rows.iter().enumerate() {
                let Some(py_base) = (ry as i32).checked_mul(si).and_then(|o| top.checked_add(o))
                else {
                    continue;
                };
                for rx in 0_i32..5 {
                    if (bits >> (4 - rx)) & 1 == 1 {
                        let Some(px_base) = rx.checked_mul(si).and_then(|o| cursor.checked_add(o))
                        else {
                            continue;
                        };
                        for dy in 0..si {
                            let Some(py) = py_base.checked_add(dy) else {
                                continue;
                            };
                            for dx in 0..si {
                                if let Some(px) = px_base.checked_add(dx) {
                                    self.blend_px(px, py, color, alpha, clipped);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '-' | '−' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        _ => [0x00; 7],
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_scaled_line(
    canvas: &mut Canvas,
    line: &PolylineDto,
    w: f64,
    h: f64,
    cam: ExportCamera,
    s: f64,
    color: Rgb,
    sw: f64,
    dash: Option<&[f64]>,
) {
    for mut run in split_screen_runs(line, w, h, cam) {
        for pt in &mut run {
            pt[0] *= s;
            pt[1] *= s;
        }
        let scaled_dash: Option<Vec<f64>> = dash.map(|d| d.iter().map(|v| v * s).collect());
        canvas.draw_polyline(&run, color, sw * s, 1.0, scaled_dash.as_deref(), true);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_scaled_arrows(
    canvas: &mut Canvas,
    line: &PolylineDto,
    w: f64,
    h: f64,
    cam: ExportCamera,
    s: f64,
    color: Rgb,
    line_scale: f64,
) {
    let size = 5.5 * (0.6 + 0.4 * line_scale);
    for tri in flow_arrow_triangles(line, w, h, cam, size) {
        let scaled = [
            [tri[0][0] * s, tri[0][1] * s],
            [tri[1][0] * s, tri[1][1] * s],
            [tri[2][0] * s, tri[2][1] * s],
        ];
        canvas.fill_poly(&scaled, color, 1.0, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_singularity(
    canvas: &mut Canvas,
    sig: &SingularityDto,
    w: f64,
    h: f64,
    cam: ExportCamera,
    s: f64,
    scene: &ExportScene,
    bg: Rgb,
    ls: f64,
) -> Result<(), ExportError> {
    let Some([u, v]) = sig.view_pos else {
        return Ok(());
    };
    if !u.is_finite() || !v.is_finite() {
        return Ok(());
    }
    let [sx, sy] = world_to_screen(u, v, w, h, cam);
    let x = sx * s;
    let y = sy * s;
    let color = Rgb::from_hex(singularity_color(sig, &scene.palette))?;
    let r = 5.0 * (0.7 + 0.3 * ls) * s;
    let sw = 2.0 * ls * s;

    match singularity_shape(&sig.kind) {
        SingularityShape::Square => {
            canvas.fill_rect(x - r, y - r, r * 2.0, r * 2.0, color, 1.0, true)
        }
        SingularityShape::Diamond => {
            let d = r + s;
            canvas.fill_poly(
                &[[x, y - d], [x + d, y], [x, y + d], [x - d, y]],
                color,
                1.0,
                true,
            );
        }
        SingularityShape::Triangle => {
            let d = r + s;
            canvas.fill_poly(
                &[[x, y - d], [x + d, y + r], [x - d, y + r]],
                color,
                1.0,
                true,
            );
        }
        SingularityShape::RingDot => {
            canvas.stroke_circle(x, y, r + 2.0 * s, color, sw, 1.0, None, true);
            canvas.fill_circle(x, y, (r - 2.0 * s).max(1.5 * s), color, 1.0, true);
        }
        SingularityShape::HollowDiamond => {
            let d = r + s;
            let verts = [[x, y - d], [x + d, y], [x, y + d], [x - d, y]];
            canvas.fill_poly(&verts, bg, 1.0, true);
            let ring = [verts[0], verts[1], verts[2], verts[3], verts[0]];
            canvas.draw_polyline(&ring, color, sw, 1.0, None, true);
        }
        SingularityShape::Cross => {
            canvas.draw_segment(x - r, y - r, x + r, y + r, color, sw, 1.0, true);
            canvas.draw_segment(x + r, y - r, x - r, y + r, color, sw, 1.0, true);
        }
    }
    Ok(())
}

pub(crate) fn render_png(
    scene: &ExportScene,
    options: &ExportOptions,
) -> Result<Vec<u8>, ExportError> {
    let layout = options.resolve(scene)?;
    let w = layout.width;
    let h = layout.height;
    let total_h = layout.total_height;
    let cam = layout.cam;
    let ls = layout.line_scale;
    let sc = layout.png_scale;
    let s = sc as f64;
    let pal = &scene.palette;

    let bg = Rgb::from_hex(&pal.background)?;
    let fg = Rgb::from_hex(&pal.foreground)?;
    let pw_u64 = (w.round() as u64).checked_mul(u64::from(sc));
    let ph_u64 = (total_h.round() as u64).checked_mul(u64::from(sc));
    let pixels = pw_u64.and_then(|a| ph_u64.and_then(|b| a.checked_mul(b)));
    if pixels.map_or(true, |n| n > MAX_PNG_PIXELS)
        || pw_u64.map_or(true, |a| a > u64::from(u32::MAX))
        || ph_u64.map_or(true, |b| b > u64::from(u32::MAX))
    {
        return Err(ExportError::InvalidDimensions {
            width: pw_u64.unwrap_or(u64::MAX).min(u64::from(u32::MAX)) as u32,
            height: ph_u64.unwrap_or(u64::MAX).min(u64::from(u32::MAX)) as u32,
        });
    }
    let pw = pw_u64.unwrap_or(0) as usize;
    let ph = ph_u64.unwrap_or(0) as usize;
    let clip_h = (h.round() as usize) * sc as usize;

    let mut canvas = Canvas::new(pw, ph, clip_h, bg);
    let [ox, oy] = world_to_screen(0.0, 0.0, w, h, cam);

    if options.include_axes {
        canvas.draw_segment(0.0, oy * s, w * s, oy * s, fg, ls * s, 0.2, true);
        canvas.draw_segment(ox * s, 0.0, ox * s, h * s, fg, ls * s, 0.2, true);
        if scene.view.kind == ViewKind::Plane {
            let (_, x_ticks, y_ticks) = nice_axis_ticks(w, h, cam);
            for t in x_ticks {
                let [sx, _] = world_to_screen(t, 0.0, w, h, cam);
                canvas.draw_segment(
                    sx * s,
                    (oy - 3.0) * s,
                    sx * s,
                    (oy + 3.0) * s,
                    fg,
                    s,
                    0.45,
                    true,
                );
                canvas.draw_text(
                    (sx + 2.0) * s,
                    (oy + 5.0) * s,
                    &format_tick(t),
                    fg,
                    0.5,
                    sc as usize,
                    true,
                );
            }
            for t in y_ticks {
                let [_, sy] = world_to_screen(0.0, t, w, h, cam);
                canvas.draw_segment(
                    (ox - 3.0) * s,
                    sy * s,
                    (ox + 3.0) * s,
                    sy * s,
                    fg,
                    s,
                    0.45,
                    true,
                );
                canvas.draw_text(
                    (ox + 5.0) * s,
                    (sy - 8.0) * s,
                    &format_tick(t),
                    fg,
                    0.5,
                    sc as usize,
                    true,
                );
            }
        }
    }

    if scene.view.kind == ViewKind::Disc {
        if scene.has_sing_inf() {
            let deg_inf = Rgb::from_hex(&pal.degenerate_inf)?;
            canvas.stroke_circle(
                ox * s,
                oy * s,
                cam.scale * s,
                deg_inf,
                2.2 * ls * s,
                1.0,
                None,
                true,
            );
        } else {
            canvas.stroke_circle(
                ox * s,
                oy * s,
                cam.scale * s,
                fg,
                1.6 * ls * s,
                0.85,
                None,
                true,
            );
        }
        if let Some(ref st) = scene.study {
            if st.p != 1 || st.q != 1 {
                let dash = [4.0 * s, 4.0 * s];
                canvas.stroke_circle(
                    ox * s,
                    oy * s,
                    cam.scale * PL_ANNULUS_RADIUS * s,
                    fg,
                    ls * s,
                    0.35,
                    Some(&dash),
                    true,
                );
            }
        }
    }

    if !scene.direction_field.is_empty() {
        let arrow_len = direction_arrow_len(w, h, scene.direction_field.len());
        let head_len = 3.5;
        for a in &scene.direction_field {
            let [u, v] = a.pos;
            let [dx, dy] = a.dir;
            if !u.is_finite() || !v.is_finite() || !dx.is_finite() || !dy.is_finite() {
                continue;
            }
            let [sx, sy] = world_to_screen(u, v, w, h, cam);
            let ndx = dx;
            let ndy = -dy;
            let x0 = (sx - 0.5 * arrow_len * ndx) * s;
            let y0 = (sy - 0.5 * arrow_len * ndy) * s;
            let x1 = (sx + 0.5 * arrow_len * ndx) * s;
            let y1 = (sy + 0.5 * arrow_len * ndy) * s;
            let nx = -ndy;
            let ny = ndx;
            canvas.draw_segment(x0, y0, x1, y1, fg, 1.1 * ls * s, 0.36, true);
            let hl = head_len * s;
            canvas.fill_poly(
                &[
                    [x1, y1],
                    [
                        x1 - hl * ndx + 0.55 * hl * nx,
                        y1 - hl * ndy + 0.55 * hl * ny,
                    ],
                    [
                        x1 - hl * ndx - 0.55 * hl * nx,
                        y1 - hl * ndy - 0.55 * hl * ny,
                    ],
                ],
                fg,
                0.36,
                true,
            );
        }
    }

    if let Some(ref st) = scene.study {
        let gcf_col = Rgb::from_hex(&pal.gcf)?;
        for c in &st.gcf_curves {
            draw_scaled_line(
                &mut canvas,
                c,
                w,
                h,
                cam,
                s,
                gcf_col,
                1.5 * ls,
                Some(&[6.0, 4.0]),
            );
        }
        let sep_col = Rgb::from_hex(&pal.separating_curve)?;
        let slide_col = Rgb::from_hex(&pal.filippov_sliding)?;
        let esc_col = Rgb::from_hex(&pal.filippov_escaping)?;
        for c in &st.separating_curves {
            match c.filippov_mode.as_deref() {
                Some("sliding") => {
                    draw_scaled_line(&mut canvas, c, w, h, cam, s, slide_col, 3.0 * ls, None);
                }
                Some("escaping") => {
                    draw_scaled_line(
                        &mut canvas,
                        c,
                        w,
                        h,
                        cam,
                        s,
                        esc_col,
                        2.6 * ls,
                        Some(&[2.0, 4.0]),
                    );
                }
                _ => {
                    draw_scaled_line(
                        &mut canvas,
                        c,
                        w,
                        h,
                        cam,
                        s,
                        sep_col,
                        1.8 * ls,
                        Some(&[6.0, 4.0]),
                    );
                }
            }
        }
    }

    let arb_col = Rgb::from_hex(&pal.arbitrary_curve)?;
    for c in &scene.arbitrary_curves {
        draw_scaled_line(&mut canvas, c, w, h, cam, s, arb_col, 1.5 * ls, None);
    }
    let iso_col = Rgb::from_hex(&pal.isocline)?;
    for c in &scene.isoclines {
        draw_scaled_line(
            &mut canvas,
            c,
            w,
            h,
            cam,
            s,
            iso_col,
            1.2 * ls,
            Some(&[3.0, 3.0]),
        );
    }

    let orb_col = Rgb::from_hex(&pal.orbit)?;
    for orb in &scene.orbits {
        for seg in &orb.segments {
            draw_scaled_line(&mut canvas, seg, w, h, cam, s, orb_col, 1.5 * ls, None);
            if options.show_flow_arrows {
                draw_scaled_arrows(&mut canvas, seg, w, h, cam, s, orb_col, ls);
            }
        }
    }

    for sep in &scene.separatrices {
        for seg in &sep.segments {
            let col = Rgb::from_hex(separatrix_color(seg, pal))?;
            draw_scaled_line(&mut canvas, seg, w, h, cam, s, col, 1.8 * ls, None);
            if options.show_flow_arrows {
                draw_scaled_arrows(&mut canvas, seg, w, h, cam, s, col, ls);
            }
        }
    }

    let lc_s = Rgb::from_hex(&pal.limit_cycle_stable)?;
    let lc_u = Rgb::from_hex(&pal.limit_cycle_unstable)?;
    for lc in &scene.limit_cycles {
        let col = if lc.stability == "unstable" {
            lc_u
        } else {
            lc_s
        };
        for seg in &lc.orbit.segments {
            draw_scaled_line(&mut canvas, seg, w, h, cam, s, col, 2.4 * ls, None);
            if options.show_flow_arrows {
                draw_scaled_arrows(&mut canvas, seg, w, h, cam, s, col, ls);
            }
        }
    }

    for c in &scene.connections {
        let Some([u, v]) = c.view_pos else { continue };
        if !u.is_finite() || !v.is_finite() {
            continue;
        }
        let [sx, sy] = world_to_screen(u, v, w, h, cam);
        let col = Rgb::from_hex(if c.kind == "homoclinic" {
            "#9333ea"
        } else {
            "#0284c7"
        })?;
        let dash = [4.0 * s, 3.0 * s];
        canvas.stroke_circle(
            sx * s,
            sy * s,
            10.0 * s,
            col,
            2.0 * ls * s,
            1.0,
            Some(&dash),
            true,
        );
    }

    if let Some(ref st) = scene.study {
        for sig in &st.singularities {
            draw_singularity(&mut canvas, sig, w, h, cam, s, scene, bg, ls)?;
        }
    }

    if options.include_frame {
        let fw = w * s;
        let fh = h * s;
        let border = [
            [0.5, 0.5],
            [fw - 0.5, 0.5],
            [fw - 0.5, fh - 0.5],
            [0.5, fh - 0.5],
            [0.5, 0.5],
        ];
        canvas.draw_polyline(&border, fg, s, 0.22, None, false);
    }

    if let Some(ref legend) = layout.legend {
        canvas.draw_segment(0.0, h * s, w * s, h * s, fg, s, 0.18, false);
        for item in &legend.items {
            let entry = &item.entry;
            let x = item.x;
            let ly = (h + item.y_offset) * s;
            let col = Rgb::from_hex(&entry.color)?;
            let xs = x * s;
            match entry.glyph {
                LegendGlyph::Square => {
                    canvas.fill_rect(xs, ly - 4.0 * s, 8.0 * s, 8.0 * s, col, 1.0, false);
                }
                LegendGlyph::Diamond => {
                    canvas.fill_poly(
                        &[
                            [xs + 4.0 * s, ly - 5.0 * s],
                            [xs + 9.0 * s, ly],
                            [xs + 4.0 * s, ly + 5.0 * s],
                            [xs - 1.0 * s, ly],
                        ],
                        col,
                        1.0,
                        false,
                    );
                }
                LegendGlyph::Triangle => {
                    canvas.fill_poly(
                        &[
                            [xs + 4.0 * s, ly - 5.0 * s],
                            [xs + 9.0 * s, ly + 4.0 * s],
                            [xs - 1.0 * s, ly + 4.0 * s],
                        ],
                        col,
                        1.0,
                        false,
                    );
                }
                LegendGlyph::Cross => {
                    canvas.draw_segment(
                        xs,
                        ly - 4.0 * s,
                        xs + 8.0 * s,
                        ly + 4.0 * s,
                        col,
                        1.8 * s,
                        1.0,
                        false,
                    );
                    canvas.draw_segment(
                        xs + 8.0 * s,
                        ly - 4.0 * s,
                        xs,
                        ly + 4.0 * s,
                        col,
                        1.8 * s,
                        1.0,
                        false,
                    );
                }
                LegendGlyph::Line => {
                    canvas.draw_segment(xs, ly, xs + 12.0 * s, ly, col, 2.0 * s, 1.0, false);
                }
                LegendGlyph::RingDot => {
                    canvas.stroke_circle(xs + 4.0 * s, ly, 4.5 * s, col, 1.5 * s, 1.0, None, false);
                    canvas.fill_circle(xs + 4.0 * s, ly, 1.8 * s, col, 1.0, false);
                }
                LegendGlyph::HollowDiamond => {
                    let verts = [
                        [xs + 4.0 * s, ly - 5.0 * s],
                        [xs + 9.0 * s, ly],
                        [xs + 4.0 * s, ly + 5.0 * s],
                        [xs - 1.0 * s, ly],
                    ];
                    canvas.fill_poly(&verts, bg, 1.0, false);
                    canvas.draw_polyline(
                        &[verts[0], verts[1], verts[2], verts[3], verts[0]],
                        col,
                        1.5 * s,
                        1.0,
                        None,
                        false,
                    );
                }
            }
            canvas.draw_text(
                (x + 14.0) * s,
                ly - 3.5 * s,
                entry.label,
                fg,
                1.0,
                sc as usize,
                false,
            );
        }
    }

    Ok(encode_png_rgb(pw as u32, ph as u32, &canvas.pixels))
}

/// Encode an 8-bit RGB pixel buffer into a valid RFC 2083 PNG byte vector.
fn encode_png_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row_len = width as usize * 3;
    let mut raw = Vec::with_capacity((row_len + 1) * height as usize);
    for row in rgb.chunks_exact(row_len) {
        raw.push(0); // filter type 0 (None)
        raw.extend_from_slice(row);
    }
    let zlib = zlib_compress_rle(&raw);

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // color type: RGB truecolor
    ihdr[10] = 0; // compression: deflate
    ihdr[11] = 0; // filter: adaptive
    ihdr[12] = 0; // interlace: none
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &zlib);
    write_chunk(&mut out, b"IEND", &[]);
    out
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    const MOD: u32 = 65_521;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}

struct BitWriter {
    bytes: Vec<u8>,
    cur: u8,
    bit_pos: u8,
}

impl BitWriter {
    fn new(cap: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(cap),
            cur: 0,
            bit_pos: 0,
        }
    }

    fn write_bits_lsb(&mut self, value: u32, count: u8) {
        for i in 0..count {
            if ((value >> i) & 1) != 0 {
                self.cur |= 1 << self.bit_pos;
            }
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.bit_pos = 0;
            }
        }
    }

    fn write_bits_msb(&mut self, value: u32, count: u8) {
        for i in (0..count).rev() {
            if ((value >> i) & 1) != 0 {
                self.cur |= 1 << self.bit_pos;
            }
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.bytes.push(self.cur);
                self.cur = 0;
                self.bit_pos = 0;
            }
        }
    }

    fn flush(mut self) -> Vec<u8> {
        if self.bit_pos > 0 {
            self.bytes.push(self.cur);
        }
        self.bytes
    }
}

fn write_fixed_lit_len(bw: &mut BitWriter, sym: u16) {
    match sym {
        0..=143 => bw.write_bits_msb(0x30 + u32::from(sym), 8),
        144..=255 => bw.write_bits_msb(0x190 + u32::from(sym - 144), 9),
        256..=279 => bw.write_bits_msb(u32::from(sym - 256), 7),
        280..=287 => bw.write_bits_msb(0xC0 + u32::from(sym - 280), 8),
        _ => {}
    }
}

fn write_fixed_length_and_dist(bw: &mut BitWriter, len: usize, dist_code: u32) {
    debug_assert!((3..=258).contains(&len));
    let (sym, extra_bits, extra_val): (u16, u8, u32) = match len {
        3..=10 => (257 + (len - 3) as u16, 0, 0),
        11..=18 => {
            let d = len - 11;
            (265 + (d / 2) as u16, 1, (d % 2) as u32)
        }
        19..=34 => {
            let d = len - 19;
            (269 + (d / 4) as u16, 2, (d % 4) as u32)
        }
        35..=66 => {
            let d = len - 35;
            (273 + (d / 8) as u16, 3, (d % 8) as u32)
        }
        67..=130 => {
            let d = len - 67;
            (277 + (d / 16) as u16, 4, (d % 16) as u32)
        }
        131..=257 => {
            let d = len - 131;
            (281 + (d / 32) as u16, 5, (d % 32) as u32)
        }
        258 => (285, 0, 0),
        _ => unreachable!(),
    };
    write_fixed_lit_len(bw, sym);
    if extra_bits > 0 {
        bw.write_bits_lsb(extra_val, extra_bits);
    }
    // Distance code is fixed 5 bits MSB-first (RFC 1951 §3.2.6).
    // dist_code=0 => dist 1 (repeat prev byte), dist_code=2 => dist 3 (repeat prev RGB pixel).
    bw.write_bits_msb(dist_code, 5);
}

/// Pure-Rust zlib stream using a single RFC 1951 fixed-Huffman block with
/// distance-3 (prev RGB pixel) and distance-1 run-length matches.
fn zlib_compress_rle(data: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new(data.len() / 8 + 64);
    // Final block (BFINAL = 1), fixed Huffman (BTYPE = 01 -> LSB-first: 1, 0)
    bw.write_bits_lsb(1, 1);
    bw.write_bits_lsb(1, 2);

    let mut i = 0usize;
    let n = data.len();
    while i < n {
        // Check distance-3 match (exact repeat of previous RGB pixel — huge win on flat backgrounds)
        let mut best_len = 0usize;
        let mut best_dist_code = 0u32;
        if i >= 3 {
            let max_m = (n - i).min(258);
            let mut m = 0usize;
            while m < max_m && data[i + m] == data[i + m - 3] {
                m += 1;
            }
            if m >= 3 {
                best_len = m;
                best_dist_code = 2; // distance 3
            }
        }
        if best_len < 3 && i >= 1 {
            let max_m = (n - i).min(258);
            let mut m = 0usize;
            while m < max_m && data[i + m] == data[i - 1] {
                m += 1;
            }
            if m >= 3 {
                best_len = m;
                best_dist_code = 0; // distance 1
            }
        }

        if best_len >= 3 {
            write_fixed_length_and_dist(&mut bw, best_len, best_dist_code);
            i += best_len;
        } else {
            write_fixed_lit_len(&mut bw, u16::from(data[i]));
            i += 1;
        }
    }
    write_fixed_lit_len(&mut bw, 256); // end-of-block

    let deflate = bw.flush();
    let mut out = Vec::with_capacity(2 + deflate.len() + 4);
    out.push(0x78); // CMF: deflate, 32K window
    out.push(0x01); // FLG: no dict, check bits valid
    out.extend_from_slice(&deflate);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}
