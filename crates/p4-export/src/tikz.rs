//! Standalone TikZ / LaTeX exporter for publication manuscripts.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use p4_engine::{PolylineDto, SingularityDto, ViewKind};

use crate::geometry::{
    direction_arrow_len, flow_arrow_triangles, format_tick, nice_axis_ticks, separatrix_color,
    singularity_color, singularity_shape, split_screen_runs, world_to_screen, ExportCamera,
    LegendGlyph, Rgb, SingularityShape, PL_ANNULUS_RADIUS,
};
use crate::{ExportError, ExportOptions, ExportScene};

const TARGET_WIDTH_CM: f64 = 12.0;

fn tex_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '−' => out.push('-'),
            c => out.push(c),
        }
    }
    out
}

struct ColorTable {
    map: BTreeMap<String, String>,
    defs: Vec<(String, String)>,
}

impl ColorTable {
    fn new() -> Self {
        Self {
            map: BTreeMap::new(),
            defs: Vec::new(),
        }
    }

    fn intern(&mut self, hex: &str) -> Result<String, ExportError> {
        let upper = Rgb::from_hex(hex)?.to_hex_upper();
        if let Some(name) = self.map.get(&upper) {
            return Ok(name.clone());
        }
        let name = format!("p4c{}", self.defs.len());
        self.map.insert(upper.clone(), name.clone());
        self.defs.push((name.clone(), upper));
        Ok(name)
    }
}

fn to_cm(sx: f64, sy: f64, total_h: f64, scale: f64) -> (f64, f64) {
    (sx * scale, (total_h - sy) * scale)
}

