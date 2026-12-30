use p4_engine::{
    builtin_examples, import_inp, IntegrationSettings, Project, Session, StudyMode, ViewKind,
    ViewSettings,
};

#[test]
fn imports_legacy_p4_and_spaceless_p5_inp_fixtures() {
    let p4_text = include_str!("fixtures/legacy_p4.inp");
    let p4 = import_inp(p4_text).unwrap();
    assert_eq!(p4.study.mode, StudyMode::All);
    assert_eq!(p4.vector_fields.len(), 1);
    assert_eq!(p4.vector_fields[0].params.len(), 1);
    assert_eq!(p4.vector_fields[0].params[0].label, "mu");
    assert_eq!(p4.vector_fields[0].params[0].value, "0.2");

    // Test CRLF normalization on legacy P5 fixture with missing spaces (P4InputVF.cpp:740-753 bug)
    let p5_text = include_str!("fixtures/legacy_p5_nospace.inp").replace('\n', "\r\n");
    let p5 = import_inp(&p5_text).unwrap();
    assert_eq!(p5.vector_fields.len(), 2);
    assert_eq!(p5.separating_curves.len(), 1);
    assert_eq!(p5.vf_regions.len(), 2);
    assert_eq!(p5.vf_regions[0].index, 0);
    assert_eq!(p5.vf_regions[0].signs, vec![-1]);
    assert_eq!(p5.vf_regions[1].index, 1);
    assert_eq!(p5.vf_regions[1].signs, vec![1]);

    // JSON round-trip
    let json = serde_json::to_string(&p5).unwrap();
    let roundtrip: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip, p5);
}

#[test]
fn builtin_examples_all_study_and_interactive_ops() {
    for ex in builtin_examples() {
        let mut session = Session::new(ex.clone()).unwrap();
        let mut last_pct = 0.0_f64;
        let res = session
            .study(&mut |p, _| last_pct = p, &|| false)
            .unwrap_or_else(|e| panic!("example '{}' failed study: {e}", ex.name));
        assert_eq!(last_pct, 1.0);
        assert!(!res.fin_log.is_empty() || !res.inf_log.is_empty());

        // Interactive orbit
        let orb = session.integrate_orbit(0.5, 0.2, 1, None).unwrap();
        assert!(!orb.segments.is_empty());

        // Arbitrary curve & isoclines
        let arb = session
            .compute_arbitrary_curve("x^2 + y^2 - 1", [-2.0, 2.0, -2.0, 2.0], None)
            .unwrap();
        assert!(!arb.is_empty());
        let iso = session
            .compute_isoclines(0, Some(0.0), [-2.0, 2.0, -2.0, 2.0], None)
            .unwrap();
        assert!(!iso.is_empty());
    }

    // Cancellation flag stops study immediately
    let mut s = Session::new(Project::default()).unwrap();
    assert!(s.study(&mut |_, _| {}, &|| true).is_err());

    // Limit cycle check on Van der Pol example
    let vdp = builtin_examples()
        .into_iter()
        .find(|p| p.name.contains("Van der Pol"))
        .unwrap();
    let mut s_vdp = Session::new(vdp).unwrap();
    s_vdp.study(&mut |_, _| {}, &|| false).unwrap();
    let cycles = s_vdp
        .find_limit_cycles([1.0, 0.0], [3.2, 0.0], 24, None)
        .unwrap();
    assert!(!cycles.is_empty());
    assert_eq!(cycles[0].stability, "stable");
}

#[test]
fn project_full_scene_reprojects_orbits_curves_and_z_pole() {
    let lv = builtin_examples()
        .into_iter()
        .find(|p| p.name.contains("Lotka"))
        .unwrap();
    let mut session = Session::new(lv).unwrap();
    session.study(&mut |_, _| {}, &|| false).unwrap();
    let orb_disc = session.integrate_orbit(2.0, 1.0, 1, None).unwrap();
    let disc_seed = orb_disc.segments[0].points[0];
    // On Poincaré disc (projection = -1), (2, 1) maps inside unit circle (r < 1)
    assert!(disc_seed[0].hypot(disc_seed[1]) < 1.0);

    let plane_view = ViewSettings {
        kind: ViewKind::Plane,
        projection: -1.0,
        x_min: -5.0,
        x_max: 5.0,
        y_min: -5.0,
        y_max: 5.0,
    };
    let snap = session.project_full_scene(&plane_view).unwrap();
    let plane_seed = snap.orbits[0].segments[0].points[0];
    assert!(
        (plane_seed[0] - 2.0).abs() < 1e-6 && (plane_seed[1] - 1.0).abs() < 1e-6,
        "orbit must re-project to Cartesian (2, 1) in Plane view, got {plane_seed:?}"
    );

    // Changing projection z-pole from -1 to 0 (orthographic) must move the disc seed
    let ortho_view = ViewSettings {
        kind: ViewKind::Disc,
        projection: 0.0,
        ..plane_view
    };
    let snap_ortho = session.project_full_scene(&ortho_view).unwrap();
    let ortho_seed = snap_ortho.orbits[0].segments[0].points[0];
    assert!(
        (ortho_seed[0] - disc_seed[0]).abs() > 0.05,
        "z-pole change from -1 to 0 must update projected coordinates"
    );

    // Piecewise Filippov Circle: separating curve re-projects to radius 1.0 in Plane view and virtual focus is tagged
    let pw = builtin_examples()
        .into_iter()
        .find(|p| p.name.contains("Piecewise"))
        .unwrap();
    let mut spw = Session::new(pw).unwrap();
    spw.study(&mut |_, _| {}, &|| false).unwrap();
    let pw_plane = spw.project_full_scene(&plane_view).unwrap();
    assert!(
        pw_plane.study.singularities.iter().any(|s| s.is_virtual),
        "expected virtual singularity tag in piecewise circle study"
    );
    let max_sep_r = pw_plane
        .study
        .separating_curves
        .iter()
        .flat_map(|c| c.points.iter())
        .map(|p| p[0].hypot(p[1]))
        .fold(0.0_f64, f64::max);
    assert!(
        (max_sep_r - 1.0).abs() < 0.05,
        "separating circle must re-project to radius ~1.0 in Plane view, got {max_sep_r}"
    );

    // NaN / invalid projection guards
    assert!(spw.integrate_orbit(f64::NAN, 0.0, 1, None).is_err());
    assert!(spw.find_nearest_singularity(f64::NAN, 0.0, None).is_none());
    let bad_view = ViewSettings {
        projection: 0.5,
        ..plane_view
    };
    assert!(spw.project_full_scene(&bad_view).is_err());
}

