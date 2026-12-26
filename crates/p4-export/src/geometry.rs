//! Shared geometry, color, marker, tick, and arrow-placement helpers matching
//! `web/src/lib/renderer.ts` and `web/src/lib/exportSvg.ts`.

use p4_engine::{ColorPalette, PolylineDto, SingularityDto, ViewKind, ViewSettings};
use serde::{Deserialize, Serialize};

use crate::ExportError;

/// Poincaré–Lyapunov inner finite-disc radius matching `crates/p4-ode`.
pub const PL_ANNULUS_RADIUS: f64 = 0.25;

/// Camera transform mapping view coordinates `(u, v)` to screen coordinates `(x, y)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportCamera {
    pub cx: f64,
    pub cy: f64,
    pub scale: f64,
}

impl ExportCamera {
    /// Compute the default fitted camera matching `web/src/lib/renderer.ts`.
    pub fn default_for(width: f64, height: f64, view: &ViewSettings) -> Self {
        let pad = 0.86;
        if view.kind == ViewKind::Disc {
            Self {
                cx: 0.0,
                cy: 0.0,
                scale: (width.min(height) * pad) / 2.0,
            }
        } else {
            let dx = (view.x_max - view.x_min).max(1e-6);
            let dy = (view.y_max - view.y_min).max(1e-6);
            Self {
                cx: view.x_min * 0.5 + view.x_max * 0.5,
                cy: view.y_min * 0.5 + view.y_max * 0.5,
                scale: (width / dx).min(height / dy) * pad,
            }
        }
    }
}

/// Convert view coordinates `(u, v)` to top-left screen coordinates `(px, py)`.
#[inline]
pub fn world_to_screen(u: f64, v: f64, width: f64, height: f64, cam: ExportCamera) -> [f64; 2] {
    [
        width / 2.0 + (u - cam.cx) * cam.scale,
        height / 2.0 - (v - cam.cy) * cam.scale,
    ]
}

/// Convert top-left screen coordinates `(px, py)` to view coordinates `(u, v)`.
#[inline]
pub fn screen_to_world(px: f64, py: f64, width: f64, height: f64, cam: ExportCamera) -> [f64; 2] {
    [
        cam.cx + (px - width / 2.0) / cam.scale,
        cam.cy - (py - height / 2.0) / cam.scale,
    ]
}

/// RGB triple with 8-bit channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Parse `#rgb` or `#rrggbb` hex strings (case-insensitive).
    pub fn from_hex(s: &str) -> Result<Self, ExportError> {
        let trimmed = s.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let mut chars = hex.bytes();
            let r = parse_hex_nibble(chars.next().unwrap_or(b'0'));
            let g = parse_hex_nibble(chars.next().unwrap_or(b'0'));
            let b = parse_hex_nibble(chars.next().unwrap_or(b'0'));
            return Ok(Self {
                r: r * 17,
                g: g * 17,
                b: b * 17,
            });
        }
        if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| ExportError::InvalidColor(s.to_owned()))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| ExportError::InvalidColor(s.to_owned()))?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| ExportError::InvalidColor(s.to_owned()))?;
            return Ok(Self { r, g, b });
        }
        Err(ExportError::InvalidColor(s.to_owned()))
    }

    /// Format as uppercase 6-digit hex without `#` (for TikZ `HTML`).
    pub fn to_hex_upper(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Normalized `[0.0, 1.0]` RGB tuple (for PDF operators).
    pub fn to_unit_f64(self) -> [f64; 3] {
        [
            self.r as f64 / 255.0,
            self.g as f64 / 255.0,
            self.b as f64 / 255.0,
        ]
    }
}

fn parse_hex_nibble(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        b'A'..=b'F' => b - b'A' + 10,
        _ => 0,
    }
}

/// Singularity marker shape category matching `web/src/lib/renderer.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SingularityShape {
    Square,
    Diamond,
    Triangle,
    RingDot,
    HollowDiamond,
    Cross,
}

pub fn singularity_shape(kind: &str) -> SingularityShape {
    match kind {
        "saddle" | "node" => SingularityShape::Square,
        "strong_focus" | "weak_focus" | "center" => SingularityShape::Diamond,
        "semi_elementary" => SingularityShape::Triangle,
        "pseudo_equilibrium" => SingularityShape::RingDot,
        "fold_point" => SingularityShape::HollowDiamond,
        _ => SingularityShape::Cross,
    }
}

