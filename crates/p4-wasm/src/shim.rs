//! Pure-Rust JSON shims backing `p4-wasm` so they can be unit-tested natively
//! with `cargo test` without a browser or Node runtime.

use p4_engine::{
    builtin_examples, import_inp, IntegrationSettings, Project, Session, ViewSettings,
};

pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

pub fn parse_project_json(json: &str) -> Result<String, String> {
    let project: Project = serde_json::from_str(json).map_err(|e| e.to_string())?;
    // Validate via Session::new so invalid projects fail early.
    let _ = Session::new(project.clone()).map_err(|e| e.to_string())?;
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

pub fn import_inp_json(text: &str) -> Result<String, String> {
    let project = import_inp(text).map_err(|e| e.to_string())?;
    let _ = Session::new(project.clone()).map_err(|e| e.to_string())?;
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

pub fn builtin_examples_json() -> Result<String, String> {
    let examples = builtin_examples();
    serde_json::to_string(&examples).map_err(|e| e.to_string())
}

pub fn parse_opt_view(view_json: Option<&str>) -> Result<Option<ViewSettings>, String> {
    match view_json {
        Some(s) if !s.trim().is_empty() => {
            let v: ViewSettings = serde_json::from_str(s).map_err(|e| e.to_string())?;
            Ok(Some(v))
        }
        _ => Ok(None),
    }
}

pub fn session_from_json(project_json: &str) -> Result<Session, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| e.to_string())?;
    Session::new(project).map_err(|e| e.to_string())
}

pub fn study_json(
    session: &mut Session,
    on_progress: &mut dyn FnMut(f64, &str),
    is_cancelled: &dyn Fn() -> bool,
) -> Result<String, String> {
    let res = session
        .study(on_progress, is_cancelled)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&res).map_err(|e| e.to_string())
}

pub fn set_integration_json(session: &mut Session, integration_json: &str) -> Result<(), String> {
    let settings: IntegrationSettings =
        serde_json::from_str(integration_json).map_err(|e| e.to_string())?;
    session.set_integration(settings).map_err(|e| e.to_string())
}