#[test]
fn imports_multiline_legacy_p4_and_p5_with_spaced_expressions_and_null() {
    let p4_ml = "\
0
1
8
(null)
0
10
10
10
5
1
1
y
mu*(1 - x^2)*y - x
0
1
mu 1 / 2
0
";
    let p4 = import_inp(p4_ml).unwrap();
    assert_eq!(p4.study.epsilon, 0.01);
    assert_eq!(p4.vector_fields[0].params[0].label, "mu");
    assert_eq!(p4.vector_fields[0].params[0].value, "1 / 2");

    let p5_ml = "\
P5
0
1
1
2
1
x^2 + y^2 - 1
400
0
2
0 -1
1 1
0
1
8
0.01
0
10
10
10
5
x - y
x + y
0
1
8
0.01
0
10
10
10
5
-x - y
x - y
0
";
    let p5 = import_inp(p5_ml).unwrap();
    assert_eq!(p5.separating_curves.len(), 1);
    assert_eq!(p5.separating_curves[0].expr, "x^2 + y^2 - 1");
    assert_eq!(p5.separating_curves[0].num_points, 400);
    assert_eq!(p5.vector_fields.len(), 2);
}

#[test]
fn imports_more_than_four_params_and_infinite_only_mode() {
    let p4_six_params = "\
0
1
8
0.01
0
10
10
10
5
1
1
x - p5
y - p6
0
6
p1 1
p2 2
p3 3
p4 4
p5 5
p6 -6
0
";
    let proj = import_inp(p4_six_params).unwrap();
    assert_eq!(proj.vector_fields[0].params.len(), 6);
    assert_eq!(proj.vector_fields[0].params[4].label, "p5");
    assert_eq!(proj.vector_fields[0].params[4].value, "5");
    assert_eq!(proj.vector_fields[0].params[5].label, "p6");
    assert_eq!(proj.vector_fields[0].params[5].value, "-6");

    let mut session = Session::new(proj).unwrap();
    let res = session.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(
        res.singularities
            .iter()
            .any(|s| !s.is_infinite && (s.x0 - 5.0).abs() < 1e-6 && (s.y0 + 6.0).abs() < 1e-6),
        "expected finite singularity at (5, -6), got {:?}",
        res.singularities
            .iter()
            .map(|s| (s.is_infinite, s.x0, s.y0))
            .collect::<Vec<_>>()
    );

    let p4_inf_only = "\
2
1
8
0.01
0
10
10
10
5
1
1
x
-y
0
0
0
";
    let inf_proj = import_inp(p4_inf_only).unwrap();
    assert_eq!(inf_proj.study.mode, StudyMode::InfiniteOnly);
    let mut inf_session = Session::new(inf_proj).unwrap();
    let inf_res = inf_session.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(!inf_res.singularities.is_empty());
    assert!(inf_res.singularities.iter().all(|s| s.is_infinite));
}

#[test]
fn undo_curves_isoclines_continue_orbit_and_validate_integration() {
    let mut proj = Project {
        vector_fields: vec![p4_engine::VectorFieldSpec {
            xdot: "-y".into(),
            ydot: "x".into(),
            gcf: "0".into(),
            params: vec![],
        }],
        ..Project::default()
    };
    proj.integration.max_points = 50;
    let mut session = Session::new(proj).unwrap();
    session.study(&mut |_, _| {}, &|| false).unwrap();

    let plane_view = ViewSettings {
        kind: ViewKind::Plane,
        projection: -1.0,
        x_min: -4.0,
        x_max: 4.0,
        y_min: -4.0,
        y_max: 4.0,
    };

    // continue_last_orbit fails when there is no orbit yet
    assert!(session
        .continue_last_orbit(None, Some(plane_view.clone()))
        .is_err());

    // Integrate harmonic oscillator with small max_points, then continue
    let orb1 = session
        .integrate_orbit(1.0, 0.0, 1, Some(plane_view.clone()))
        .unwrap();
    let len1: usize = orb1.segments.iter().map(|s| s.points.len()).sum();
    let orb2 = session
        .continue_last_orbit(None, Some(plane_view.clone()))
        .unwrap();
    let len2: usize = orb2.segments.iter().map(|s| s.points.len()).sum();
    assert!(
        len2 > len1,
        "expected continued orbit to grow ({len1} -> {len2})"
    );
    let snap_orb = session.project_full_scene(&plane_view).unwrap();
    let snap_len: usize = snap_orb.orbits[0]
        .segments
        .iter()
        .map(|s| s.points.len())
        .sum();
    assert_eq!(snap_len, len2);

    // Undo arbitrary curves one by one
    session
        .compute_arbitrary_curve(
            "x^2 + y^2 - 1",
            [-3.0, 3.0, -3.0, 3.0],
            Some(plane_view.clone()),
        )
        .unwrap();
    let count_after_1 = session
        .project_full_scene(&plane_view)
        .unwrap()
        .arbitrary_curves
        .len();
    assert!(count_after_1 > 0);
    session
        .compute_arbitrary_curve(
            "x^2 + y^2 - 4",
            [-3.0, 3.0, -3.0, 3.0],
            Some(plane_view.clone()),
        )
        .unwrap();
    let count_after_2 = session
        .project_full_scene(&plane_view)
        .unwrap()
        .arbitrary_curves
        .len();
    assert!(count_after_2 > count_after_1);
    session.undo_arbitrary_curve();
    assert_eq!(
        session
            .project_full_scene(&plane_view)
            .unwrap()
            .arbitrary_curves
            .len(),
        count_after_1
    );
    session.undo_arbitrary_curve();
    assert!(session
        .project_full_scene(&plane_view)
        .unwrap()
        .arbitrary_curves
        .is_empty());

    // Undo isoclines one by one
    session
        .compute_isoclines(
            0,
            Some(0.0),
            [-3.0, 3.0, -3.0, 3.0],
            Some(plane_view.clone()),
        )
        .unwrap();
    let iso_after_1 = session
        .project_full_scene(&plane_view)
        .unwrap()
        .isoclines
        .len();
    assert!(iso_after_1 > 0);
    session
        .compute_isoclines(0, None, [-3.0, 3.0, -3.0, 3.0], Some(plane_view.clone()))
        .unwrap();
    let iso_after_2 = session
        .project_full_scene(&plane_view)
        .unwrap()
        .isoclines
        .len();
    assert!(iso_after_2 > iso_after_1);
    session.undo_isocline();
    assert_eq!(
        session
            .project_full_scene(&plane_view)
            .unwrap()
            .isoclines
            .len(),
        iso_after_1
    );
    session.undo_isocline();
    assert!(session
        .project_full_scene(&plane_view)
        .unwrap()
        .isoclines
        .is_empty());

    // Integration validation rejects h_min > h_max and non-positive values
    let base = IntegrationSettings::default();
    assert!(session
        .set_integration(IntegrationSettings {
            h_min: 0.5,
            h_max: 0.1,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            h_min: 0.0,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            h_max: -1.0,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            step_size: 0.0,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            tolerance: 0.0,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            branch_h_min: -1e-4,
            ..base.clone()
        })
        .is_err());
    assert!(session
        .set_integration(IntegrationSettings {
            max_points: 0,
            ..base.clone()
        })
        .is_err());
    assert!(session.set_integration(base).is_ok());
}