pub fn singularity_color<'a>(s: &SingularityDto, palette: &'a ColorPalette) -> &'a str {
    match s.kind.as_str() {
        "saddle" => &palette.saddle,
        "node" => {
            if s.stability.as_deref() == Some("unstable") {
                &palette.node_unstable
            } else {
                &palette.node_stable
            }
        }
        "strong_focus" => {
            if s.stability.as_deref() == Some("unstable") {
                &palette.focus_unstable
            } else {
                &palette.focus_stable
            }
        }
        "weak_focus" => match s.stability.as_deref() {
            Some("unstable") => &palette.focus_unstable,
            Some("stable") => &palette.focus_stable,
            _ => &palette.weak_focus_unknown,
        },
        "center" => &palette.center,
        "semi_elementary" => match s.stype1 {
            Some(5) => &palette.node_unstable,
            Some(6 | 7) => &palette.saddle,
            Some(8) => &palette.node_stable,
            _ => &palette.semi_elementary,
        },
        "pseudo_equilibrium" => &palette.pseudo_equilibrium,
        "fold_point" => &palette.fold_point,
        _ => &palette.non_elementary,
    }
}

/// Resolve the stroke color for a separatrix polyline segment, honoring center-manifold kind.
pub fn separatrix_color<'a>(seg: &PolylineDto, palette: &'a ColorPalette) -> &'a str {
    match seg.sep_kind.as_deref() {
        Some("center_stable") => &palette.sep_center_stable,
        Some("center_unstable") => &palette.sep_center_unstable,
        Some("unstable") => &palette.sep_unstable,
        Some("stable") => &palette.sep_stable,
        _ => {
            if seg.stable == Some(false) {
                &palette.sep_unstable
            } else {
                &palette.sep_stable
            }
        }
    }
}