#[allow(clippy::too_many_arguments)]
fn emit_line(
    body: &mut String,
    colors: &mut ColorTable,
    line: &PolylineDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    cm_scale: f64,
    hex: &str,
    pt_width: f64,
    dash: Option<&str>,
) -> Result<(), ExportError> {
    let runs = split_screen_runs(line, w, h, cam);
    if runs.is_empty() {
        return Ok(());
    }
    let cname = colors.intern(hex)?;
    let dash_opt = match dash {
        Some(d) => format!(", {d}"),
        None => String::new(),
    };
    for run in runs {
        let _ = write!(
            body,
            "  \\draw[draw={cname}, line width={pt_width:.2}pt, line join=round, line cap=round{dash_opt}] "
        );
        for (i, &[sx, sy]) in run.iter().enumerate() {
            let (x, y) = to_cm(sx, sy, total_h, cm_scale);
            if i > 0 {
                body.push_str(" -- ");
            }
            let _ = write!(body, "({x:.3},{y:.3})");
        }
        body.push_str(";\n");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_flow_arrows(
    body: &mut String,
    colors: &mut ColorTable,
    line: &PolylineDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    cm_scale: f64,
    hex: &str,
    line_scale: f64,
) -> Result<(), ExportError> {
    let size = 5.5 * (0.6 + 0.4 * line_scale);
    let tris = flow_arrow_triangles(line, w, h, cam, size);
    if tris.is_empty() {
        return Ok(());
    }
    let cname = colors.intern(hex)?;
    for [p1, p2, p3] in tris {
        let (x1, y1) = to_cm(p1[0], p1[1], total_h, cm_scale);
        let (x2, y2) = to_cm(p2[0], p2[1], total_h, cm_scale);
        let (x3, y3) = to_cm(p3[0], p3[1], total_h, cm_scale);
        let _ = writeln!(
            body,
            "  \\fill[{cname}] ({x1:.3},{y1:.3}) -- ({x2:.3},{y2:.3}) -- ({x3:.3},{y3:.3}) -- cycle;"
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn emit_singularity(
    body: &mut String,
    colors: &mut ColorTable,
    s: &SingularityDto,
    w: f64,
    h: f64,
    total_h: f64,
    cam: ExportCamera,
    cm_scale: f64,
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
    let (x, y) = to_cm(sx, sy, total_h, cm_scale);
    let cname = colors.intern(singularity_color(s, &scene.palette))?;
    let bg = colors.intern(&scene.palette.background)?;
    let r = 5.0 * (0.7 + 0.3 * ls) * cm_scale;
    let sw = 1.2 * ls;

    match singularity_shape(&s.kind) {
        SingularityShape::Square => {
            let _ = writeln!(
                body,
                "  \\fill[{cname}] ({:.3},{:.3}) rectangle ({:.3},{:.3});",
                x - r,
                y - r,
                x + r,
                y + r,
            );
        }
        SingularityShape::Diamond => {
            let d = r + cm_scale;
            let _ = writeln!(
                body,
                "  \\fill[{cname}] ({x:.3},{:.3}) -- ({:.3},{y:.3}) -- ({x:.3},{:.3}) -- ({:.3},{y:.3}) -- cycle;",
                y + d,
                x + d,
                y - d,
                x - d,
            );
        }
        SingularityShape::Triangle => {
            let d = r + cm_scale;
            let _ = writeln!(
                body,
                "  \\fill[{cname}] ({x:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- cycle;",
                y + d,
                x + d,
                y - r,
                x - d,
                y - r,
            );
        }
        SingularityShape::RingDot => {
            let _ = writeln!(
                body,
                "  \\draw[{cname}, line width={sw:.2}pt] ({x:.3},{y:.3}) circle[radius={:.3}];",
                r + 2.0 * cm_scale,
            );
            let _ = writeln!(
                body,
                "  \\fill[{cname}] ({x:.3},{y:.3}) circle[radius={:.3}];",
                (r - 2.0 * cm_scale).max(1.5 * cm_scale),
            );
        }
        SingularityShape::HollowDiamond => {
            let d = r + cm_scale;
            let _ = writeln!(
                body,
                "  \\draw[draw={cname}, fill={bg}, line width={sw:.2}pt] ({x:.3},{:.3}) -- ({:.3},{y:.3}) -- ({x:.3},{:.3}) -- ({:.3},{y:.3}) -- cycle;",
                y + d,
                x + d,
                y - d,
                x - d,
            );
        }
        SingularityShape::Cross => {
            let _ = writeln!(
                body,
                "  \\draw[{cname}, line width={sw:.2}pt, line cap=round] ({:.3},{:.3}) -- ({:.3},{:.3}) ({:.3},{:.3}) -- ({:.3},{:.3});",
                x - r,
                y - r,
                x + r,
                y + r,
                x - r,
                y + r,
                x + r,
                y - r,
            );
        }
    }
    Ok(())
}

pub(crate) fn render_tikz(
    scene: &ExportScene,
    options: &ExportOptions,
) -> Result<String, ExportError> {
    let layout = options.resolve(scene)?;
    let w = layout.width;
    let h = layout.height;
    let total_h = layout.total_height;
    let cam = layout.cam;
    let ls = layout.line_scale;
    let cm_scale = TARGET_WIDTH_CM / w;
    let pal = &scene.palette;
    let pt_scale = 0.65 * ls;

    let mut colors = ColorTable::new();
    let bg = colors.intern(&pal.background)?;
    let fg = colors.intern(&pal.foreground)?;

    let mut body = String::with_capacity(4096);
    let _ = writeln!(
        body,
        "  \\fill[{bg}] (0,0) rectangle ({:.3},{:.3});",
        w * cm_scale,
        total_h * cm_scale,
    );
    body.push_str("  \\begin{scope}\n");
    let _ = writeln!(
        body,
        "  \\clip (0,{:.3}) rectangle ({:.3},{:.3});",
        (total_h - h) * cm_scale,
        w * cm_scale,
        total_h * cm_scale,
    );

    let [ox_s, oy_s] = world_to_screen(0.0, 0.0, w, h, cam);
    let (ox, oy) = to_cm(ox_s, oy_s, total_h, cm_scale);
    let top_y = total_h * cm_scale;
    let bot_y = (total_h - h) * cm_scale;
    let max_x = w * cm_scale;

    if options.include_axes {
        let _ = writeln!(
            body,
            "  \\draw[{fg}, opacity=0.20, line width={:.2}pt] (0,{oy:.3}) -- ({max_x:.3},{oy:.3}) ({ox:.3},{bot_y:.3}) -- ({ox:.3},{top_y:.3});",
            0.6 * ls,
        );
        if scene.view.kind == ViewKind::Plane {
            let (_, x_ticks, y_ticks) = nice_axis_ticks(w, h, cam);
            for t in x_ticks {
                let [sx, _] = world_to_screen(t, 0.0, w, h, cam);
                let tx = sx * cm_scale;
                let _ = writeln!(
                    body,
                    "  \\draw[{fg}, opacity=0.45, line width=0.5pt] ({tx:.3},{:.3}) -- ({tx:.3},{:.3}) node[below right, font=\\tiny, opacity=0.6] {{{}}};",
                    oy - 0.06,
                    oy + 0.06,
                    tex_escape(&format_tick(t)),
                );
            }
            for t in y_ticks {
                let [_, sy] = world_to_screen(0.0, t, w, h, cam);
                let (_, ty) = to_cm(0.0, sy, total_h, cm_scale);
                let _ = writeln!(
                    body,
                    "  \\draw[{fg}, opacity=0.45, line width=0.5pt] ({:.3},{ty:.3}) -- ({:.3},{ty:.3}) node[right, font=\\tiny, opacity=0.6] {{{}}};",
                    ox - 0.06,
                    ox + 0.06,
                    tex_escape(&format_tick(t)),
                );
            }
        }
    }

    if scene.view.kind == ViewKind::Disc {
        if scene.has_sing_inf() {
            let deg_inf = colors.intern(&pal.degenerate_inf)?;
            let _ = writeln!(
                body,
                "  \\draw[{deg_inf}, opacity=1, line width={:.2}pt] ({ox:.3},{oy:.3}) circle[radius={:.3}];",
                1.6 * ls,
                cam.scale * cm_scale,
            );
        } else {
            let _ = writeln!(
                body,
                "  \\draw[{fg}, opacity=0.85, line width={:.2}pt] ({ox:.3},{oy:.3}) circle[radius={:.3}];",
                1.1 * ls,
                cam.scale * cm_scale,
            );
        }
        if let Some(ref st) = scene.study {
            if st.p != 1 || st.q != 1 {
                let _ = writeln!(
                    body,
                    "  \\draw[{fg}, opacity=0.35, line width={:.2}pt, dashed] ({ox:.3},{oy:.3}) circle[radius={:.3}];",
                    0.6 * ls,
                    cam.scale * PL_ANNULUS_RADIUS * cm_scale,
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
            let (cx, cy) = to_cm(sx, sy, total_h, cm_scale);
            let l = arrow_len * cm_scale * 0.5;
            let hl = head_len * cm_scale;
            let x0 = cx - l * dx;
            let y0 = cy - l * dy;
            let x1 = cx + l * dx;
            let y1 = cy + l * dy;
            let nx = -dy;
            let ny = dx;
            let _ = writeln!(
                body,
                "  \\draw[{fg}, opacity=0.36, line width={:.2}pt] ({x0:.3},{y0:.3}) -- ({x1:.3},{y1:.3});",
                0.6 * ls
            );
            let _ = writeln!(
                body,
                "  \\fill[{fg}, opacity=0.36] ({x1:.3},{y1:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- cycle;",
                x1 - hl * dx + 0.55 * hl * nx,
                y1 - hl * dy + 0.55 * hl * ny,
                x1 - hl * dx - 0.55 * hl * nx,
                y1 - hl * dy - 0.55 * hl * ny,
            );
        }
    }

    if let Some(ref st) = scene.study {
        for c in &st.gcf_curves {
            emit_line(
                &mut body,
                &mut colors,
                c,
                w,
                h,
                total_h,
                cam,
                cm_scale,
                &pal.gcf,
                1.5 * pt_scale,
                Some("dashed"),
            )?;
        }
        for c in &st.separating_curves {
            match c.filippov_mode.as_deref() {
                Some("sliding") => emit_line(
                    &mut body,
                    &mut colors,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    &pal.filippov_sliding,
                    3.0 * pt_scale,
                    None,
                )?,
                Some("escaping") => emit_line(
                    &mut body,
                    &mut colors,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    &pal.filippov_escaping,
                    2.6 * pt_scale,
                    Some("dotted"),
                )?,
                _ => emit_line(
                    &mut body,
                    &mut colors,
                    c,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    &pal.separating_curve,
                    1.8 * pt_scale,
                    Some("dashed"),
                )?,
            }
        }
    }

    for c in &scene.arbitrary_curves {
        emit_line(
            &mut body,
            &mut colors,
            c,
            w,
            h,
            total_h,
            cam,
            cm_scale,
            &pal.arbitrary_curve,
            1.5 * pt_scale,
            None,
        )?;
    }
    for c in &scene.isoclines {
        emit_line(
            &mut body,
            &mut colors,
            c,
            w,
            h,
            total_h,
            cam,
            cm_scale,
            &pal.isocline,
            1.2 * pt_scale,
            Some("densely dashed"),
        )?;
    }

    for orb in &scene.orbits {
        for seg in &orb.segments {
            emit_line(
                &mut body,
                &mut colors,
                seg,
                w,
                h,
                total_h,
                cam,
                cm_scale,
                &pal.orbit,
                1.5 * pt_scale,
                None,
            )?;
            if options.show_flow_arrows {
                emit_flow_arrows(
                    &mut body,
                    &mut colors,
                    seg,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    &pal.orbit,
                    ls,
                )?;
            }
        }
    }
    for sep in &scene.separatrices {
        for seg in &sep.segments {
            let col = separatrix_color(seg, pal);
            emit_line(
                &mut body,
                &mut colors,
                seg,
                w,
                h,
                total_h,
                cam,
                cm_scale,
                col,
                1.8 * pt_scale,
                None,
            )?;
            if options.show_flow_arrows {
                emit_flow_arrows(
                    &mut body,
                    &mut colors,
                    seg,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    col,
                    ls,
                )?;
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
            emit_line(
                &mut body,
                &mut colors,
                seg,
                w,
                h,
                total_h,
                cam,
                cm_scale,
                col,
                2.4 * pt_scale,
                None,
            )?;
            if options.show_flow_arrows {
                emit_flow_arrows(
                    &mut body,
                    &mut colors,
                    seg,
                    w,
                    h,
                    total_h,
                    cam,
                    cm_scale,
                    col,
                    ls,
                )?;
            }
        }
    }

    for c in &scene.connections {
        let Some([u, v]) = c.view_pos else { continue };
        if !u.is_finite() || !v.is_finite() {
            continue;
        }
        let [sx, sy] = world_to_screen(u, v, w, h, cam);
        let (x, y) = to_cm(sx, sy, total_h, cm_scale);
        let col = colors.intern(if c.kind == "homoclinic" {
            "#9333ea"
        } else {
            "#0284c7"
        })?;
        let _ = writeln!(
            body,
            "  \\draw[{col}, line width={:.2}pt, dashed] ({x:.3},{y:.3}) circle[radius={:.3}];",
            1.2 * ls,
            10.0 * cm_scale,
        );
    }

    if let Some(ref st) = scene.study {
        for s in &st.singularities {
            emit_singularity(
                &mut body,
                &mut colors,
                s,
                w,
                h,
                total_h,
                cam,
                cm_scale,
                scene,
                ls,
            )?;
        }
    }

    body.push_str("  \\end{scope}\n");

    if options.include_frame {
        let _ = writeln!(
            body,
            "  \\draw[{fg}, opacity=0.22, line width=0.5pt] (0,{bot_y:.3}) rectangle ({max_x:.3},{top_y:.3});"
        );
    }

    if let Some(ref legend) = layout.legend {
        let sep_y = (total_h - h) * cm_scale;
        let _ = writeln!(
            body,
            "  \\draw[{fg}, opacity=0.18, line width=0.5pt] (0,{sep_y:.3}) -- ({max_x:.3},{sep_y:.3});"
        );
        for item in &legend.items {
            let entry = &item.entry;
            let x = item.x * cm_scale;
            let ly = (total_h - h - item.y_offset) * cm_scale;
            let cname = colors.intern(&entry.color)?;
            let r = 4.0 * cm_scale;
            match entry.glyph {
                LegendGlyph::Square => {
                    let _ = writeln!(
                        body,
                        "  \\fill[{cname}] ({:.3},{:.3}) rectangle ({:.3},{:.3});",
                        x,
                        ly - r,
                        x + 2.0 * r,
                        ly + r,
                    );
                }
                LegendGlyph::Diamond => {
                    let _ = writeln!(
                        body,
                        "  \\fill[{cname}] ({:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- cycle;",
                        x + r,
                        ly + r,
                        x + 2.0 * r,
                        ly,
                        x + r,
                        ly - r,
                        x,
                        ly,
                    );
                }
                LegendGlyph::Triangle => {
                    let _ = writeln!(
                        body,
                        "  \\fill[{cname}] ({:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- cycle;",
                        x + r,
                        ly + r,
                        x + 2.0 * r,
                        ly - r,
                        x,
                        ly - r,
                    );
                }
                LegendGlyph::Cross => {
                    let _ = writeln!(
                        body,
                        "  \\draw[{cname}, line width=0.9pt] ({:.3},{:.3}) -- ({:.3},{:.3}) ({:.3},{:.3}) -- ({:.3},{:.3});",
                        x,
                        ly - r,
                        x + 2.0 * r,
                        ly + r,
                        x,
                        ly + r,
                        x + 2.0 * r,
                        ly - r,
                    );
                }
                LegendGlyph::Line => {
                    let _ = writeln!(
                        body,
                        "  \\draw[{cname}, line width=1.1pt] ({:.3},{ly:.3}) -- ({:.3},{ly:.3});",
                        x,
                        x + 12.0 * cm_scale,
                    );
                }
                LegendGlyph::RingDot => {
                    let _ = writeln!(
                        body,
                        "  \\draw[{cname}, line width=0.8pt] ({:.3},{ly:.3}) circle[radius={:.3}];",
                        x + r,
                        r,
                    );
                    let _ = writeln!(
                        body,
                        "  \\fill[{cname}] ({:.3},{ly:.3}) circle[radius={:.3}];",
                        x + r,
                        r * 0.4,
                    );
                }
                LegendGlyph::HollowDiamond => {
                    let _ = writeln!(
                        body,
                        "  \\draw[draw={cname}, fill={bg}, line width=0.8pt] ({:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- ({:.3},{:.3}) -- cycle;",
                        x + r,
                        ly + r,
                        x + 2.0 * r,
                        ly,
                        x + r,
                        ly - r,
                        x,
                        ly,
                    );
                }
            }
            let _ = writeln!(
                body,
                "  \\node[anchor=west, inner sep=0pt, font=\\scriptsize, text={fg}] at ({:.3},{ly:.3}) {{{}}};",
                x + 14.0 * cm_scale,
                tex_escape(entry.label),
            );
        }
    }

    let mut out = String::with_capacity(body.len() + 512);
    out.push_str("% Generated by P4 (requires \\usepackage{tikz,xcolor})\n");
    if let Some(ref title) = options.title {
        let safe_title = title.replace("\r\n", " ").replace(['\r', '\n'], " ");
        let _ = writeln!(out, "% {safe_title}");
    }
    for (name, hex) in &colors.defs {
        let _ = writeln!(out, "\\definecolor{{{name}}}{{HTML}}{{{hex}}}");
    }
    out.push_str("\\begin{tikzpicture}[x=1cm,y=1cm]\n");
    out.push_str(&body);
    out.push_str("\\end{tikzpicture}\n");
    Ok(out)
}