#[test]
fn poincare_hopf_dto_populated_for_smooth_and_na_for_piecewise() {
    let examples = builtin_examples();
    let saddle = examples
        .iter()
        .find(|p| p.name == "Linear Saddle")
        .unwrap()
        .clone();
    let mut s = Session::new(saddle).unwrap();
    let res = s.study(&mut |_, _| {}, &|| false).unwrap();
    let ph = res.poincare_hopf.expect("poincare_hopf DTO expected");
    assert!(ph.applicable);
    assert!(ph.valid);
    assert_eq!(ph.sphere_sum, 2);
    assert_eq!(res.singularities[0].poincare_index, -1);

    let pw = examples
        .iter()
        .find(|p| p.name == "Piecewise Filippov Circle")
        .unwrap()
        .clone();
    let mut s_pw = Session::new(pw).unwrap();
    let res_pw = s_pw.study(&mut |_, _| {}, &|| false).unwrap();
    let ph_pw = res_pw.poincare_hopf.expect("poincare_hopf DTO expected");
    assert!(!ph_pw.applicable);
    assert!(ph_pw.note.contains("piecewise"));
}

#[test]
fn filippov_visualization_detects_sliding_pseudo_eq_and_folds() {
    use p4_engine::{RegionAssignment, SeparatingCurveSpec, VectorFieldSpec};

    // 1. Built-in Piecewise Filippov Circle: separating curve should have classified segments
    let examples = builtin_examples();
    let circle = examples
        .iter()
        .find(|p| p.name == "Piecewise Filippov Circle")
        .unwrap()
        .clone();
    let mut sc = Session::new(circle).unwrap();
    let rc = sc.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(!rc.separating_curves.is_empty());
    assert!(
        rc.separating_curves
            .iter()
            .any(|seg| seg.filippov_mode.is_some()),
        "expected Filippov mode tags on separating curve"
    );

    // 2. Sliding pseudo-equilibrium at (0, 0): h = y, f+ = (1 - x, -1), f- = (-1 - x, 1)
    let sliding_proj = Project {
        vector_fields: vec![
            VectorFieldSpec {
                xdot: "1 - x".into(),
                ydot: "-1".into(),
                gcf: "0".into(),
                params: vec![],
            },
            VectorFieldSpec {
                xdot: "-1 - x".into(),
                ydot: "1".into(),
                gcf: "0".into(),
                params: vec![],
            },
        ],
        separating_curves: vec![SeparatingCurveSpec {
            expr: "y".into(),
            num_points: 200,
        }],
        vf_regions: vec![
            RegionAssignment {
                index: 0,
                signs: vec![1],
            },
            RegionAssignment {
                index: 1,
                signs: vec![-1],
            },
        ],
        ..Project::default()
    };
    let mut ss = Session::new(sliding_proj).unwrap();
    let rs = ss.study(&mut |_, _| {}, &|| false).unwrap();
    let pe = rs
        .singularities
        .iter()
        .find(|s| s.kind == "pseudo_equilibrium")
        .expect("expected pseudo_equilibrium at origin");
    assert!(pe.x0.abs() < 1e-6 && pe.y0.abs() < 1e-6);
    assert_eq!(pe.stability.as_deref(), Some("stable"));
    assert!(
        rs.separating_curves
            .iter()
            .any(|c| c.filippov_mode.as_deref() == Some("sliding")),
        "expected sliding segment on y = 0"
    );

    // 3. Visible fold at (0, 0): h = y, f+ = (1, x), f- = (1, -1)
    let fold_proj = Project {
        vector_fields: vec![
            VectorFieldSpec {
                xdot: "1".into(),
                ydot: "x".into(),
                gcf: "0".into(),
                params: vec![],
            },
            VectorFieldSpec {
                xdot: "1".into(),
                ydot: "-1".into(),
                gcf: "0".into(),
                params: vec![],
            },
        ],
        separating_curves: vec![SeparatingCurveSpec {
            expr: "y".into(),
            num_points: 200,
        }],
        vf_regions: vec![
            RegionAssignment {
                index: 0,
                signs: vec![1],
            },
            RegionAssignment {
                index: 1,
                signs: vec![-1],
            },
        ],
        ..Project::default()
    };
    let mut sf = Session::new(fold_proj).unwrap();
    let rf = sf.study(&mut |_, _| {}, &|| false).unwrap();
    let fold = rf
        .singularities
        .iter()
        .find(|s| s.kind == "fold_point")
        .expect("expected fold_point at origin");
    assert!(fold.x0.abs() < 1e-6 && fold.y0.abs() < 1e-6);
    assert!(rf
        .separating_curves
        .iter()
        .any(|c| c.filippov_mode.as_deref() == Some("crossing")));
    assert!(rf
        .separating_curves
        .iter()
        .any(|c| c.filippov_mode.as_deref() == Some("escaping")));
}

