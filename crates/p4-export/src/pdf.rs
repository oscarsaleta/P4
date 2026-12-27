//! Pure-Rust vector PDF 1.4 exporter.
//!
//! Emits real vector paths, cubic Bézier circles, clipping, opacity via
//! `ExtGState`, and built-in `/Helvetica` Type1 text with an exact byte-offset
//! `xref` table.

use std::fmt::Write as _;

use p4_engine::{PolylineDto, SingularityDto, ViewKind};

use crate::geometry::{
    direction_arrow_len, flow_arrow_triangles, format_tick, nice_axis_ticks, separatrix_color,
    singularity_color, singularity_shape, split_screen_runs, world_to_screen, ExportCamera,
    LegendGlyph, Rgb, SingularityShape, PL_ANNULUS_RADIUS,
};
use crate::{ExportError, ExportOptions, ExportScene};

/// Cubic Bézier handle ratio for approximating a circle quadrant.
const KAPPA: f64 = 0.552_284_749_830_793_6;

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            '–' | '—' => out.push('-'),
            '−' => out.push('-'),
            _ => out.push('?'),
        }
    }
    out
}

fn set_stroke(buf: &mut String, hex: &str) -> Result<(), ExportError> {
    let [r, g, b] = Rgb::from_hex(hex)?.to_unit_f64();
    let _ = writeln!(buf, "{r:.4} {g:.4} {b:.4} RG");
    Ok(())
}

fn set_fill(buf: &mut String, hex: &str) -> Result<(), ExportError> {
    let [r, g, b] = Rgb::from_hex(hex)?.to_unit_f64();
    let _ = writeln!(buf, "{r:.4} {g:.4} {b:.4} rg");
    Ok(())
}

fn push_circle_path(buf: &mut String, cx: f64, cy: f64, r: f64) {
    let k = KAPPA * r;
    let _ = writeln!(buf, "{:.2} {:.2} m", cx + r, cy);
    let _ = writeln!(
        buf,
        "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
        cx + r,
        cy + k,
        cx + k,
        cy + r,
        cx,
        cy + r
    );
    let _ = writeln!(
        buf,
        "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
        cx - k,
        cy + r,
        cx - r,
        cy + k,
        cx - r,
        cy
    );
    let _ = writeln!(
        buf,
        "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
        cx - r,
        cy - k,
        cx - k,
        cy - r,
        cx,
        cy - r
    );
    let _ = writeln!(
        buf,
        "{:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c",
        cx + k,
        cy - r,
        cx + r,
        cy - k,
        cx + r,
        cy
    );
    buf.push_str("h\n");
}

