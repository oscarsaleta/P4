use p4_engine::{builtin_examples, import_inp, Project, Session, StudyMode};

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
