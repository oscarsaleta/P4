//! Vector SVG exporter matching `web/src/lib/exportSvg.ts`.

use std::fmt::Write as _;

use p4_engine::{PolylineDto, SingularityDto, ViewKind};

use crate::geometry::{
    direction_arrow_len, flow_arrow_triangles, format_tick, nice_axis_ticks, separatrix_color,
    singularity_color, singularity_shape, split_screen_runs, world_to_screen, ExportCamera,
    LegendGlyph, Rgb, SingularityShape, PL_ANNULUS_RADIUS,
};
use crate::{ExportError, ExportOptions, ExportScene};

fn validate_hex(s: &str) -> Result<String, ExportError> {
    Rgb::from_hex(s)?;
    Ok(esc(s))
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn fmt(n: f64) -> String {
    if n.is_finite() {
        format!("{n:.2}")
    } else {
        "0".to_owned()
    }
}

fn polyline_d(line: &PolylineDto, width: f64, height: f64, cam: ExportCamera) -> Option<String> {
    let runs = split_screen_runs(line, width, height, cam);
    if runs.is_empty() {
        return None;
    }
    let mut d = String::new();
    for run in runs {
        for (i, &[x, y]) in run.iter().enumerate() {
            if !d.is_empty() {
                d.push(' ');
            }
            let cmd = if i == 0 { 'M' } else { 'L' };
            let _ = write!(d, "{cmd}{},{}", fmt(x), fmt(y));
        }
    }
    Some(d)
}

#[allow(clippy::too_many_arguments)]
fn emit_line(
    out: &mut String,
    line: &PolylineDto,
    width: f64,
    height: f64,
    cam: ExportCamera,
    color: &str,
    sw: f64,
    dash: Option<&str>,
) -> Result<(), ExportError> {
    let c = validate_hex(color)?;
    let Some(d) = polyline_d(line, width, height, cam) else {
        return Ok(());
    };
    let dash_attr = match dash {
        Some(da) => format!(" stroke-dasharray=\"{da}\""),
        None => String::new(),
    };
    let _ = writeln!(
        out,
        "<path d=\"{d}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{sw:.2}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{dash_attr} />",
    );
    Ok(())
}

fn emit_flow_arrows(
    out: &mut String,
    line: &PolylineDto,
    width: f64,
    height: f64,
    cam: ExportCamera,
    color: &str,
    line_scale: f64,
) -> Result<(), ExportError> {
    let c = validate_hex(color)?;
    let size = 5.5 * (0.6 + 0.4 * line_scale);
    let tris = flow_arrow_triangles(line, width, height, cam, size);
    if tris.is_empty() {
        return Ok(());
    }
    for [p1, p2, p3] in tris {
        let _ = writeln!(
            out,
            "<polygon points=\"{},{} {},{} {},{}\" fill=\"{c}\" />",
            fmt(p1[0]),
            fmt(p1[1]),
            fmt(p2[0]),
            fmt(p2[1]),
            fmt(p3[0]),
            fmt(p3[1]),
        );
    }
    Ok(())
}

fn emit_singularity(
    out: &mut String,
    s: &SingularityDto,
    width: f64,
    height: f64,
    cam: ExportCamera,
    scene: &ExportScene,
    line_scale: f64,
) -> Result<(), ExportError> {
    let Some([u, v]) = s.view_pos else {
        return Ok(());
    };
    if !u.is_finite() || !v.is_finite() {
        return Ok(());
    }
    let [x, y] = world_to_screen(u, v, width, height, cam);
    let color = validate_hex(singularity_color(s, &scene.palette))?;
    let r = 5.0 * (0.7 + 0.3 * line_scale);
    let sw = 2.0 * line_scale;

    match singularity_shape(&s.kind) {
        SingularityShape::Square => {
            let _ = writeln!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{color}\" />",
                fmt(x - r),
                fmt(y - r),
                fmt(r * 2.0),
                fmt(r * 2.0),
            );
        }
        SingularityShape::Diamond => {
            let d = r + 1.0;
            let _ = writeln!(
                out,
                "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{color}\" />",
                fmt(x),
                fmt(y - d),
                fmt(x + d),
                fmt(y),
                fmt(x),
                fmt(y + d),
                fmt(x - d),
                fmt(y),
            );
        }
        SingularityShape::Triangle => {
            let d = r + 1.0;
            let _ = writeln!(
                out,
                "<polygon points=\"{},{} {},{} {},{}\" fill=\"{color}\" />",
                fmt(x),
                fmt(y - d),
                fmt(x + d),
                fmt(y + r),
                fmt(x - d),
                fmt(y + r),
            );
        }
        SingularityShape::RingDot => {
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{sw:.2}\" /><circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\" />",
                fmt(x),
                fmt(y),
                fmt(r + 2.0),
                fmt(x),
                fmt(y),
                fmt((r - 2.0).max(1.5)),
            );
        }
        SingularityShape::HollowDiamond => {
            let d = r + 1.0;
            let _ = writeln!(
                out,
                "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{color}\" stroke-width=\"{sw:.2}\" />",
                fmt(x),
                fmt(y - d),
                fmt(x + d),
                fmt(y),
                fmt(x),
                fmt(y + d),
                fmt(x - d),
                fmt(y),
                esc(&scene.palette.background),
            );
        }
        SingularityShape::Cross => {
            let _ = writeln!(
                out,
                "<path d=\"M{},{} L{},{} M{},{} L{},{}\" stroke=\"{color}\" stroke-width=\"{sw:.2}\" stroke-linecap=\"round\" />",
                fmt(x - r),
                fmt(y - r),
                fmt(x + r),
                fmt(y + r),
                fmt(x + r),
                fmt(y - r),
                fmt(x - r),
                fmt(y + r),
            );
        }
    }
    Ok(())
}