fn draw_text(buf: &mut String, x: f64, y: f64, size: f64, text: &str) {
    let _ = writeln!(
        buf,
        "BT /F1 {size:.1} Tf 1 0 0 1 {x:.2} {y:.2} Tm ({}) Tj ET",
        pdf_escape(text)
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_line(
    buf: &mut String,
    line: &PolylineDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    hex: &str,
    sw: f64,
    dash: Option<&str>,
) -> Result<(), ExportError> {
    let runs = split_screen_runs(line, w, h, cam);
    if runs.is_empty() {
        return Ok(());
    }
    set_stroke(buf, hex)?;
    let _ = writeln!(buf, "{sw:.2} w 1 J 1 j");
    match dash {
        Some(d) => {
            let _ = writeln!(buf, "[{d}] 0 d");
        }
        None => buf.push_str("[] 0 d\n"),
    }
    for run in runs {
        for (i, &[sx, sy]) in run.iter().enumerate() {
            let py = total_h - sy;
            let op = if i == 0 { 'm' } else { 'l' };
            let _ = writeln!(buf, "{sx:.2} {py:.2} {op}");
        }
    }
    buf.push_str("S\n");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_flow_arrows(
    buf: &mut String,
    line: &PolylineDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    hex: &str,
    line_scale: f64,
) -> Result<(), ExportError> {
    let size = 5.5 * (0.6 + 0.4 * line_scale);
    let tris = flow_arrow_triangles(line, w, h, cam, size);
    if tris.is_empty() {
        return Ok(());
    }
    set_fill(buf, hex)?;
    for [p1, p2, p3] in tris {
        let _ = writeln!(
            buf,
            "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f",
            p1[0],
            total_h - p1[1],
            p2[0],
            total_h - p2[1],
            p3[0],
            total_h - p3[1],
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_singularity(
    buf: &mut String,
    s: &SingularityDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    scene: &ExportScene,
    ls: f64,
) -> Result<(), ExportError> {
    let Some([u, v]) = s.view_pos else {
        return Ok(());
    };
    if !u.is_finite() || !v.is_finite() {
        return Ok(());
    }
    let [sx, sy] = world_to_screen(u, v, w, h, cam);
    let py = total_h - sy;
    let color = singularity_color(s, &scene.palette);
    let r = 5.0 * (0.7 + 0.3 * ls);
    let sw = 2.0 * ls;
    buf.push_str("[] 0 d\n");

    match singularity_shape(&s.kind) {
        SingularityShape::Square => {
            set_fill(buf, color)?;
            let _ = writeln!(
                buf,
                "{:.2} {:.2} {:.2} {:.2} re f",
                sx - r,
                py - r,
                r * 2.0,
                r * 2.0
            );
        }
        SingularityShape::Diamond => {
            let d = r + 1.0;
            set_fill(buf, color)?;
            let _ = writeln!(
                buf,
                "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h f",
                sx,
                py + d,
                sx + d,
                py,
                sx,
                py - d,
                sx - d,
                py,
            );
        }
        SingularityShape::Triangle => {
            let d = r + 1.0;
            set_fill(buf, color)?;
            let _ = writeln!(
                buf,
                "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f",
                sx,
                py + d,
                sx + d,
                py - r,
                sx - d,
                py - r,
            );
        }
        SingularityShape::RingDot => {
            set_stroke(buf, color)?;
            set_fill(buf, color)?;
            let _ = writeln!(buf, "{sw:.2} w");
            push_circle_path(buf, sx, py, r + 2.0);
            buf.push_str("S\n");
            push_circle_path(buf, sx, py, (r - 2.0).max(1.5));
            buf.push_str("f\n");
        }
        SingularityShape::HollowDiamond => {
            let d = r + 1.0;
            set_fill(buf, &scene.palette.background)?;
            set_stroke(buf, color)?;
            let _ = writeln!(buf, "{sw:.2} w");
            let _ = writeln!(
                buf,
                "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h B",
                sx,
                py + d,
                sx + d,
                py,
                sx,
                py - d,
                sx - d,
                py,
            );
        }
        SingularityShape::Cross => {
            set_stroke(buf, color)?;
            let _ = writeln!(
                buf,
                "{sw:.2} w 1 J {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} m {:.2} {:.2} l S",
                sx - r,
                py - r,
                sx + r,
                py + r,
                sx - r,
                py + r,
                sx + r,
                py - r,
            );
        }
    }
    Ok(())
}

pub(crate) fn render_pdf(
    scene: &ExportScene,
    options: &ExportOptions,
) -> Result<Vec<u8>, ExportError> {
    let layout = options.resolve(scene)?;
    let w = layout.width;
    let h = layout.height;
    let total_h = layout.total_height;
    let cam = layout.cam;
    let ls = layout.line_scale;
    let pal = &scene.palette;

    let mut content = String::with_capacity(4096);

    // Full page background
    set_fill(&mut content, &pal.background)?;
    let _ = writeln!(content, "0 0 {w:.2} {total_h:.2} re f");

    // Clipped plot region (top `h` points in PDF coordinates)
    content.push_str("q\n");
    let _ = writeln!(content, "0 {:.2} {w:.2} {h:.2} re W n", total_h - h);

    let [ox, oy_scr] = world_to_screen(0.0, 0.0, w, h, cam);
    let oy = total_h - oy_scr;

    if options.include_axes {
        content.push_str("q /GS20 gs\n");
        set_stroke(&mut content, &pal.foreground)?;
        let _ = writeln!(
            content,
            "{ls:.2} w [] 0 d 0 {oy:.2} m {w:.2} {oy:.2} l {ox:.2} {:.2} m {ox:.2} {total_h:.2} l S",
            total_h - h
        );
        content.push_str("Q\n");

        if scene.view.kind == ViewKind::Plane {
            let (_, x_ticks, y_ticks) = nice_axis_ticks(w, h, cam);
            content.push_str("q /GS45 gs\n");
            set_stroke(&mut content, &pal.foreground)?;
            set_fill(&mut content, &pal.foreground)?;
            content.push_str("1 w [] 0 d\n");
            for t in x_ticks {
                let [sx, _] = world_to_screen(t, 0.0, w, h, cam);
                let _ = writeln!(
                    content,
                    "{sx:.2} {:.2} m {sx:.2} {:.2} l S",
                    oy - 3.0,
                    oy + 3.0
                );
                draw_text(&mut content, sx + 2.0, oy - 12.0, 9.5, &format_tick(t));
            }
            for t in y_ticks {
                let [_, sy] = world_to_screen(0.0, t, w, h, cam);
                let py = total_h - sy;
                let _ = writeln!(
                    content,
                    "{:.2} {py:.2} m {:.2} {py:.2} l S",
                    ox - 3.0,
                    ox + 3.0
                );
                draw_text(&mut content, ox + 5.0, py + 2.0, 9.5, &format_tick(t));
            }
            content.push_str("Q\n");
        }
    }

    if scene.view.kind == ViewKind::Disc {
        if scene.has_sing_inf() {
            content.push_str("q\n");
            set_stroke(&mut content, &pal.degenerate_inf)?;
            let _ = writeln!(content, "{:.2} w [] 0 d", 2.2 * ls);
            push_circle_path(&mut content, ox, oy, cam.scale);
            content.push_str("S\nQ\n");
        } else {
            content.push_str("q /GS85 gs\n");
            set_stroke(&mut content, &pal.foreground)?;
            let _ = writeln!(content, "{:.2} w [] 0 d", 1.6 * ls);
            push_circle_path(&mut content, ox, oy, cam.scale);
            content.push_str("S\nQ\n");
        }

        if let Some(ref st) = scene.study {
            if st.p != 1 || st.q != 1 {
                content.push_str("q /GS36 gs\n");
                set_stroke(&mut content, &pal.foreground)?;
                let _ = writeln!(content, "{ls:.2} w [4 4] 0 d");
                push_circle_path(&mut content, ox, oy, cam.scale * PL_ANNULUS_RADIUS);
                content.push_str("S\nQ\n");
            }
        }
    }

    if !scene.direction_field.is_empty() {
        let arrow_len = direction_arrow_len(w, h, scene.direction_field.len());
        let head_len = 3.5;
        content.push_str("q /GS36 gs\n");
        set_stroke(&mut content, &pal.foreground)?;
        set_fill(&mut content, &pal.foreground)?;
        let _ = writeln!(content, "{:.2} w 1 J [] 0 d", 1.1 * ls);
        for a in &scene.direction_field {
            let [u, v] = a.pos;
            let [dx, dy] = a.dir;
            if !u.is_finite() || !v.is_finite() || !dx.is_finite() || !dy.is_finite() {
                continue;
            }
            let [sx, sy] = world_to_screen(u, v, w, h, cam);
            let py = total_h - sy;
            let x0 = sx - 0.5 * arrow_len * dx;
            let y0 = py - 0.5 * arrow_len * dy;
            let x1 = sx + 0.5 * arrow_len * dx;
            let y1 = py + 0.5 * arrow_len * dy;
            let nx = -dy;
            let ny = dx;
            let _ = writeln!(content, "{x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S");
            let _ = writeln!(
                content,
                "{x1:.2} {y1:.2} m {:.2} {:.2} l {:.2} {:.2} l h f",
                x1 - head_len * dx + 0.55 * head_len * nx,
                y1 - head_len * dy + 0.55 * head_len * ny,
                x1 - head_len * dx - 0.55 * head_len * nx,
                y1 - head_len * dy - 0.55 * head_len * ny,
            );
        }
        content.push_str("Q\n");
    }

    if let Some(ref st) = scene.study {
        for c in &st.gcf_curves {
            emit_line(
                &mut content,
                c,
                w,
                h,
                total_h,
                cam,
                &pal.gcf,
                1.5 * ls,
                Some("6 4"),
            )?;
        }
        for c in &st.separating_curves {
            match c.filippov_mode.as_deref() {
                Some("sliding") => emit_line(
                    &mut content,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    &pal.filippov_sliding,
                    3.0 * ls,
                    None,
                )?,
                Some("escaping") => emit_line(
                    &mut content,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    &pal.filippov_escaping,
                    2.6 * ls,
                    Some("2 4"),
                )?,
                _ => emit_line(
                    &mut content,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    &pal.separating_curve,
                    1.8 * ls,
                    Some("6 4"),
                )?,
            }
        }
    }

    for c in &scene.arbitrary_curves {
        emit_line(
            &mut content,
            c,
            w,
            h,
            total_h,
            cam,
            &pal.arbitrary_curve,
            1.5 * ls,
            None,
        )?;
    }
    for c in &scene.isoclines {
        emit_line(
            &mut content,
            c,
            w,
            h,
            total_h,
            cam,
            &pal.isocline,
            1.2 * ls,
            Some("3 3"),
        )?;
    }

    for orb in &scene.orbits {
        for seg in &orb.segments {
            emit_line(
                &mut content,
                seg,
                w,
                h,
                total_h,
                cam,
                &pal.orbit,
                1.5 * ls,
                None,
            )?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut content, seg, w, h, total_h, cam, &pal.orbit, ls)?;
            }
        }
    }
    for sep in &scene.separatrices {
        for seg in &sep.segments {
            let col = separatrix_color(seg, pal);
            emit_line(&mut content, seg, w, h, total_h, cam, col, 1.8 * ls, None)?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut content, seg, w, h, total_h, cam, col, ls)?;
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
            emit_line(&mut content, seg, w, h, total_h, cam, col, 2.4 * ls, None)?;
            if options.show_flow_arrows {
                emit_flow_arrows(&mut content, seg, w, h, total_h, cam, col, ls)?;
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
        set_stroke(&mut content, col)?;
        let _ = writeln!(content, "{:.2} w [4 3] 0 d", 2.0 * ls);
        push_circle_path(&mut content, sx, total_h - sy, 10.0);
        content.push_str("S\n");
    }

    if let Some(ref st) = scene.study {
        for s in &st.singularities {
            emit_singularity(&mut content, s, w, h, total_h, cam, scene, ls)?;
        }
    }

    // End plot clipping
    content.push_str("Q\n");

    if options.include_frame {
        content.push_str("q /GS20 gs\n");
        set_stroke(&mut content, &pal.foreground)?;
        let _ = writeln!(
            content,
            "1 w [] 0 d 0.5 {:.2} {:.2} {:.2} re S",
            total_h - h + 0.5,
            w - 1.0,
            h - 1.0
        );
        content.push_str("Q\n");
    }

    if let Some(ref legend) = layout.legend {
        let sep_y = total_h - h;
        content.push_str("q /GS20 gs\n");
        set_stroke(&mut content, &pal.foreground)?;
        let _ = writeln!(content, "1 w [] 0 d 0 {sep_y:.2} m {w:.2} {sep_y:.2} l S");
        content.push_str("Q\n");

        for item in &legend.items {
            let entry = &item.entry;
            let x = item.x;
            let ly = sep_y - item.y_offset - 4.0;
            match entry.glyph {
                LegendGlyph::Square => {
                    set_fill(&mut content, &entry.color)?;
                    let _ = writeln!(content, "{x:.2} {:.2} 8 8 re f", ly);
                }
                LegendGlyph::Diamond => {
                    set_fill(&mut content, &entry.color)?;
                    let _ = writeln!(
                        content,
                        "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h f",
                        x + 4.0,
                        ly + 9.0,
                        x + 9.0,
                        ly + 4.0,
                        x + 4.0,
                        ly - 1.0,
                        x - 1.0,
                        ly + 4.0,
                    );
                }
                LegendGlyph::Triangle => {
                    set_fill(&mut content, &entry.color)?;
                    let _ = writeln!(
                        content,
                        "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f",
                        x + 4.0,
                        ly + 9.0,
                        x + 9.0,
                        ly,
                        x - 1.0,
                        ly,
                    );
                }
                LegendGlyph::Cross => {
                    set_stroke(&mut content, &entry.color)?;
                    let _ = writeln!(
                        content,
                        "1.8 w [] 0 d {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} m {:.2} {:.2} l S",
                        x,
                        ly,
                        x + 8.0,
                        ly + 8.0,
                        x,
                        ly + 8.0,
                        x + 8.0,
                        ly,
                    );
                }
                LegendGlyph::Line => {
                    set_stroke(&mut content, &entry.color)?;
                    let _ = writeln!(
                        content,
                        "2 w [] 0 d {:.2} {:.2} m {:.2} {:.2} l S",
                        x,
                        ly + 4.0,
                        x + 12.0,
                        ly + 4.0,
                    );
                }
                LegendGlyph::RingDot => {
                    set_stroke(&mut content, &entry.color)?;
                    set_fill(&mut content, &entry.color)?;
                    content.push_str("1.5 w [] 0 d\n");
                    push_circle_path(&mut content, x + 4.0, ly + 4.0, 4.5);
                    content.push_str("S\n");
                    push_circle_path(&mut content, x + 4.0, ly + 4.0, 1.8);
                    content.push_str("f\n");
                }
                LegendGlyph::HollowDiamond => {
                    set_fill(&mut content, &pal.background)?;
                    set_stroke(&mut content, &entry.color)?;
                    content.push_str("1.5 w [] 0 d\n");
                    let _ = writeln!(
                        content,
                        "{:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l {:.2} {:.2} l h B",
                        x + 4.0,
                        ly + 9.0,
                        x + 9.0,
                        ly + 4.0,
                        x + 4.0,
                        ly - 1.0,
                        x - 1.0,
                        ly + 4.0,
                    );
                }
            }
            set_fill(&mut content, &pal.foreground)?;
            draw_text(&mut content, x + 14.0, ly, 10.0, entry.label);
        }
    }

    // Assemble PDF 1.4 objects with exact byte-offset xref table
    let content_bytes = content.as_bytes();
    let title = options.title.as_deref().unwrap_or("P4 Phase Portrait");
    let objs = [
        // 1: Catalog
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_owned(),
        // 2: Pages
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_owned(),
        // 3: Page
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {total_h:.2}] /Resources << /Font << /F1 4 0 R >> /ExtGState << /GS20 << /CA 0.20 /ca 0.20 >> /GS36 << /CA 0.36 /ca 0.36 >> /GS45 << /CA 0.45 /ca 0.45 >> /GS85 << /CA 0.85 /ca 0.85 >> >> >> /Contents 5 0 R >>\nendobj\n"
        ),
        // 4: Type1 Helvetica Font
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_owned(),
        // 5: Content stream
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{}endstream\nendobj\n",
            content_bytes.len(),
            content
        ),
        // 6: Info dict
        format!(
            "6 0 obj\n<< /Title ({}) /Creator (P4 Pure-Rust Exporter) >>\nendobj\n",
            pdf_escape(title)
        ),
    ];

    let mut pdf = Vec::with_capacity(content_bytes.len() + 1024);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = Vec::with_capacity(objs.len() + 1);
    offsets.push(0usize);
    for obj in &objs {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }

    let xref_offset = pdf.len();
    let _ = writeln!(pdf_buf_adapt(&mut pdf), "xref\n0 {}", objs.len() + 1);
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &off in &offsets[1..] {
        let line = format!("{off:010} 00000 n \n");
        pdf.extend_from_slice(line.as_bytes());
    }
    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        objs.len() + 1
    );
    pdf.extend_from_slice(trailer.as_bytes());
    Ok(pdf)
}

struct PdfByteWriter<'a>(&'a mut Vec<u8>);

fn pdf_buf_adapt(v: &mut Vec<u8>) -> PdfByteWriter<'_> {
    PdfByteWriter(v)
}

impl std::fmt::Write for PdfByteWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}