/// Liang–Barsky clip of a screen-space segment to `[-margin, width + margin] x [-margin, height + margin]`.
fn clip_screen_segment(
    p0: [f64; 2],
    p1: [f64; 2],
    width: f64,
    height: f64,
    margin: f64,
) -> Option<([f64; 2], [f64; 2])> {
    if !p0[0].is_finite() || !p0[1].is_finite() || !p1[0].is_finite() || !p1[1].is_finite() {
        return None;
    }
    let min_x = -margin;
    let max_x = width + margin;
    let min_y = -margin;
    let max_y = height + margin;
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in [
        (-dx, p0[0] - min_x),
        (dx, max_x - p0[0]),
        (-dy, p0[1] - min_y),
        (dy, max_y - p0[1]),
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
    Some((
        [p0[0] + t0 * dx, p0[1] + t0 * dy],
        [p0[0] + t1 * dx, p0[1] + t1 * dy],
    ))
}

/// Split a polyline into finite, viewport-clipped screen-space sub-polylines with at least 2 vertices.
pub fn split_screen_runs(
    line: &PolylineDto,
    width: f64,
    height: f64,
    cam: ExportCamera,
) -> Vec<Vec<[f64; 2]>> {
    let margin = 20.0;
    let mut runs = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    let mut prev: Option<[f64; 2]> = None;

    for &[u, v] in &line.points {
        if !u.is_finite() || !v.is_finite() {
            if cur.len() >= 2 {
                runs.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
            prev = None;
            continue;
        }
        let next = world_to_screen(u, v, width, height, cam);
        if let Some(p0) = prev {
            if let Some((c0, c1)) = clip_screen_segment(p0, next, width, height, margin) {
                let starts_new = match cur.last() {
                    Some(last) => (last[0] - c0[0]).abs() > 1e-4 || (last[1] - c0[1]).abs() > 1e-4,
                    None => true,
                };
                if starts_new {
                    if cur.len() >= 2 {
                        runs.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                    cur.push(c0);
                }
                cur.push(c1);
            } else if cur.len() >= 2 {
                runs.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
        prev = Some(next);
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs
}

/// Triangular directional arrowhead vertices `[tip, left_wing, right_wing]` in screen space.
pub fn flow_arrow_triangles(
    line: &PolylineDto,
    width: f64,
    height: f64,
    cam: ExportCamera,
    size: f64,
) -> Vec<[[f64; 2]; 3]> {
    if line.points.len() < 2 {
        return Vec::new();
    }
    let dir_sign = if line.flow_dir < 0 { -1.0 } else { 1.0 };
    // Split on non-finite gaps so arrows never bridge across embedded NaN/Inf breaks.
    let mut runs: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for &[u, v] in &line.points {
        if u.is_finite() && v.is_finite() {
            cur.push(world_to_screen(u, v, width, height, cam));
        } else if cur.len() >= 2 {
            runs.push(std::mem::take(&mut cur));
        } else {
            cur.clear();
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    if runs.is_empty() {
        return Vec::new();
    }

    let margin = 40.0;
    let spacing = 120.0;
    let max_arrows = 64usize;
    let mut tris = Vec::new();

    for pts in runs {
        let remaining = max_arrows.saturating_sub(tris.len());
        if remaining == 0 {
            break;
        }
        let mut total_len = 0.0;
        let mut seg_lens = Vec::with_capacity(pts.len().saturating_sub(1));
        let mut vis_pts = Vec::with_capacity(pts.len());
        // Skip segments entirely far outside the viewport so huge plane-view coordinates
        // cannot explode arrow spacing allocation.
        for pair in pts.windows(2) {
            let (x0, y0) = (pair[0][0], pair[0][1]);
            let (x1, y1) = (pair[1][0], pair[1][1]);
            let off = (x0 < -margin && x1 < -margin)
                || (x0 > width + margin && x1 > width + margin)
                || (y0 < -margin && y1 < -margin)
                || (y0 > height + margin && y1 > height + margin);
            if off {
                continue;
            }
            let len = (x1 - x0).hypot(y1 - y0);
            if len.is_finite() && len > 1e-6 {
                let clamped = len.min(width + height + 2.0 * margin);
                total_len += clamped;
                seg_lens.push(clamped);
                vis_pts.push((pair[0], pair[1], len));
            }
        }
        if vis_pts.is_empty() || total_len < 36.0 {
            continue;
        }

        let mut targets = Vec::new();
        if total_len < spacing {
            targets.push(total_len * 0.5);
        } else {
            let mut d = spacing * 0.5;
            while d < total_len - 20.0 && targets.len() < remaining {
                targets.push(d);
                d += spacing;
            }
        }

        let mut t_idx = 0usize;
        let mut accum = 0.0;
        for ((p0, p1, raw_len), seg_len) in vis_pts.into_iter().zip(seg_lens) {
            if t_idx >= targets.len() {
                break;
            }
            let (x0, y0) = (p0[0], p0[1]);
            let (x1, y1) = (p1[0], p1[1]);
            while t_idx < targets.len() && accum + seg_len >= targets[t_idx] {
                let f = ((targets[t_idx] - accum) / seg_len).clamp(0.0, 1.0);
                let ax = x0 + f * (x1 - x0);
                let ay = y0 + f * (y1 - y0);
                if ax >= -10.0 && ax <= width + 10.0 && ay >= -10.0 && ay <= height + 10.0 {
                    let tx = ((x1 - x0) / raw_len) * dir_sign;
                    let ty = ((y1 - y0) / raw_len) * dir_sign;
                    let px = -ty;
                    let py = tx;
                    let v1 = [ax + size * tx, ay + size * ty];
                    let v2 = [
                        ax - 0.8 * size * tx + 0.55 * size * px,
                        ay - 0.8 * size * ty + 0.55 * size * py,
                    ];
                    let v3 = [
                        ax - 0.8 * size * tx - 0.55 * size * px,
                        ay - 0.8 * size * ty - 0.55 * size * py,
                    ];
                    tris.push([v1, v2, v3]);
                }
                t_idx += 1;
            }
            accum += seg_len;
        }
    }
    tris
}

/// Nice axis tick spacing and locations matching `web/src/lib/renderer.ts`.
pub fn nice_axis_ticks(width: f64, height: f64, cam: ExportCamera) -> (f64, Vec<f64>, Vec<f64>) {
    let [x0, y0] = screen_to_world(0.0, height, width, height, cam);
    let [x1, y1] = screen_to_world(width, 0.0, width, height, cam);
    let span = (x1 - x0).max(y1 - y0);
    let raw_step = (span / 8.0).max(1e-9);
    let mag = 10.0_f64.powf(raw_step.log10().floor());
    let step = if raw_step / mag >= 5.0 {
        5.0 * mag
    } else if raw_step / mag >= 2.0 {
        2.0 * mag
    } else {
        mag
    };

    let mut x_ticks = Vec::new();
    let mut t = (x0 / step).ceil() * step;
    let mut guard = 0usize;
    while t <= x1 && guard < 128 {
        if t.abs() > step * 0.1 {
            x_ticks.push(t);
        }
        t += step;
        guard += 1;
    }

    let mut y_ticks = Vec::new();
    let mut t = (y0 / step).ceil() * step;
    let mut guard = 0usize;
    while t <= y1 && guard < 128 {
        if t.abs() > step * 0.1 {
            y_ticks.push(t);
        }
        t += step;
        guard += 1;
    }
    (step, x_ticks, y_ticks)
}

/// Format a tick value compactly (up to 3 significant digits).
pub fn format_tick(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_owned();
    }
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// Legend entry descriptor shared across SVG, PDF, TikZ, and PNG renderers.
#[derive(Clone, Debug)]
pub struct LegendEntry {
    pub label: &'static str,
    pub color: String,
    pub glyph: LegendGlyph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendGlyph {
    Square,
    Diamond,
    Triangle,
    Cross,
    Line,
    RingDot,
    HollowDiamond,
}

pub fn legend_entries(palette: &ColorPalette, is_piecewise: bool) -> Vec<LegendEntry> {
    legend_entries_for(palette, is_piecewise, false)
}

pub fn legend_entries_for(
    palette: &ColorPalette,
    is_piecewise: bool,
    sing_inf: bool,
) -> Vec<LegendEntry> {
    let mut entries = vec![
        LegendEntry {
            label: "Saddle",
            color: palette.saddle.clone(),
            glyph: LegendGlyph::Square,
        },
        LegendEntry {
            label: "Node (+)",
            color: palette.node_unstable.clone(),
            glyph: LegendGlyph::Square,
        },
        LegendEntry {
            label: "Node (-)",
            color: palette.node_stable.clone(),
            glyph: LegendGlyph::Square,
        },
        LegendEntry {
            label: "Focus",
            color: palette.focus_stable.clone(),
            glyph: LegendGlyph::Diamond,
        },
        LegendEntry {
            label: "Center",
            color: palette.center.clone(),
            glyph: LegendGlyph::Diamond,
        },
        LegendEntry {
            label: "Semi-elem.",
            color: palette.semi_elementary.clone(),
            glyph: LegendGlyph::Triangle,
        },
        LegendEntry {
            label: "Non-elem.",
            color: palette.non_elementary.clone(),
            glyph: LegendGlyph::Cross,
        },
        LegendEntry {
            label: "Orbit",
            color: palette.orbit.clone(),
            glyph: LegendGlyph::Line,
        },
    ];
    if sing_inf {
        entries.push(LegendEntry {
            label: "Sing. at inf.",
            color: palette.degenerate_inf.clone(),
            glyph: LegendGlyph::Line,
        });
    }
    if is_piecewise {
        entries.push(LegendEntry {
            label: "Sliding",
            color: palette.filippov_sliding.clone(),
            glyph: LegendGlyph::Line,
        });
        entries.push(LegendEntry {
            label: "Pseudo-eq.",
            color: palette.pseudo_equilibrium.clone(),
            glyph: LegendGlyph::RingDot,
        });
        entries.push(LegendEntry {
            label: "Fold",
            color: palette.fold_point.clone(),
            glyph: LegendGlyph::HollowDiamond,
        });
    }
    entries
}

/// Positioned legend entry inside the footer strip.
#[derive(Clone, Debug)]
pub struct LegendItemLayout {
    pub entry: LegendEntry,
    pub x: f64,
    /// Vertical center offset from the top of the legend strip (in logical px/pt).
    pub y_offset: f64,
}

/// Wrapped multi-row legend layout sized to fit within `width`.
#[derive(Clone, Debug)]
pub struct LegendLayout {
    pub items: Vec<LegendItemLayout>,
    pub height: f64,
}

/// Lay out legend entries across one or more rows so items never overflow `width`.
pub fn layout_legend(palette: &ColorPalette, is_piecewise: bool, width: f64) -> LegendLayout {
    layout_legend_for(palette, is_piecewise, false, width)
}

/// Lay out legend entries including optional degenerate-infinity entry so items never overflow `width`.
pub fn layout_legend_for(
    palette: &ColorPalette,
    is_piecewise: bool,
    sing_inf: bool,
    width: f64,
) -> LegendLayout {
    let pad_x = 14.0;
    let pad_y = 8.0;
    let row_h = 22.0;
    let gap = 10.0;
    let max_x = (width - pad_x).max(pad_x);

    let entries = legend_entries_for(palette, is_piecewise, sing_inf);
    let mut items = Vec::with_capacity(entries.len());
    let mut x = pad_x;
    let mut row = 0usize;

    for entry in entries {
        let entry_w = 18.0 + (entry.label.len() as f64) * 6.5;
        if x > pad_x && x + entry_w > max_x {
            row += 1;
            x = pad_x;
        }
        let y_offset = pad_y + (row as f64 + 0.5) * row_h;
        items.push(LegendItemLayout { entry, x, y_offset });
        x += entry_w + gap;
    }

    let height = pad_y * 2.0 + ((row + 1) as f64) * row_h;
    LegendLayout { items, height }
}

/// Direction-field arrow segment length in screen pixels matching `renderer.ts`.
pub fn direction_arrow_len(width: f64, height: f64, count: usize) -> f64 {
    let denom = 12.0_f64.max((count as f64).sqrt() * 2.1);
    (width.min(height) / denom).clamp(9.0, 18.0)
}