#[test]
fn direction_field_and_orbit_flow_dir() {
    let examples = builtin_examples();
    let lv = examples
        .iter()
        .find(|p| p.name == "Lotka–Volterra")
        .unwrap()
        .clone();
    let mut s = Session::new(lv).unwrap();
    s.study(&mut |_, _| {}, &|| false).unwrap();

    // Disc view
    let disc_arrows = s.compute_direction_field(10, None).unwrap();
    assert!(!disc_arrows.is_empty());
    for a in &disc_arrows {
        let len = a.dir[0].hypot(a.dir[1]);
        assert!((len - 1.0).abs() < 1e-6, "expected unit arrow, got {len}");
        assert!(a.pos[0].is_finite() && a.pos[1].is_finite());
    }

    // Plane view
    let plane_view = ViewSettings {
        kind: ViewKind::Plane,
        projection: -1.0,
        x_min: -3.0,
        x_max: 3.0,
        y_min: -3.0,
        y_max: 3.0,
    };
    let plane_arrows = s
        .compute_direction_field(8, Some(plane_view.clone()))
        .unwrap();
    assert!(!plane_arrows.is_empty());

    // U1 chart view
    let u1_view = ViewSettings {
        kind: ViewKind::U1,
        ..plane_view.clone()
    };
    let u1_arrows = s.compute_direction_field(8, Some(u1_view)).unwrap();
    assert!(!u1_arrows.is_empty());

    // Forward vs backward orbit flow_dir
    let fwd = s
        .integrate_orbit(0.5, 0.5, 1, Some(plane_view.clone()))
        .unwrap();
    assert!(fwd.segments.iter().all(|seg| seg.flow_dir == 1));
    let bwd = s.integrate_orbit(0.5, 0.5, -1, Some(plane_view)).unwrap();
    assert!(bwd.segments.iter().all(|seg| seg.flow_dir == -1));

    // PL (1, 2) Disc view
    let mut pl_proj = Project::default();
    pl_proj.vector_fields[0].xdot = "-y".into();
    pl_proj.vector_fields[0].ydot = "x".into();
    pl_proj.study.p = 1;
    pl_proj.study.q = 2;
    let mut s_pl = Session::new(pl_proj).unwrap();
    s_pl.study(&mut |_, _| {}, &|| false).unwrap();
    let pl_arrows = s_pl.compute_direction_field(8, None).unwrap();
    assert!(!pl_arrows.is_empty());
}

#[test]
fn expanded_builtin_examples_study_cleanly() {
    let examples = builtin_examples();
    assert_eq!(examples.len(), 12, "expected 12 built-in examples");

    let mut results = std::collections::HashMap::new();
    for ex in examples {
        let name = ex.name.clone();
        let mut session = Session::new(ex).unwrap_or_else(|e| panic!("{name}: new failed: {e}"));
        let res = session
            .study(&mut |_, _| {}, &|| false)
            .unwrap_or_else(|e| panic!("{name}: study failed: {e}"));
        assert!(
            !res.singularities.is_empty(),
            "{name}: expected at least one singularity"
        );
        results.insert(name, res);
    }

    // Takens–Bogdanov: nilpotent blow-up at origin with PB index 0
    let tb = &results["Takens–Bogdanov (Nilpotent Blow-up)"];
    let tb_orig = tb
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.x0.abs() < 1e-6 && s.y0.abs() < 1e-6)
        .expect("Takens–Bogdanov origin singularity");
    assert_eq!(tb_orig.kind, "non_elementary");
    assert_eq!(tb_orig.pb_index, Some(0));

    // Kukles cubic weak focus at origin with weakness order >= 2
    let kukles = &results["Kukles Cubic Weak Focus"];
    let kuk_orig = kukles
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.x0.abs() < 1e-6 && s.y0.abs() < 1e-6)
        .expect("Kukles origin singularity");
    assert_eq!(
        kuk_orig.kind, "weak_focus",
        "unexpected Kukles origin: {kuk_orig:?}"
    );
    assert!(
        kuk_orig.weakness_order.unwrap_or(0) >= 2,
        "expected Kukles weakness order >= 2, got {:?}",
        kuk_orig.weakness_order
    );

    // Liénard PL (1, 2)
    let lienard = &results["Liénard System — PL (1, 2)"];
    assert_eq!((lienard.p, lienard.q), (1, 2));

    // Hamiltonian with GCF factor
    let ham_gcf = &results["Hamiltonian with GCF Factor"];
    assert!(!ham_gcf.gcf_curves.is_empty(), "expected GCF curve");
    assert!(
        ham_gcf.hamiltonian.is_some(),
        "expected Hamiltonian expression"
    );

    // Dicritical star singularity (coprime, non-elementary at origin)
    let star = &results["Dicritical Star Singularity"];
    let star_orig = star
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.x0.abs() < 1e-6 && s.y0.abs() < 1e-6)
        .expect("Dicritical Star origin singularity");
    assert_eq!(star_orig.kind, "non_elementary");
    assert!(star.gcf_curves.is_empty(), "expected coprime system");

    // Piecewise Filippov Sliding-Mode: sliding segment, pseudo-equilibrium, fold points
    let sliding = &results["Piecewise Filippov Sliding-Mode"];
    assert!(
        sliding
            .separating_curves
            .iter()
            .any(|c| c.filippov_mode.as_deref() == Some("sliding")),
        "expected sliding segment"
    );
    assert!(
        sliding
            .separating_curves
            .iter()
            .any(|c| c.filippov_mode.as_deref() == Some("crossing")),
        "expected crossing segment"
    );
    assert!(
        sliding
            .singularities
            .iter()
            .any(|s| s.kind == "pseudo_equilibrium"),
        "expected pseudo_equilibrium"
    );
    assert!(
        sliding.singularities.iter().any(|s| s.kind == "fold_point"),
        "expected fold_point"
    );
}

#[test]
fn session_view_override_updates_projection_in_limit_cycles_and_auto_portrait() {
    let mut vdp = builtin_examples()
        .into_iter()
        .find(|e| e.name.contains("Van der Pol"))
        .expect("Van der Pol example");
    vdp.view.kind = ViewKind::Disc;
    vdp.view.projection = -1.0;

    let mut session = Session::new(vdp).unwrap();
    session.study(&mut |_, _| {}, &|| false).unwrap();

    // Override projection to -2.0 for disc-space limit cycle search.
    let override_view = ViewSettings {
        kind: ViewKind::Disc,
        projection: -2.0,
        ..ViewSettings::default()
    };
    let comp_ov = p4_ode::Compactification::Poincare { projection: -2.0 };
    let u_lo = p4_ode::project_to_view(
        p4_ode::r2_to_sphere(0.8, 0.0, comp_ov),
        comp_ov,
        p4_ode::ViewMode::Disc,
    )
    .unwrap()[0];
    let u_hi = p4_ode::project_to_view(
        p4_ode::r2_to_sphere(3.0, 0.0, comp_ov),
        comp_ov,
        p4_ode::ViewMode::Disc,
    )
    .unwrap()[0];

    let search = session
        .inspect_limit_cycles(
            [u_lo, 0.0],
            [u_hi, 0.0],
            p4_ode::SectionSpace::Disc,
            16,
            Some(override_view.clone()),
        )
        .unwrap();
    assert_eq!(
        search.cycles.len(),
        1,
        "expected 1 limit cycle with overridden projection"
    );
    let sv = search.cycles[0].seed_view.expect("seed_view");
    assert!(
        sv[0] >= u_lo && sv[0] <= u_hi && sv[1].abs() < 1e-4,
        "seed_view {sv:?} must lie on overridden section [{u_lo}, {u_hi}]"
    );

    let ap = session
        .auto_portrait(Some(0.2), Some(override_view))
        .unwrap();
    assert!(!ap.orbits.is_empty());
}

