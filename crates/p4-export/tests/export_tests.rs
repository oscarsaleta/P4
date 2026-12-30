use p4_engine::{builtin_examples, Project, Session, ViewKind, ViewSettings};
use p4_export::{
    render, render_pdf, render_png, render_svg, render_tikz, ExportError, ExportFormat,
    ExportOptions, ExportScene,
};

fn build_scene(example_name: &str, view: Option<ViewSettings>) -> ExportScene {
    let proj = builtin_examples()
        .into_iter()
        .find(|p| p.name == example_name)
        .unwrap_or_else(|| panic!("missing example {example_name}"));
    build_scene_from_project(proj, view)
}

fn build_scene_from_project(proj: Project, view: Option<ViewSettings>) -> ExportScene {
    let v = view.unwrap_or_else(|| proj.view.clone());
    let palette = proj.colors.clone();
    let mut session = Session::new(proj).unwrap();
    session.study(&mut |_, _| {}, &|| false).unwrap();
    let _ = session.plot_all_separatrices(Some(v.clone())).unwrap();
    let dir_field = session
        .compute_direction_field(10, Some(v.clone()))
        .unwrap();
    let snap = session.project_full_scene(&v).unwrap();
    ExportScene::from_snapshot(snap, v, palette, dir_field)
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

#[test]
fn svg_pdf_tikz_png_export_across_views() {
    let views = [
        ("disc", ViewSettings::default()),
        (
            "plane",
            ViewSettings {
                kind: ViewKind::Plane,
                projection: -1.0,
                x_min: -3.0,
                x_max: 3.0,
                y_min: -3.0,
                y_max: 3.0,
            },
        ),
    ];

    for (label, view) in views {
        let scene = build_scene("Linear Saddle", Some(view));
        let opts = ExportOptions {
            width: 480,
            height: 360,
            include_legend: true,
            include_axes: true,
            include_frame: true,
            show_flow_arrows: true,
            line_scale: 1.25,
            png_scale: 2,
            camera: None,
            title: Some(format!("Saddle ({label})")),
        };

        // SVG
        let svg = render_svg(&scene, &opts).unwrap();
        let expected_h = 360
            + p4_export::geometry::layout_legend(&scene.palette, false, 480.0)
                .height
                .round() as u32;
        assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(svg.contains("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.contains(&format!("width=\"480\" height=\"{expected_h}\"")));
        assert!(svg.contains("<title>Saddle ("));
        assert!(svg.contains("Saddle</text>"));
        assert!(svg.ends_with("</svg>\n"));
        if label == "disc" {
            assert!(svg.contains("<circle "));
        } else {
            assert!(svg.contains("font-family=\"ui-monospace"));
        }

        // PDF 1.4
        let pdf = render_pdf(&scene, &opts).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        let pdf_str = String::from_utf8_lossy(&pdf);
        assert!(pdf_str.contains("xref\n"));
        assert!(pdf_str.contains("%%EOF\n"));
        assert!(pdf_str.contains("/Type /Page"));
        assert!(pdf_str.contains("Saddle"));

        // Verify exact xref byte offsets point to "N 0 obj"
        let xref_pos = pdf.windows(5).position(|w| w == b"xref\n").unwrap();
        let after_xref = std::str::from_utf8(&pdf[xref_pos..]).unwrap();
        let lines: Vec<&str> = after_xref.lines().collect();
        for obj_idx in 1..=6 {
            let entry = lines[2 + obj_idx];
            let off: usize = entry[..10].parse().unwrap();
            let prefix = format!("{obj_idx} 0 obj");
            assert_eq!(
                &pdf[off..off + prefix.len()],
                prefix.as_bytes(),
                "xref offset mismatch for object {obj_idx}"
            );
        }

        // TikZ
        let tikz = render_tikz(&scene, &opts).unwrap();
        assert!(tikz.contains("\\definecolor{"));
        assert!(tikz.contains("\\begin{tikzpicture}[x=1cm,y=1cm]"));
        assert!(tikz.contains("\\draw["));
        assert!(tikz.contains("\\end{tikzpicture}"));

        // PNG
        let png = render_png(&scene, &opts).unwrap();
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        let mut pos = 8usize;
        let mut saw_ihdr = false;
        let mut saw_idat = false;
        let mut saw_iend = false;
        while pos < png.len() {
            let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
            let ctype = &png[pos + 4..pos + 8];
            let data = &png[pos + 8..pos + 8 + len];
            let expected_crc =
                u32::from_be_bytes(png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            let mut crc_buf = Vec::with_capacity(4 + len);
            crc_buf.extend_from_slice(ctype);
            crc_buf.extend_from_slice(data);
            assert_eq!(crc32(&crc_buf), expected_crc, "bad CRC in chunk {ctype:?}");
            match ctype {
                b"IHDR" => {
                    saw_ihdr = true;
                    let w = u32::from_be_bytes(data[0..4].try_into().unwrap());
                    let h = u32::from_be_bytes(data[4..8].try_into().unwrap());
                    assert_eq!(w, 960);
                    assert_eq!(h, expected_h * 2);
                }
                b"IDAT" => saw_idat = true,
                b"IEND" => saw_iend = true,
                _ => {}
            }
            pos += 12 + len;
        }
        assert!(saw_ihdr && saw_idat && saw_iend);
    }
}

#[test]
fn pl_annulus_and_filippov_export_render_special_styles() {
    let pl_scene = build_scene("Liénard System — PL (1, 2)", None);
    let opts = ExportOptions {
        width: 320,
        height: 240,
        include_legend: true,
        png_scale: 1,
        ..ExportOptions::default()
    };
    let pl_svg = render_svg(&pl_scene, &opts).unwrap();
    assert!(pl_svg.contains("stroke-dasharray=\"4 4\""));

    let pw_scene = build_scene("Piecewise Filippov Sliding-Mode", None);
    let pw_svg = render_svg(&pw_scene, &opts).unwrap();
    assert!(pw_svg.contains("Pseudo-eq."));
    assert!(pw_svg.contains("Sliding"));
    let pw_tikz = render_tikz(&pw_scene, &opts).unwrap();
    assert!(pw_tikz.contains("Pseudo-eq."));
    let pw_pdf = render_pdf(&pw_scene, &opts).unwrap();
    assert!(pw_pdf.starts_with(b"%PDF-1.4\n"));
    let pw_png = render(&pw_scene, &opts, ExportFormat::Png).unwrap();
    assert_eq!(&pw_png[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn invalid_options_and_colors_return_typed_errors() {
    let mut scene = build_scene("Linear Saddle", None);
    assert!(matches!(
        render_svg(
            &scene,
            &ExportOptions {
                width: 10,
                ..ExportOptions::default()
            }
        ),
        Err(ExportError::InvalidDimensions { .. })
    ));
    assert!(matches!(
        render_svg(
            &scene,
            &ExportOptions {
                line_scale: f64::NAN,
                ..ExportOptions::default()
            }
        ),
        Err(ExportError::InvalidLineScale(_))
    ));
    scene.palette.background = "not-a-color".to_owned();
    assert!(matches!(
        render_pdf(&scene, &ExportOptions::default()),
        Err(ExportError::InvalidColor(_))
    ));
}

#[test]
fn png_handles_extreme_offscreen_coords_without_overflow_panic() {
    let mut scene = build_scene("Linear Saddle", None);
    if let Some(study) = scene.study.as_mut() {
        if let Some(s) = study.singularities.first_mut() {
            s.view_pos = Some([1e12, -1e12]);
        }
    }
    scene.orbits.push(p4_engine::OrbitDto {
        segments: vec![p4_engine::PolylineDto {
            points: vec![[-1e12, 1e12], [0.0, 0.0], [1e12, -1e12]],
            stable: None,
            label: None,
            filippov_mode: None,
            sep_kind: None,
            flow_dir: 1,
        }],
        crossings: Vec::new(),
        stop_reason: "max_points".into(),
        sing_index: None,
        branch_index: None,
    });
    let opts = ExportOptions {
        width: 400,
        height: 300,
        include_legend: true,
        camera: Some(p4_export::ExportCamera {
            cx: 0.0,
            cy: 0.0,
            scale: 1e6,
        }),
        ..ExportOptions::default()
    };
    let png = render(&scene, &opts, ExportFormat::Png).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn default_camera_rejects_nan_overflowing_and_inverted_view_bounds() {
    let base = build_scene("Linear Saddle", None);
    let bad_views = [
        p4_engine::ViewSettings {
            kind: p4_engine::ViewKind::Plane,
            x_min: f64::NAN,
            x_max: 1.0,
            y_min: -1.0,
            y_max: 1.0,
            ..p4_engine::ViewSettings::default()
        },
        p4_engine::ViewSettings {
            kind: p4_engine::ViewKind::Plane,
            x_min: -1e308,
            x_max: 1e308,
            y_min: -1.0,
            y_max: 1.0,
            ..p4_engine::ViewSettings::default()
        },
        p4_engine::ViewSettings {
            kind: p4_engine::ViewKind::Plane,
            x_min: 5.0,
            x_max: -5.0,
            y_min: -1.0,
            y_max: 1.0,
            ..p4_engine::ViewSettings::default()
        },
    ];
    let opts = ExportOptions {
        camera: None,
        ..ExportOptions::default()
    };
    for view in bad_views {
        let mut scene = base.clone();
        scene.view = view;
        assert!(matches!(
            render_svg(&scene, &opts),
            Err(ExportError::InvalidCamera { .. })
        ));
        assert!(matches!(
            render_pdf(&scene, &opts),
            Err(ExportError::InvalidCamera { .. })
        ));
        assert!(matches!(
            render_tikz(&scene, &opts),
            Err(ExportError::InvalidCamera { .. })
        ));
        assert!(matches!(
            render(&scene, &opts, ExportFormat::Png),
            Err(ExportError::InvalidCamera { .. })
        ));
    }
}

#[test]
fn flow_arrows_split_across_nan_gaps_without_bridging() {
    let cam = p4_export::ExportCamera {
        cx: 0.0,
        cy: 0.0,
        scale: 100.0,
    };
    let line = p4_engine::PolylineDto {
        // Two short horizontal runs near x = -3 and x = +3 separated by NaN.
        points: vec![
            [-3.5, 0.0],
            [-2.5, 0.0],
            [f64::NAN, f64::NAN],
            [2.5, 0.0],
            [3.5, 0.0],
        ],
        stable: None,
        label: None,
        filippov_mode: None,
        sep_kind: None,
        flow_dir: 1,
    };
    let tris = p4_export::geometry::flow_arrow_triangles(&line, 800.0, 600.0, cam, 5.0);
    assert_eq!(tris.len(), 2, "expected one arrow per finite run");
    for tri in tris {
        let tip_x = tri[0][0];
        assert!(
            tip_x < 200.0 || tip_x > 600.0,
            "arrow bridged into NaN gap at x={tip_x}"
        );
    }
}

#[test]
fn svg_validates_hex_palette_colors() {
    let base = build_scene("Linear Saddle", None);
    let opts = ExportOptions {
        include_legend: true,
        ..ExportOptions::default()
    };
    for field in ["background", "foreground", "orbit", "saddle"] {
        let mut scene = base.clone();
        match field {
            "background" => scene.palette.background = "not-a-color".to_owned(),
            "foreground" => scene.palette.foreground = "#12345".to_owned(),
            "orbit" => scene.palette.orbit = "rgb(1,2,3)".to_owned(),
            "saddle" => scene.palette.saddle = "#zzz".to_owned(),
            _ => unreachable!(),
        }
        assert!(
            matches!(render_svg(&scene, &opts), Err(ExportError::InvalidColor(_))),
            "expected InvalidColor for {field}"
        );
    }
}

#[test]
fn tikz_strips_carriage_returns_from_title_comment() {
    let scene = build_scene("Linear Saddle", None);
    let opts = ExportOptions {
        title: Some("Title\r\\write18{bad}\nLine2\r\nLine3".to_owned()),
        ..ExportOptions::default()
    };
    let tex = render_tikz(&scene, &opts).unwrap();
    assert!(!tex.contains('\r'), "TikZ output must not contain bare CR");
    let comment = tex
        .lines()
        .nth(1)
        .expect("expected title comment on line 2");
    assert!(
        comment.starts_with("% ") && comment.contains("\\write18{bad}"),
        "injected command escaped title comment: {comment}"
    );
}

#[test]
fn legend_wraps_across_multiple_rows_for_piecewise_and_narrow_exports() {
    let pal = p4_engine::ColorPalette::default();
    let single = p4_export::geometry::layout_legend(&pal, false, 800.0);
    assert_eq!(single.height, 38.0);
    assert!(single
        .items
        .iter()
        .all(|it| (it.y_offset - 19.0).abs() < 1e-9));

    let pw = p4_export::geometry::layout_legend(&pal, true, 800.0);
    assert_eq!(pw.height, 60.0);
    for it in &pw.items {
        let right = it.x + 18.0 + (it.entry.label.len() as f64) * 6.5;
        assert!(
            right <= 800.0 - 14.0 + 1e-9,
            "legend item '{}' overflowed width 800: right={right}",
            it.entry.label
        );
    }

    let narrow = p4_export::geometry::layout_legend(&pal, false, 300.0);
    assert!(narrow.height > 60.0);

    // Ensure all four renderers succeed with wrapped piecewise & narrow legends
    let mut scene = build_scene("Linear Saddle", None);
    if let Some(st) = scene.study.as_mut() {
        st.singularities.push(p4_engine::SingularityDto {
            kind: "fold_point".to_owned(),
            ..st.singularities[0].clone()
        });
    }
    let opts = ExportOptions {
        width: 300,
        height: 240,
        include_legend: true,
        png_scale: 1,
        ..ExportOptions::default()
    };
    let svg = render_svg(&scene, &opts).unwrap();
    let expected_h = 240 + narrow_piecewise_height(&scene.palette);
    assert!(svg.contains(&format!("height=\"{expected_h}\"")));
    assert!(!render_pdf(&scene, &opts).unwrap().is_empty());
    assert!(!render_tikz(&scene, &opts).unwrap().is_empty());
    assert_eq!(
        &render(&scene, &opts, ExportFormat::Png).unwrap()[0..8],
        b"\x89PNG\r\n\x1a\n"
    );
}

fn narrow_piecewise_height(pal: &p4_engine::ColorPalette) -> u32 {
    p4_export::geometry::layout_legend(pal, true, 300.0)
        .height
        .round() as u32
}

#[test]
fn png_enforces_pixel_budget_without_allocating() {
    let scene = build_scene("Linear Saddle", None);
    let huge = ExportOptions {
        width: 8192,
        height: 8192,
        png_scale: 4,
        ..ExportOptions::default()
    };
    assert!(matches!(
        render(&scene, &huge, ExportFormat::Png),
        Err(ExportError::InvalidDimensions { .. })
    ));
    let huge_1x = ExportOptions {
        png_scale: 1,
        ..huge
    };
    assert!(matches!(
        render(&scene, &huge_1x, ExportFormat::Png),
        Err(ExportError::InvalidDimensions { .. })
    ));

    let ok_4x = ExportOptions {
        width: 800,
        height: 600,
        png_scale: 4,
        ..ExportOptions::default()
    };
    let png = render(&scene, &ok_4x, ExportFormat::Png).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn singularity_and_separatrix_colors_cover_subtypes_and_center_branches() {
    let pal = p4_engine::ColorPalette::default();
    let base = p4_engine::SingularityDto {
        index: 0,
        kind: "semi_elementary".to_owned(),
        label: String::new(),
        chart: "R2".to_owned(),
        x0: 0.0,
        y0: 0.0,
        view_pos: Some([0.0, 0.0]),
        stability: None,
        weakness_order: None,
        center_reason: None,
        pb_index: None,
        stype1: Some(1),
        is_infinite: false,
        is_virtual: false,
        poincare_index: 0,
        sectors: None,
        extended_details: None,
    };
    for st in [Some(1), Some(2), Some(3), Some(4), None] {
        let s = p4_engine::SingularityDto {
            stype1: st,
            ..base.clone()
        };
        assert_eq!(
            p4_export::geometry::singularity_color(&s, &pal),
            pal.semi_elementary.as_str()
        );
    }
    assert_eq!(
        p4_export::geometry::singularity_color(
            &p4_engine::SingularityDto {
                stype1: Some(5),
                ..base.clone()
            },
            &pal
        ),
        pal.node_unstable.as_str()
    );
    for st in [Some(6), Some(7)] {
        assert_eq!(
            p4_export::geometry::singularity_color(
                &p4_engine::SingularityDto {
                    stype1: st,
                    ..base.clone()
                },
                &pal
            ),
            pal.saddle.as_str()
        );
    }
    assert_eq!(
        p4_export::geometry::singularity_color(
            &p4_engine::SingularityDto {
                stype1: Some(8),
                ..base.clone()
            },
            &pal
        ),
        pal.node_stable.as_str()
    );

    let wf_unknown = p4_engine::SingularityDto {
        kind: "weak_focus".to_owned(),
        stability: None,
        stype1: None,
        ..base
    };
    assert_eq!(
        p4_export::geometry::singularity_color(&wf_unknown, &pal),
        pal.weak_focus_unknown.as_str()
    );
    assert_eq!(
        p4_export::geometry::singularity_color(
            &p4_engine::SingularityDto {
                stability: Some("stable".to_owned()),
                ..wf_unknown.clone()
            },
            &pal
        ),
        pal.focus_stable.as_str()
    );
    assert_eq!(
        p4_export::geometry::singularity_color(
            &p4_engine::SingularityDto {
                stability: Some("unstable".to_owned()),
                ..wf_unknown
            },
            &pal
        ),
        pal.focus_unstable.as_str()
    );

    let seg = p4_engine::PolylineDto {
        points: vec![[0.0, 0.0], [0.5, 0.0]],
        stable: Some(true),
        label: None,
        filippov_mode: None,
        sep_kind: Some("center_stable".to_owned()),
        flow_dir: 1,
    };
    assert_eq!(
        p4_export::geometry::separatrix_color(&seg, &pal),
        pal.sep_center_stable.as_str()
    );
    assert_eq!(
        p4_export::geometry::separatrix_color(
            &p4_engine::PolylineDto {
                stable: Some(false),
                sep_kind: Some("center_unstable".to_owned()),
                ..seg.clone()
            },
            &pal
        ),
        pal.sep_center_unstable.as_str()
    );
    assert_eq!(
        p4_export::geometry::separatrix_color(
            &p4_engine::PolylineDto {
                sep_kind: Some("stable".to_owned()),
                ..seg.clone()
            },
            &pal
        ),
        pal.sep_stable.as_str()
    );
    assert_eq!(
        p4_export::geometry::separatrix_color(
            &p4_engine::PolylineDto {
                stable: Some(false),
                sep_kind: Some("unstable".to_owned()),
                ..seg.clone()
            },
            &pal
        ),
        pal.sep_unstable.as_str()
    );
    assert_eq!(
        p4_export::geometry::separatrix_color(
            &p4_engine::PolylineDto {
                stable: Some(false),
                sep_kind: None,
                ..seg
            },
            &pal
        ),
        pal.sep_unstable.as_str()
    );
}

#[test]
fn degenerate_inf_and_center_separatrix_export_across_all_formats() {
    let mut proj = Project::default();
    proj.vector_fields[0].xdot = "-y - x + x^2".to_owned();
    proj.vector_fields[0].ydot = "x - y + x*y".to_owned();
    let mut scene = build_scene_from_project(proj, None);
    assert!(
        scene.study.as_ref().is_some_and(|st| st.sing_inf),
        "expected freddy01 system to have sing_inf = true"
    );
    // Use distinctive custom colors to verify all 4 exporters wire them directly.
    scene.palette.degenerate_inf = "#11aa44".to_owned();
    scene.palette.sep_center_stable = "#22bbcc".to_owned();
    scene.palette.sep_center_unstable = "#ee7711".to_owned();
    scene.separatrices.push(p4_engine::OrbitDto {
        segments: vec![
            p4_engine::PolylineDto {
                points: vec![[-0.4, 0.1], [0.0, 0.1]],
                stable: Some(true),
                label: None,
                filippov_mode: None,
                sep_kind: Some("center_stable".to_owned()),
                flow_dir: -1,
            },
            p4_engine::PolylineDto {
                points: vec![[0.0, -0.1], [0.4, -0.1]],
                stable: Some(false),
                label: None,
                filippov_mode: None,
                sep_kind: Some("center_unstable".to_owned()),
                flow_dir: 1,
            },
        ],
        crossings: Vec::new(),
        stop_reason: "max_points".to_owned(),
        sing_index: None,
        branch_index: None,
    });

    let opts = ExportOptions {
        width: 400,
        height: 300,
        include_legend: true,
        png_scale: 1,
        ..ExportOptions::default()
    };

    let svg = render_svg(&scene, &opts).unwrap();
    assert!(svg.contains("stroke=\"#11aa44\" stroke-opacity=\"1\""));
    assert!(svg.contains("Sing. at inf."));
    assert!(svg.contains("#22bbcc"));
    assert!(svg.contains("#ee7711"));

    let tikz = render_tikz(&scene, &opts).unwrap();
    assert!(tikz.contains("{11AA44}"));
    assert!(tikz.contains("Sing. at inf."));
    assert!(tikz.contains("{22BBCC}"));
    assert!(tikz.contains("{EE7711}"));

    let pdf = render_pdf(&scene, &opts).unwrap();
    let pdf_str = String::from_utf8_lossy(&pdf);
    assert!(pdf_str.contains("Sing. at inf."));
    // #11aa44 -> 0.0667 0.6667 0.2667 RG
    assert!(pdf_str.contains("0.0667 0.6667 0.2667 RG"));
    // #22bbcc -> 0.1333 0.7333 0.8000 RG
    assert!(pdf_str.contains("0.1333 0.7333 0.8000 RG"));
    // #ee7711 -> 0.9333 0.4667 0.0667 RG
    assert!(pdf_str.contains("0.9333 0.4667 0.0667 RG"));

    let png = render_png(&scene, &opts).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}