pub fn integrate_orbit_json(
    session: &mut Session,
    x: f64,
    y: f64,
    dir: i8,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .integrate_orbit(x, y, dir, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn continue_last_orbit_json(
    session: &mut Session,
    dir: Option<i8>,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .continue_last_orbit(dir, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn plot_all_separatrices_json(
    session: &mut Session,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .plot_all_separatrices(view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn auto_portrait_json(
    session: &mut Session,
    density: Option<f64>,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .auto_portrait(density, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn list_singularity_branches_json(
    session: &Session,
    sing_index: usize,
) -> Result<String, String> {
    let branches = session
        .list_singularity_branches(sing_index)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&branches).map_err(|e| e.to_string())
}

pub fn plot_single_separatrix_json(
    session: &mut Session,
    sing_index: usize,
    branch_index: usize,
    epsilon_override: Option<f64>,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .plot_single_separatrix(sing_index, branch_index, epsilon_override, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn continue_separatrix_branch_json(
    session: &mut Session,
    sing_index: usize,
    branch_index: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .continue_separatrix_branch(sing_index, branch_index, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn remove_separatrix_branch_json(
    session: &mut Session,
    sing_index: usize,
    branch_index: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dto = session
        .remove_separatrix_branch(sing_index, branch_index, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn plot_singularity_separatrices_json(
    session: &mut Session,
    sing_index: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .plot_singularity_separatrices(sing_index, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn compute_arbitrary_curve_json(
    session: &mut Session,
    expr: &str,
    bounds: [f64; 4],
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .compute_arbitrary_curve(expr, bounds, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn compute_isoclines_json(
    session: &mut Session,
    vf_index: usize,
    slope: Option<f64>,
    bounds: [f64; 4],
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .compute_isoclines(vf_index, slope, bounds, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn find_limit_cycles_json(
    session: &mut Session,
    p0: [f64; 2],
    p1: [f64; 2],
    grid_samples: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .find_limit_cycles(p0, p1, grid_samples, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn find_limit_cycles_in_space_json(
    session: &mut Session,
    p0: [f64; 2],
    p1: [f64; 2],
    section_space: &str,
    grid_samples: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let space = p4_engine::SectionSpace::parse(section_space)
        .ok_or_else(|| format!("unknown section space '{section_space}'"))?;
    let view = parse_opt_view(view_json)?;
    let dtos = session
        .find_limit_cycles_in_space(p0, p1, space, grid_samples, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dtos).map_err(|e| e.to_string())
}

pub fn inspect_limit_cycles_json(
    session: &mut Session,
    p0: [f64; 2],
    p1: [f64; 2],
    section_space: &str,
    grid_samples: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let space = p4_engine::SectionSpace::parse(section_space)
        .ok_or_else(|| format!("unknown section space '{section_space}'"))?;
    let view = parse_opt_view(view_json)?;
    let dto = session
        .inspect_limit_cycles(p0, p1, space, grid_samples, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&dto).map_err(|e| e.to_string())
}

pub fn compute_direction_field_json(
    session: &Session,
    density: usize,
    view_json: Option<&str>,
) -> Result<String, String> {
    let view = parse_opt_view(view_json)?;
    let arrows = session
        .compute_direction_field(density, view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&arrows).map_err(|e| e.to_string())
}

pub fn find_nearest_singularity_json(
    session: &Session,
    u: f64,
    v: f64,
    view_json: Option<&str>,
) -> Result<Option<usize>, String> {
    let view = parse_opt_view(view_json)?;
    Ok(session.find_nearest_singularity(u, v, view))
}

pub fn project_scene_json(session: &Session, view_json: &str) -> Result<String, String> {
    let view: ViewSettings = serde_json::from_str(view_json).map_err(|e| e.to_string())?;
    let res = session.project_scene(&view).map_err(|e| e.to_string())?;
    serde_json::to_string(&res).map_err(|e| e.to_string())
}

pub fn project_full_scene_json(session: &Session, view_json: &str) -> Result<String, String> {
    let view: ViewSettings = serde_json::from_str(view_json).map_err(|e| e.to_string())?;
    let snap = session
        .project_full_scene(&view)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&snap).map_err(|e| e.to_string())
}

fn parse_export_inputs(
    scene_json: &str,
    options_json: Option<&str>,
) -> Result<(p4_export::ExportScene, p4_export::ExportOptions), String> {
    let scene: p4_export::ExportScene =
        serde_json::from_str(scene_json).map_err(|e| e.to_string())?;
    let options: p4_export::ExportOptions = match options_json {
        Some(s) if !s.trim().is_empty() => serde_json::from_str(s).map_err(|e| e.to_string())?,
        _ => p4_export::ExportOptions::default(),
    };
    Ok((scene, options))
}

pub fn export_svg_json(scene_json: &str, options_json: Option<&str>) -> Result<String, String> {
    let (scene, options) = parse_export_inputs(scene_json, options_json)?;
    p4_export::render_svg(&scene, &options).map_err(|e| e.to_string())
}

pub fn export_pdf_json(scene_json: &str, options_json: Option<&str>) -> Result<Vec<u8>, String> {
    let (scene, options) = parse_export_inputs(scene_json, options_json)?;
    p4_export::render_pdf(&scene, &options).map_err(|e| e.to_string())
}

pub fn export_tikz_json(scene_json: &str, options_json: Option<&str>) -> Result<String, String> {
    let (scene, options) = parse_export_inputs(scene_json, options_json)?;
    p4_export::render_tikz(&scene, &options).map_err(|e| e.to_string())
}

pub fn export_png_json(scene_json: &str, options_json: Option<&str>) -> Result<Vec<u8>, String> {
    let (scene, options) = parse_export_inputs(scene_json, options_json)?;
    p4_export::render_png(&scene, &options).map_err(|e| e.to_string())
}