#[test]
fn piecewise_auto_portrait_preserves_original_singularity_indices() {
    // VF 0 (active on x < -5) has a virtual singularity at (0, 0), so index 0 is virtual.
    // VF 1 (active on x > -5) is a Hamiltonian Duffing system with a real homoclinic saddle at (0, 0).
    let proj = Project {
        vector_fields: vec![
            p4_engine::VectorFieldSpec {
                xdot: "x".into(),
                ydot: "-y".into(),
                gcf: "0".into(),
                params: vec![],
            },
            p4_engine::VectorFieldSpec {
                xdot: "y".into(),
                ydot: "x - x^3".into(),
                gcf: "0".into(),
                params: vec![],
            },
        ],
        separating_curves: vec![p4_engine::SeparatingCurveSpec {
            expr: "x + 5".into(),
            num_points: 100,
        }],
        vf_regions: vec![
            p4_engine::RegionAssignment {
                index: 0,
                signs: vec![-1],
            },
            p4_engine::RegionAssignment {
                index: 1,
                signs: vec![1],
            },
        ],
        ..Project::default()
    };

    let mut session = Session::new(proj).unwrap();
    let study = session.study(&mut |_, _| {}, &|| false).unwrap();
    let virt_idx = study
        .singularities
        .iter()
        .find(|s| s.is_virtual)
        .expect("expected virtual singularity from VF 0")
        .index;
    let real_saddle = study
        .singularities
        .iter()
        .find(|s| !s.is_infinite && !s.is_virtual && s.kind == "saddle")
        .expect("expected real Duffing saddle from VF 1");
    assert!(
        real_saddle.index > virt_idx,
        "expected real saddle index {} > virtual index {virt_idx}",
        real_saddle.index
    );

    let ap = session.auto_portrait(Some(0.25), None).unwrap();
    assert!(
        !ap.connections.is_empty(),
        "expected homoclinic saddle connection on Duffing system"
    );
    for conn in &ap.connections {
        assert_eq!(conn.from_sing, real_saddle.index);
        assert_eq!(conn.to_sing, real_saddle.index);
        assert_ne!(conn.from_sing, virt_idx);
    }
}

#[test]
fn p5_multiline_param_values_preserve_spaced_expressions() {
    let p5_ml = "\
P5
0
1
1
2
1
x
400
3
a
b
c
2
0 -1
1 1
0
1
8
0.01
0
10
10
10
5
a*x - y
b*y + c
0
1 / 2
3
sqrt(2)
1
8
0.01
0
10
10
10
5
-x
-y
0
1 / 3
4
sqrt(3)
0
";
    let proj = import_inp(p5_ml).unwrap();
    assert_eq!(proj.vector_fields.len(), 2);
    assert_eq!(
        proj.vector_fields[0]
            .params
            .iter()
            .map(|p| (p.label.as_str(), p.value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "1 / 2"), ("b", "3"), ("c", "sqrt(2)")]
    );
    assert_eq!(
        proj.vector_fields[1]
            .params
            .iter()
            .map(|p| (p.label.as_str(), p.value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "1 / 3"), ("b", "4"), ("c", "sqrt(3)")]
    );

    // Compact single-line param lists still work.
    let p5_compact = "\
P5
0
1 1
2 1
x 100
2
a b
2
0 -1
1 1
0
1 8 0.01 0
10 10 10 5
a*x
b*y
0
1 2
1 8 0.01 0
10 10 10 5
-a*x
-b*y
0
3 4
0
";
    let proj_c = import_inp(p5_compact).unwrap();
    assert_eq!(
        proj_c.vector_fields[0]
            .params
            .iter()
            .map(|p| (p.label.as_str(), p.value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "1"), ("b", "2")]
    );
    assert_eq!(
        proj_c.vector_fields[1]
            .params
            .iter()
            .map(|p| (p.label.as_str(), p.value.as_str()))
            .collect::<Vec<_>>(),
        vec![("a", "3"), ("b", "4")]
    );
}

#[test]
fn import_inp_rejects_invalid_weights_counts_floats_and_preserves_final_curve_omitting_points() {
    // p == 0
    assert!(import_inp("0\n1\n8\n0.01\n1\n10 10 10 5\n0 1\nx\n-y\n0\n0\n").is_err());
    // q == 0
    assert!(import_inp("0\n1\n8\n0.01\n1\n10 10 10 5\n1 0\nx\n-y\n0\n0\n").is_err());
    // Non-finite epsilon
    assert!(import_inp("0\n1\n8\nNaN\n1\n10 10 10 5\n1 1\nx\n-y\n0\n0\n").is_err());
    assert!(import_inp("0\n1\n8\ninf\n1\n10 10 10 5\n1 1\nx\n-y\n0\n0\n").is_err());
    // Non-finite x0 in OnePoint mode
    assert!(import_inp("3\n1\n8\n0.01\n1\n10 10 10 5\ninf 0\nx\n-y\n0\n0\n").is_err());
    // P5 num_vf == 0
    assert!(import_inp("P5\n0\n1 1\n0 0\n0\n0\n0\n").is_err());
    // P5 p == 0
    assert!(import_inp("P5\n0\n0 1\n1 0\n0\n0\n0\n").is_err());

    // P5 where final separating curve omits numPoints and numParams = 1 precedes label "a"
    let p5_no_pts = "\
P5
0
1 1
1 1
x
1
a
0
0
1 8 0.01 0
10 10 10 5
a*x
-y
0
2
0
";
    let proj = import_inp(p5_no_pts).unwrap();
    assert_eq!(proj.separating_curves.len(), 1);
    assert_eq!(proj.separating_curves[0].expr, "x");
    assert_eq!(proj.separating_curves[0].num_points, 400);
    assert_eq!(proj.vector_fields[0].params.len(), 1);
    assert_eq!(proj.vector_fields[0].params[0].label, "a");
    assert_eq!(proj.vector_fields[0].params[0].value, "2");
}

