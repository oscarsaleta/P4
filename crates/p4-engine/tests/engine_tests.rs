use p4_engine::{
    builtin_examples, import_inp, Project, Session, StudyMode, ViewKind, ViewSettings,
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
