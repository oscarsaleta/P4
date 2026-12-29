use p4_engine::{
    IntegrationSettings, OrbitDto, PolylineDto, Project, SceneSnapshot, StudyResult, ViewKind,
    ViewSettings,
};
use p4_wasm::shim;

#[test]
fn version_matches_workspace() {
    assert_eq!(shim::version(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn examples_parse_and_roundtrip() {
    let raw = shim::builtin_examples_json().expect("builtin examples json");
    let examples: Vec<Project> = serde_json::from_str(&raw).expect("deserialize examples");
    assert!(examples.len() >= 6);
    for ex in &examples {
        let j = serde_json::to_string(ex).unwrap();
        let norm = shim::parse_project_json(&j).expect("parse_project_json");
        assert!(!norm.is_empty());
    }
}

#[test]
fn session_full_json_workflow() {
    let examples_raw = shim::builtin_examples_json().unwrap();
    let examples: Vec<Project> = serde_json::from_str(&examples_raw).unwrap();
    let saddle_json = serde_json::to_string(&examples[0]).unwrap();

    let mut session = shim::session_from_json(&saddle_json).expect("create session");
    let mut progress_calls = Vec::new();
    let mut on_progress = |frac: f64, msg: &str| progress_calls.push((frac, msg.to_owned()));
    let study_raw = shim::study_json(&mut session, &mut on_progress, &|| false).expect("study");
    assert!(!progress_calls.is_empty());
    assert!((progress_calls.last().unwrap().0 - 1.0).abs() < 1e-12);

    let study: StudyResult = serde_json::from_str(&study_raw).unwrap();
    assert!(study.singularities.iter().any(|s| s.kind == "saddle"));

    // Orbit
    let orbit_raw = shim::integrate_orbit_json(&mut session, 1.0, 0.5, 1, None).expect("orbit");
    let orbit: OrbitDto = serde_json::from_str(&orbit_raw).unwrap();
    assert!(!orbit.segments.is_empty());

    // Separatrices
    let seps_raw = shim::plot_all_separatrices_json(&mut session, None).expect("seps");
    let seps: Vec<OrbitDto> = serde_json::from_str(&seps_raw).unwrap();
    assert!(!seps.is_empty());

    let idx = shim::find_nearest_singularity_json(&session, 0.0, 0.0, None)
        .expect("nearest")
        .expect("some singularity");
    let one_raw =
        shim::plot_singularity_separatrices_json(&mut session, idx, None).expect("one sing sep");
    let one: Vec<OrbitDto> = serde_json::from_str(&one_raw).unwrap();
    assert!(!one.is_empty());

    // Per-branch separatrix shims
    let branches_raw =
        shim::list_singularity_branches_json(&session, idx).expect("list_singularity_branches");
    let branches: Vec<p4_engine::SeparatrixBranchInfo> =
        serde_json::from_str(&branches_raw).unwrap();
    assert_eq!(branches.len(), one.len());
    let upd_raw = shim::plot_single_separatrix_json(&mut session, idx, 0, Some(0.05), None)
        .expect("plot_single_separatrix");
    let upd: p4_engine::SeparatrixUpdateDto = serde_json::from_str(&upd_raw).unwrap();
    assert!(upd.branches[0].plotted);
    let cont_b_raw = shim::continue_separatrix_branch_json(&mut session, idx, 0, None)
        .expect("continue_separatrix_branch");
    let cont_b: p4_engine::SeparatrixUpdateDto = serde_json::from_str(&cont_b_raw).unwrap();
    assert!(cont_b.branches[0].point_count >= upd.branches[0].point_count);
    let rm_raw = shim::remove_separatrix_branch_json(&mut session, idx, 0, None)
        .expect("remove_separatrix_branch");
    let rm: p4_engine::SeparatrixUpdateDto = serde_json::from_str(&rm_raw).unwrap();
    assert!(!rm.branches[0].plotted);
    assert!(shim::plot_single_separatrix_json(&mut session, idx, 99, None, None).is_err());
    assert!(shim::plot_single_separatrix_json(&mut session, idx, 0, Some(-1.0), None).is_err());
    assert!(shim::continue_separatrix_branch_json(&mut session, idx, 0, None).is_err());

    // Arbitrary curve and isocline
    let curve_raw = shim::compute_arbitrary_curve_json(
        &mut session,
        "x^2 + y^2 - 1",
        [-2.0, 2.0, -2.0, 2.0],
        None,
    )
    .expect("arbitrary curve");
    let curve: Vec<PolylineDto> = serde_json::from_str(&curve_raw).unwrap();
    assert!(!curve.is_empty());

    let iso_raw =
        shim::compute_isoclines_json(&mut session, 0, Some(0.0), [-2.0, 2.0, -2.0, 2.0], None)
            .expect("isocline");
    let iso: Vec<PolylineDto> = serde_json::from_str(&iso_raw).unwrap();
    assert!(!iso.is_empty());

    // Live integration settings update
    let int_json = serde_json::to_string(&IntegrationSettings {
        max_points: 100,
        ..IntegrationSettings::default()
    })
    .unwrap();
    shim::set_integration_json(&mut session, &int_json).expect("set_integration");

    // Reproject full scene to Plane (verifies orbits move to Cartesian scale)
    let plane_view = serde_json::to_string(&ViewSettings {
        kind: ViewKind::Plane,
        projection: -1.0,
        x_min: -3.0,
        x_max: 3.0,
        y_min: -3.0,
        y_max: 3.0,
    })
    .unwrap();
    let re_raw = shim::project_scene_json(&session, &plane_view).expect("reproject");
    let re: StudyResult = serde_json::from_str(&re_raw).unwrap();
    assert_eq!(re.singularities.len(), study.singularities.len());

    let full_raw = shim::project_full_scene_json(&session, &plane_view).expect("full reproject");
    let full: SceneSnapshot = serde_json::from_str(&full_raw).unwrap();
    assert_eq!(full.orbits.len(), 1);
    let seed = full.orbits[0].segments[0].points[0];
    assert!((seed[0] - 1.0).abs() < 1e-6 && (seed[1] - 0.5).abs() < 1e-6);
    assert!(!full.separatrices.is_empty());
    assert!(!full.arbitrary_curves.is_empty());
    assert!(!full.isoclines.is_empty());

    // Undo / clear overlays
    let cont_raw = shim::continue_last_orbit_json(&mut session, None, Some(&plane_view))
        .expect("continue_last_orbit");
    let cont: OrbitDto = serde_json::from_str(&cont_raw).unwrap();
    assert!(!cont.segments.is_empty());

    session.undo_arbitrary_curve();
    session.undo_isocline();
    let after_undo_curves: SceneSnapshot =
        serde_json::from_str(&shim::project_full_scene_json(&session, &plane_view).unwrap())
            .unwrap();
    assert!(after_undo_curves.arbitrary_curves.is_empty());
    assert!(after_undo_curves.isoclines.is_empty());

    session.undo_orbit();
    session.clear_orbits();
    let after_clear: SceneSnapshot =
        serde_json::from_str(&shim::project_full_scene_json(&session, &plane_view).unwrap())
            .unwrap();
    assert!(after_clear.orbits.is_empty());

    // Invalid integration settings return Err
    let bad_int = serde_json::to_string(&IntegrationSettings {
        h_min: 0.5,
        h_max: 0.1,
        ..IntegrationSettings::default()
    })
    .unwrap();
    assert!(shim::set_integration_json(&mut session, &bad_int).is_err());

    // Invalid JSON returns Err
    assert!(shim::parse_project_json("{").is_err());
    assert!(shim::import_inp_json("").is_err());
    assert!(shim::import_inp_json("0\n1\n8\n0.01\n1\n10 10 10 5\n0 1\nx\n-y\n0\n0\n").is_err());
}

#[test]
fn cancellation_stops_study() {
    let examples_raw = shim::builtin_examples_json().unwrap();
    let examples: Vec<Project> = serde_json::from_str(&examples_raw).unwrap();
    let j = serde_json::to_string(&examples[0]).unwrap();
    let mut session = shim::session_from_json(&j).unwrap();
    let err = shim::study_json(&mut session, &mut |_, _| {}, &|| true).unwrap_err();
    assert!(err.to_lowercase().contains("cancel"));
}

#[test]
fn export_shims_emit_all_formats() {
    let examples_raw = shim::builtin_examples_json().unwrap();
    let examples: Vec<Project> = serde_json::from_str(&examples_raw).unwrap();
    let proj = examples[0].clone();
    let proj_json = serde_json::to_string(&proj).unwrap();
    let mut session = shim::session_from_json(&proj_json).unwrap();
    let _ = shim::study_json(&mut session, &mut |_, _| {}, &|| false).unwrap();
    let view_json = serde_json::to_string(&proj.view).unwrap();
    let snap: SceneSnapshot =
        serde_json::from_str(&shim::project_full_scene_json(&session, &view_json).unwrap())
            .unwrap();
    let export_scene = p4_export::ExportScene::from_snapshot(snap, proj.view, proj.colors, vec![]);
    let scene_json = serde_json::to_string(&export_scene).unwrap();
    let opts_json = serde_json::to_string(&p4_export::ExportOptions {
        width: 320,
        height: 240,
        include_legend: true,
        png_scale: 1,
        ..p4_export::ExportOptions::default()
    })
    .unwrap();

    let svg = shim::export_svg_json(&scene_json, Some(&opts_json)).unwrap();
    assert!(svg.contains("<svg "));
    let pdf = shim::export_pdf_json(&scene_json, Some(&opts_json)).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4\n"));
    let tex = shim::export_tikz_json(&scene_json, Some(&opts_json)).unwrap();
    assert!(tex.contains("\\begin{tikzpicture}"));
    let png = shim::export_png_json(&scene_json, Some(&opts_json)).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
}