#[test]
fn session_rejects_inverted_view_bounds_and_guards_unstudied_arbitrary_curve() {
    let bad_x = Project {
        view: p4_engine::ViewSettings {
            x_min: 2.0,
            x_max: 2.0,
            ..p4_engine::ViewSettings::default()
        },
        ..Project::default()
    };
    assert!(Session::new(bad_x).is_err());

    let bad_y = Project {
        view: p4_engine::ViewSettings {
            y_min: 3.0,
            y_max: -1.0,
            ..p4_engine::ViewSettings::default()
        },
        ..Project::default()
    };
    assert!(Session::new(bad_y).is_err());

    let proj = Project {
        vector_fields: vec![p4_engine::VectorFieldSpec {
            xdot: "a*x".into(),
            ydot: "-y".into(),
            gcf: "0".into(),
            params: vec![p4_engine::ParamSpec {
                label: "a".into(),
                value: "2".into(),
            }],
        }],
        ..Project::default()
    };
    let mut session = Session::new(proj).unwrap();
    assert!(matches!(
        session.compute_arbitrary_curve("x - a", [-3.0, 3.0, -3.0, 3.0], None),
        Err(p4_engine::EngineError::NotStudied)
    ));
    let _ = session.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(session
        .project_full_scene(&p4_engine::ViewSettings {
            x_min: 5.0,
            x_max: -5.0,
            ..p4_engine::ViewSettings::default()
        })
        .is_err());
    let curve = session
        .compute_arbitrary_curve("x - a", [-3.0, 3.0, -3.0, 3.0], None)
        .unwrap();
    assert!(!curve.is_empty());
}

#[test]
fn imports_and_studies_inp_with_forward_param_references() {
    let inp = [
        "0",
        "1",
        "8",
        "0.01",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "y+l1*x^2+l2*x*y",
        "x^2+l3*x*y+l4*y^2",
        "0",
        "4",
        "l1",
        "0",
        "l2",
        "l4+1",
        "l3",
        "l1+2",
        "l4",
        "(l3^2+1)/4",
    ]
    .join("\r\n");

    let project = import_inp(&inp).unwrap();
    assert_eq!(project.vector_fields[0].params.len(), 4);
    assert_eq!(project.vector_fields[0].params[1].label, "l2");
    assert_eq!(project.vector_fields[0].params[1].value, "l4+1");
    assert_eq!(project.vector_fields[0].params[3].label, "l4");
    assert_eq!(project.vector_fields[0].params[3].value, "(l3^2+1)/4");

    let mut session = Session::new(project).unwrap();
    let res = session.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(!res.singularities.is_empty());
    assert!(!res.used_numeric_constants);
}

#[test]
fn imports_and_studies_cherkas30_inp_with_forward_param_references() {
    let inp = [
        "0",
        "1",
        "8",
        ".01",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "1+x*y",
        "a00+a10*x+a01*y+a20*x^2+a11*x*y+a02*y^2",
        "1",
        "6",
        "a00",
        "a01+a11-a10-a20-a02",
        "a10",
        "15.28",
        "a01",
        "8.4",
        "a20",
        "-12",
        "a11",
        "-1.398",
        "a02",
        "3",
    ]
    .join("\r\n");

    let project = import_inp(&inp).unwrap();
    assert_eq!(project.vector_fields[0].params.len(), 6);
    assert_eq!(project.vector_fields[0].params[0].label, "a00");
    assert_eq!(
        project.vector_fields[0].params[0].value,
        "a01+a11-a10-a20-a02"
    );

    let mut session = Session::new(project).unwrap();
    let res = session.study(&mut |_, _| {}, &|| false).unwrap();
    assert_eq!(res.singularities.len(), 8);
    assert!(!res.used_numeric_constants);
    assert!(res.poincare_hopf.as_ref().is_some_and(|ph| ph.valid));
}

#[test]
fn imports_and_studies_aa16_inp_with_valid_poincare_hopf() {
    let inp = [
        "0",
        "1",
        "8",
        "0.00001",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "g*x^2+2*h*x*y+(n-g-2*h)*y^2",
        "y+cl*x^2+(2*g+2*h-2*cl-n)*x*y+(2*h+cl+2*(n-g-2*h))*y^2+a*(g*x^2+2*h*x*y+(n-g-2*h)*y^2)",
        "0",
        "5",
        "g",
        "1",
        "h",
        "3",
        "cl",
        "11/5",
        "n",
        "(g+h)^2/g",
        "a",
        "0.001",
    ]
    .join("\r\n");

    let project = import_inp(&inp).unwrap();
    let mut session = Session::new(project).unwrap();
    let res = session.study(&mut |_, _| {}, &|| false).unwrap();
    assert_eq!(res.singularities.len(), 8);

    let finite: Vec<_> = res
        .singularities
        .iter()
        .filter(|s| !s.is_infinite)
        .collect();
    assert_eq!(finite.len(), 2);

    let origin = finite
        .iter()
        .find(|s| s.x0.abs() < 1e-9 && s.y0.abs() < 1e-9)
        .expect("expected finite singularity at (0, 0)");
    assert_eq!(origin.kind, "semi_elementary");
    assert_eq!(origin.stype1, Some(1));

    let second = finite
        .iter()
        .find(|s| (s.x0 - 15.0 / 416.0).abs() < 1e-6 && (s.y0 + 5.0 / 416.0).abs() < 1e-6)
        .expect("expected finite singularity at (15/416, -5/416)");
    assert_eq!(second.kind, "semi_elementary");
    assert_eq!(second.stype1, Some(2));

    let ph = res
        .poincare_hopf
        .as_ref()
        .expect("expected Poincare-Hopf check");
    assert!(ph.applicable);
    assert!(ph.valid);
    assert_eq!(ph.sphere_sum, 2);
}