pub(crate) fn render_svg(
    scene: &ExportScene,
    options: &ExportOptions,
) -> Result<String, ExportError> {
    let layout = options.resolve(scene)?;
    let w = layout.width;
    let h = layout.height;
    let total_h = layout.total_height;
    let cam = layout.cam;
    let ls = layout.line_scale;
    let pal = &scene.palette;
    let bg = validate_hex(&pal.background)?;
    let fg = validate_hex(&pal.foreground)?;

    let mut out = String::with_capacity(4096);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\">",
        w.round() as u32,
        total_h.round() as u32,
        w.round() as u32,
        total_h.round() as u32,
    );
    if let Some(ref title) = options.title {
        let _ = writeln!(out, "<title>{}</title>", esc(title));
    }
    let _ = writeln!(
        out,
        "<defs><clipPath id=\"p4-clip\"><rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" /></clipPath></defs>",
        w.round() as u32,
        h.round() as u32,
    );
    let _ = writeln!(
        out,
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{bg}\" />",
        w.round() as u32,
        total_h.round() as u32,
    );
    out.push_str("<g clip-path=\"url(#p4-clip)\">\n");

    let [ox, oy] = world_to_screen(0.0, 0.0, w, h, cam);

    if options.include_axes {
        let _ = writeln!(
            out,
            "<g stroke=\"{fg}\" stroke-opacity=\"0.2\" stroke-width=\"{:.2}\"><line x1=\"0\" y1=\"{}\" x2=\"{}\" y2=\"{}\" /><line x1=\"{}\" y1=\"0\" x2=\"{}\" y2=\"{}\" /></g>",
            ls,
            fmt(oy),
            fmt(w),
            fmt(oy),
            fmt(ox),
            fmt(ox),
            fmt(h),
        );
        if scene.view.kind == ViewKind::Plane {
            let (_, x_ticks, y_ticks) = nice_axis_ticks(w, h, cam);
            let _ = writeln!(
                out,
                "<g stroke=\"{fg}\" fill=\"{fg}\" stroke-opacity=\"0.45\" fill-opacity=\"0.45\" stroke-width=\"1\" font-family=\"ui-monospace, SFMono-Regular, Menlo, monospace\" font-size=\"11\">"
            );
            for t in x_ticks {
                let [sx, _] = world_to_screen(t, 0.0, w, h, cam);
                let _ = writeln!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" /><text x=\"{}\" y=\"{}\" stroke=\"none\">{}</text>",
                    fmt(sx),
                    fmt(oy - 3.0),
                    fmt(sx),
                    fmt(oy + 3.0),
                    fmt(sx + 2.0),
                    fmt(oy + 12.0),
                    esc(&format_tick(t)),
                );
            }
            for t in y_ticks {
                let [_, sy] = world_to_screen(0.0, t, w, h, cam);
                let _ = writeln!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" /><text x=\"{}\" y=\"{}\" stroke=\"none\">{}</text>",
                    fmt(ox - 3.0),
                    fmt(sy),
                    fmt(ox + 3.0),
                    fmt(sy),
                    fmt(ox + 5.0),
                    fmt(sy - 2.0),
                    esc(&format_tick(t)),
                );
            }
            out.push_str("</g>\n");
        }
    }

    if scene.view.kind == ViewKind::Disc {
        if scene.has_sing_inf() {
            let deg_inf = validate_hex(&pal.degenerate_inf)?;
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{deg_inf}\" stroke-opacity=\"1\" stroke-width=\"{:.2}\" />",
                fmt(ox),
                fmt(oy),
                fmt(cam.scale),
                2.2 * ls,
            );
        } else {
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{fg}\" stroke-opacity=\"0.85\" stroke-width=\"{:.2}\" />",
                fmt(ox),
                fmt(oy),
                fmt(cam.scale),
                1.6 * ls,
            );
        }
        if let Some(ref st) = scene.study {
            if st.p != 1 || st.q != 1 {
                let _ = writeln!(
                    out,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{fg}\" stroke-opacity=\"0.35\" stroke-width=\"{:.2}\" stroke-dasharray=\"4 4\" />",
                    fmt(ox),
                    fmt(oy),
                    fmt(cam.scale * PL_ANNULUS_RADIUS),
                    ls,
                );
            }
        }
    }

    if !scene.direction_field.is_empty() {
        let arrow_len = direction_arrow_len(w, h, scene.direction_field.len());
        let head_len = 3.5;
        let _ = writeln!(
            out,
            "<g stroke=\"{fg}\" fill=\"{fg}\" stroke-opacity=\"0.36\" fill-opacity=\"0.36\" stroke-width=\"{:.2}\" stroke-linecap=\"round\">",
            1.1 * ls
        );
        for a in &scene.direction_field {
            let [u, v] = a.pos;
            let [dx, dy] = a.dir;
            if !u.is_finite() || !v.is_finite() || !dx.is_finite() || !dy.is_finite() {
                continue;
            }
            let [sx, sy] = world_to_screen(u, v, w, h, cam);
            let ndx = dx;
            let ndy = -dy;
            let x0 = sx - 0.5 * arrow_len * ndx;
            let y0 = sy - 0.5 * arrow_len * ndy;
            let x1 = sx + 0.5 * arrow_len * ndx;
            let y1 = sy + 0.5 * arrow_len * ndy;
            let px = -ndy;
            let py = ndx;
            let _ = writeln!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" />",
                fmt(x0),
                fmt(y0),
                fmt(x1),
                fmt(y1),
            );
            let _ = writeln!(
                out,
                "<polygon points=\"{},{} {},{} {},{}\" stroke=\"none\" />",
                fmt(x1),
                fmt(y1),
                fmt(x1 - head_len * ndx + 0.55 * head_len * px),
                fmt(y1 - head_len * ndy + 0.55 * head_len * py),
                fmt(x1 - head_len * ndx - 0.55 * head_len * px),
                fmt(y1 - head_len * ndy - 0.55 * head_len * py),
            );
        }
        out.push_str("</g>\n");
    }

    if let Some(ref st) = scene.study {
        for c in &st.gcf_curves {
            emit_line(&mut out, c, w, h, cam, &pal.gcf, 1.5 * ls, Some("6 4"))?;
        }
        for c in &st.separating_curves {
            match c.filippov_mode.as_deref() {
                Some("sliding") => emit_line(
                    &mut out,
                    c,
                    w,
                    h,
                    cam,
                    &pal.filippov_sliding,
                    3.0 * ls,
                    None,
                )?,
                Some("escaping") => emit_line(
                    &mut out,
                    c,
                    w,
                    h,
                    cam,
                    &pal.filippov_escaping,
                    2.6 * ls,
                    Some("2 4"),
                )?,
                _ => emit_line(
                    &mut out,
                    c,
                    w,
                    h,
                    cam,
                    &pal.separating_curve,
                    1.8 * ls,
                    Some("6 4"),
                )?,
            }
        }
    }

    for c in &scene.arbitrary_curves {
        emit_line(&mut out, c, w, h, cam, &pal.arbitrary_curve, 1.5 * ls, None)?;
    }
    for c in &scene.isoclines {
        emit_line(&mut out, c, w, h, cam, &pal.isocline, 1.2 * ls, Some("3 3"))?;
    }

    for orb in &scene.orbits {
        for seg in &orb.segments {
            emit_line(&mut out, seg, w, h, cam, &pal.orbit, 1.5 * ls, None)?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut out, seg, w, h, cam, &pal.orbit, ls)?;
            }
        }
    }
    for sep in &scene.separatrices {
        for seg in &sep.segments {
            let col = separatrix_color(seg, pal);
            emit_line(&mut out, seg, w, h, cam, col, 1.8 * ls, None)?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut out, seg, w, h, cam, col, ls)?;
            }
        }
    }
    for lc in &scene.limit_cycles {
        let col = if lc.stability == "unstable" {
            &pal.limit_cycle_unstable
        } else {
            &pal.limit_cycle_stable
        };
        for seg in &lc.orbit.segments {
            emit_line(&mut out, seg, w, h, cam, col, 2.4 * ls, None)?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut out, seg, w, h, cam, col, ls)?;
            }
        }
    }

    for c in &scene.connections {
        let Some([u, v]) = c.view_pos else { continue };
        if !u.is_finite() || !v.is_finite() {
            continue;
        }
        let [sx, sy] = world_to_screen(u, v, w, h, cam);
        let col = if c.kind == "homoclinic" {
            "#9333ea"
        } else {
            "#0284c7"
        };
        let _ = writeln!(
            out,
            "<circle cx=\"{}\" cy=\"{}\" r=\"10\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{:.2}\" stroke-dasharray=\"4 3\" />",
            fmt(sx),
            fmt(sy),
            2.0 * ls,
        );
    }

    if let Some(ref st) = scene.study {
        for s in &st.singularities {
            emit_singularity(&mut out, s, w, h, cam, scene, ls)?;
        }
    }

    out.push_str("</g>\n");

    if options.include_frame {
        let _ = writeln!(
            out,
            "<rect x=\"0.5\" y=\"0.5\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{fg}\" stroke-opacity=\"0.22\" stroke-width=\"1\" />",
            fmt(w - 1.0),
            fmt(h - 1.0),
        );
    }

    if let Some(ref legend) = layout.legend {
        let _ = writeln!(
            out,
            "<line x1=\"0\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{fg}\" stroke-opacity=\"0.18\" stroke-width=\"1\" />",
            fmt(h),
            fmt(w),
            fmt(h),
        );
        let _ = writeln!(
            out,
            "<g font-family=\"system-ui, sans-serif\" font-size=\"11\" fill=\"{fg}\">"
        );
        for item in &legend.items {
            let entry = &item.entry;
            let x = item.x;
            let ly = h + item.y_offset + 4.0;
            let c = validate_hex(&entry.color)?;
            match entry.glyph {
                LegendGlyph::Square => {
                    let _ = writeln!(
                        out,
                        "<rect x=\"{}\" y=\"{}\" width=\"8\" height=\"8\" fill=\"{c}\" />",
                        fmt(x),
                        fmt(ly - 8.0),
                    );
                }
                LegendGlyph::Diamond => {
                    let _ = writeln!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{c}\" />",
                        fmt(x + 4.0),
                        fmt(ly - 9.0),
                        fmt(x + 9.0),
                        fmt(ly - 4.0),
                        fmt(x + 4.0),
                        fmt(ly + 1.0),
                        fmt(x - 1.0),
                        fmt(ly - 4.0),
                    );
                }
                LegendGlyph::Triangle => {
                    let _ = writeln!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{}\" fill=\"{c}\" />",
                        fmt(x + 4.0),
                        fmt(ly - 9.0),
                        fmt(x + 9.0),
                        fmt(ly),
                        fmt(x - 1.0),
                        fmt(ly),
                    );
                }
                LegendGlyph::Cross => {
                    let _ = writeln!(
                        out,
                        "<path d=\"M{},{} L{},{} M{},{} L{},{}\" stroke=\"{c}\" stroke-width=\"1.8\" />",
                        fmt(x),
                        fmt(ly - 8.0),
                        fmt(x + 8.0),
                        fmt(ly),
                        fmt(x + 8.0),
                        fmt(ly - 8.0),
                        fmt(x),
                        fmt(ly),
                    );
                }
                LegendGlyph::Line => {
                    let _ = writeln!(
                        out,
                        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{c}\" stroke-width=\"2\" />",
                        fmt(x),
                        fmt(ly - 4.0),
                        fmt(x + 12.0),
                        fmt(ly - 4.0),
                    );
                }
                LegendGlyph::RingDot => {
                    let _ = writeln!(
                        out,
                        "<circle cx=\"{}\" cy=\"{}\" r=\"4.5\" fill=\"none\" stroke=\"{c}\" stroke-width=\"1.5\" /><circle cx=\"{}\" cy=\"{}\" r=\"1.8\" fill=\"{c}\" />",
                        fmt(x + 4.0),
                        fmt(ly - 4.0),
                        fmt(x + 4.0),
                        fmt(ly - 4.0),
                    );
                }
                LegendGlyph::HollowDiamond => {
                    let _ = writeln!(
                        out,
                        "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{bg}\" stroke=\"{c}\" stroke-width=\"1.5\" />",
                        fmt(x + 4.0),
                        fmt(ly - 9.0),
                        fmt(x + 9.0),
                        fmt(ly - 4.0),
                        fmt(x + 4.0),
                        fmt(ly + 1.0),
                        fmt(x - 1.0),
                        fmt(ly - 4.0),
                    );
                }
            }
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\">{}</text>",
                fmt(x + 14.0),
                fmt(ly),
                esc(entry.label),
            );
        }
        out.push_str("</g>\n");
    }

    out.push_str("</svg>\n");
    Ok(out)
}