#[test]
fn palette_json_deserializes_v92_defaults_and_saddle_node_alias() {
    let legacy_json = r##"{
        "background": "#ffffff",
        "foreground": "#111827",
        "orbit": "#1d4ed8",
        "sep_stable": "#2563eb",
        "sep_unstable": "#dc2626",
        "sep_center_stable": "#0891b2",
        "sep_center_unstable": "#ea580c",
        "gcf": "#7c3aed",
        "separating_curve": "#0f766e",
        "arbitrary_curve": "#9333ea",
        "isocline": "#65a30d",
        "limit_cycle_stable": "#15803d",
        "limit_cycle_unstable": "#b91c1c",
        "saddle": "#dc2626",
        "node_stable": "#2563eb",
        "node_unstable": "#ea580c",
        "focus_stable": "#0d9488",
        "focus_unstable": "#d97706",
        "center": "#7c3aed",
        "saddle_node": "#ff00ff",
        "non_elementary": "#be123c"
    }"##;
    let pal: p4_engine::ColorPalette = serde_json::from_str(legacy_json).unwrap();
    let defaults = p4_engine::ColorPalette::default();
    assert_eq!(pal.semi_elementary, "#ff00ff");
    assert_eq!(pal.selected_sep, defaults.selected_sep);
    assert_eq!(pal.weak_focus_unknown, defaults.weak_focus_unknown);
    assert_eq!(pal.degenerate_inf, defaults.degenerate_inf);
    assert_eq!(pal.filippov_sliding, defaults.filippov_sliding);
}

#[test]
fn semi_elementary_separatrices_emit_center_sep_kind() {
    let mut proj = Project::default();
    proj.vector_fields[0].xdot = "x^2".to_owned();
    proj.vector_fields[0].ydot = "-y".to_owned();
    let mut session = Session::new(proj).unwrap();
    let _ = session.study(&mut |_, _| {}, &|| false).unwrap();
    let seps = session.plot_all_separatrices(None).unwrap();
    let kinds: std::collections::BTreeSet<_> = seps
        .iter()
        .flat_map(|o| o.segments.iter())
        .filter_map(|s| s.sep_kind.as_deref())
        .collect();
    assert!(
        kinds.contains("center_stable") || kinds.contains("center_unstable"),
        "expected center separatrix kind, got {kinds:?}"
    );
    assert!(
        kinds.contains("stable") || kinds.contains("unstable"),
        "expected hyperbolic separatrix kind, got {kinds:?}"
    );
}

#[test]
fn study_settings_default_precision_is_8_and_preserves_explicit_values() {
    let settings = p4_engine::StudySettings::default();
    assert_eq!(settings.precision, 8);
    assert_eq!(Project::default().study.precision, 8);

    let omitted: p4_engine::StudySettings = serde_json::from_str("{}").unwrap();
    assert_eq!(omitted.precision, 8);
    assert_eq!(omitted.precision0, 0);

    let explicit: p4_engine::StudySettings = serde_json::from_str(r#"{"precision": 15}"#).unwrap();
    assert_eq!(explicit.precision, 15);
}

#[test]
fn ex02_per_branch_separatrix_stepping_and_epsilon_override() {
    let inp = [
        "0",
        "1",
        "2",
        "0.01",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "a*x^3+b*x^2*y+c*x*y^2+y^4",
        "a*x^2*y+b*x*y^2+c*y^3",
        "0",
        "3",
        "a",
        "1",
        "b",
        "2",
        "c",
        "-1",
    ]
    .join("\r\n");
    let proj = import_inp(&inp).unwrap();
    let mut session = Session::new(proj).unwrap();
    let study = session.study(&mut |_, _| {}, &|| false).unwrap();
    let origin = study
        .singularities
        .iter()
        .find(|s| s.chart == "R2" && s.x0.hypot(s.y0) < 1e-6)
        .expect("R2 origin singularity");

    let branches = session.list_singularity_branches(origin.index).unwrap();
    assert!(
        !branches.is_empty(),
        "expected blow-up branches at R2 (0,0)"
    );
    assert!(branches.iter().all(|b| !b.plotted && b.source == "blowup"));

    let max_dist = |dto: &p4_engine::OrbitDto| {
        dto.segments
            .iter()
            .flat_map(|s| s.points.iter())
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0_f64, f64::max)
    };

    // Default epsilon = 0.01 stalls near origin
    let upd_def = session
        .plot_single_separatrix(origin.index, 0, None, None)
        .unwrap();
    assert_eq!(upd_def.separatrices.len(), 1);
    assert_eq!(
        upd_def.branches[0].stop_reason.as_deref(),
        Some("max_points")
    );
    let d_def = max_dist(&upd_def.separatrices[0]);

    // Larger epsilon_override replaces in place (still 1 trace) and escapes further
    let upd_big = session
        .plot_single_separatrix(origin.index, 0, Some(0.15), None)
        .unwrap();
    assert_eq!(upd_big.separatrices.len(), 1);
    assert!((upd_big.branches[0].active_epsilon - 0.15).abs() < 1e-12);
    let d_big = max_dist(&upd_big.separatrices[0]);
    assert!(
        d_big > d_def * 2.0,
        "expected epsilon=0.15 branch to escape much further than default (d_big={d_big}, d_def={d_def})"
    );

    // Continuing extends point count
    let pts_before = upd_big.branches[0].point_count;
    let upd_cont = session
        .continue_separatrix_branch(origin.index, 0, None)
        .unwrap();
    assert!(
        upd_cont.branches[0].point_count > pts_before,
        "expected continue_separatrix_branch to extend point count"
    );

    // Removing clears just that branch
    let upd_rm = session
        .remove_separatrix_branch(origin.index, 0, None)
        .unwrap();
    assert!(upd_rm.separatrices.is_empty());
    assert!(!upd_rm.branches[0].plotted);
}

#[test]
fn aa16_center_manifold_branch_responds_to_epsilon_override() {
    let inp = [
        "0",
        "1",
        "8",
        "0.00001",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "g*x^2+2*h*x*y+(n-g-2*h)*y^2",
        "y+cl*x^2+(2*g+2*h-2*cl-n)*x*y+(2*h+cl+2*(n-g-2*h))*y^2+a*(g*x^2+2*h*x*y+(n-g-2*h)*y^2)",
        "0",
        "5",
        "g",
        "1",
        "h",
        "3",
        "cl",
        "11/5",
        "n",
        "(g+h)^2/g",
        "a",
        "0.001",
    ]
    .join("\r\n");
    let proj = import_inp(&inp).unwrap();
    let mut session = Session::new(proj).unwrap();
    let study = session.study(&mut |_, _| {}, &|| false).unwrap();
    let origin = study
        .singularities
        .iter()
        .find(|s| s.chart == "R2" && s.x0.hypot(s.y0) < 1e-6)
        .expect("R2 origin semi-elementary singularity");

    let branches = session.list_singularity_branches(origin.index).unwrap();
    let center_idx = branches
        .iter()
        .find(|b| b.source == "center")
        .expect("center branch at AA16 origin")
        .branch_index;

    let max_dist = |dto: &p4_engine::OrbitDto| {
        dto.segments
            .iter()
            .flat_map(|s| s.points.iter())
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0_f64, f64::max)
    };

    let upd_tiny = session
        .plot_single_separatrix(origin.index, center_idx, None, None)
        .unwrap();
    let d_tiny = max_dist(&upd_tiny.separatrices[0]);

    let upd_larger = session
        .plot_single_separatrix(origin.index, center_idx, Some(0.02), None)
        .unwrap();
    assert_eq!(upd_larger.separatrices.len(), 1);
    let d_larger = max_dist(&upd_larger.separatrices[0]);
    assert!(
        d_larger > d_tiny * 5.0,
        "expected center branch with epsilon=0.02 to escape further than epsilon=1e-5 (d_larger={d_larger}, d_tiny={d_tiny})"
    );
}

#[test]
fn per_branch_duffing_updates_connections_and_avoids_duplicates() {
    let mut proj = Project::default();
    proj.vector_fields[0].xdot = "y".to_owned();
    proj.vector_fields[0].ydot = "x - x^2".to_owned();
    proj.integration.max_points = 1200;
    proj.integration.h_max = 0.05;
    let mut session = Session::new(proj).unwrap();
    let study = session.study(&mut |_, _| {}, &|| false).unwrap();
    let saddle = study
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.kind == "saddle")
        .expect("Duffing saddle at origin");

    let branches = session.list_singularity_branches(saddle.index).unwrap();
    assert_eq!(branches.len(), 4);

    let mut last_upd = None;
    for b in &branches {
        last_upd = Some(
            session
                .plot_single_separatrix(saddle.index, b.branch_index, None, None)
                .unwrap(),
        );
    }
    let upd = last_upd.unwrap();
    assert_eq!(upd.separatrices.len(), 4);
    assert!(
        upd.connections.iter().any(|c| c.kind == "homoclinic"),
        "expected homoclinic connection once all 4 Duffing branches are plotted"
    );

    // Plotting the same singularity twice replaces traces instead of duplicating
    let first_call = session
        .plot_singularity_separatrices(saddle.index, None)
        .unwrap();
    let second_call = session
        .plot_singularity_separatrices(saddle.index, None)
        .unwrap();
    assert_eq!(first_call.len(), 4);
    assert_eq!(second_call.len(), 4);
    let full = session.project_full_scene(&session.project().view).unwrap();
    assert_eq!(full.separatrices.len(), 4);

    // Removing one branch clears the homoclinic connection
    let after_rm = session
        .remove_separatrix_branch(saddle.index, 0, None)
        .unwrap();
    assert_eq!(after_rm.separatrices.len(), 3);
    assert_eq!(
        after_rm.connections.len(),
        0,
        "expected homoclinic connection cleared when one forming branch is removed"
    );
}

#[test]
fn extended_descriptions_and_sectors_for_aa16_ex02_and_dipole() {
    // 1. AA16.inp: semi-elementary saddle-nodes with center reduced flow and Taylor jets.
    let aa16_inp = [
        "0",
        "1",
        "8",
        "0.00001",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "g*x^2+2*h*x*y+(n-g-2*h)*y^2",
        "y+cl*x^2+(2*g+2*h-2*cl-n)*x*y+(2*h+cl+2*(n-g-2*h))*y^2+a*(g*x^2+2*h*x*y+(n-g-2*h)*y^2)",
        "0",
        "5",
        "g",
        "1",
        "h",
        "3",
        "cl",
        "11/5",
        "n",
        "(g+h)^2/g",
        "a",
        "0.001",
    ]
    .join("\r\n");
    let mut aa16_sess = Session::new(import_inp(&aa16_inp).unwrap()).unwrap();
    let aa16_res = aa16_sess.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(aa16_res
        .fin_log_extended
        .contains("Center manifold reduced flow:"));
    assert!(aa16_res.fin_log_extended.contains("center separatrix:"));
    assert!(aa16_res
        .singularities
        .iter()
        .all(|s| s.extended_details.as_deref().is_some_and(|d| !d.is_empty())));

    // 2. ex02.inp: non-elementary finite and infinite points with blow-up logs, sectors, and ASCII diagrams.
    let ex02_inp = [
        "0",
        "1",
        "2",
        "0.01",
        "0",
        "6",
        "10",
        "20",
        "4",
        "1",
        "1",
        "a*x^3+b*x^2*y+c*x*y^2+y^4",
        "a*x^2*y+b*x*y^2+c*y^3",
        "0",
        "3",
        "a",
        "1",
        "b",
        "2",
        "c",
        "-1",
    ]
    .join("\r\n");
    let mut ex02_sess = Session::new(import_inp(&ex02_inp).unwrap()).unwrap();
    let ex02_res = ex02_sess.study(&mut |_, _| {}, &|| false).unwrap();
    assert!(ex02_res.fin_log_extended.contains("Blow-up log:"));
    assert!(ex02_res
        .fin_log_extended
        .contains("Sector representation (counterclockwise):"));
    assert!(ex02_res
        .inf_log_extended
        .contains("Sector representation (counterclockwise):"));
    let ex02_origin = ex02_res
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.x0.hypot(s.y0) < 1e-6)
        .expect("ex02 origin");
    assert!(ex02_origin
        .sectors
        .as_ref()
        .is_some_and(|secs| !secs.is_empty()));
    assert!(ex02_origin
        .extended_details
        .as_deref()
        .is_some_and(|d| d.contains("Poincaré–Bendixson index:")));

    // 3. Dipole x' = x^2 - y^2, y' = 2*x*y: index +2 with 2 elliptic sectors and ELL diagram.
    let mut dipole = Project::default();
    dipole.vector_fields[0].xdot = "x^2 - y^2".to_owned();
    dipole.vector_fields[0].ydot = "2*x*y".to_owned();
    let mut dipole_sess = Session::new(dipole).unwrap();
    let dipole_res = dipole_sess.study(&mut |_, _| {}, &|| false).unwrap();
    let dip_orig = dipole_res
        .singularities
        .iter()
        .find(|s| !s.is_infinite && s.x0.hypot(s.y0) < 1e-6)
        .expect("dipole origin");
    assert_eq!(dip_orig.pb_index, Some(2));
    assert_eq!(
        dip_orig.sectors.as_deref(),
        Some(&["elliptic".to_owned(), "elliptic".to_owned()][..])
    );
    assert!(
        dip_orig
            .extended_details
            .as_deref()
            .is_some_and(|d| d.contains("ELL")),
        "expected ELL in dipole ASCII diagram: {:?}",
        dip_orig.extended_details
    );
}
