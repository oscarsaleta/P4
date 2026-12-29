//! WebAssembly (`wasm-bindgen`) bindings over `p4-engine`.
//!
//! Note: This crate intentionally does **not** inherit the workspace
//! `unsafe_code = "forbid"` lint because `#[wasm_bindgen]` macro expansion
//! emits `unsafe` glue. There is zero hand-written `unsafe` in this crate.

pub mod shim;

use std::cell::Cell;

use wasm_bindgen::prelude::*;

fn to_js_err(err: String) -> JsValue {
    JsValue::from_str(&err)
}

/// Initialize the panic hook for readable browser console stack traces.
#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}

/// Return the P4 workspace/WASM crate version string.
#[wasm_bindgen]
pub fn version() -> String {
    shim::version()
}

/// Parse, validate, and normalize a P4 JSON project string.
#[wasm_bindgen]
pub fn parse_project(json: &str) -> Result<String, JsValue> {
    shim::parse_project_json(json).map_err(to_js_err)
}

/// Import a legacy P4 or P5 `.inp` file into a normalized JSON project string.
#[wasm_bindgen]
pub fn import_inp(text: &str) -> Result<String, JsValue> {
    shim::import_inp_json(text).map_err(to_js_err)
}

/// Return the built-in canonical example projects as a JSON array string.
#[wasm_bindgen]
pub fn builtin_examples() -> Result<String, JsValue> {
    shim::builtin_examples_json().map_err(to_js_err)
}

/// Export an immutable scene graph JSON snapshot to SVG.
#[wasm_bindgen]
pub fn export_svg(scene_json: &str, options_json: Option<String>) -> Result<String, JsValue> {
    shim::export_svg_json(scene_json, options_json.as_deref()).map_err(to_js_err)
}

/// Export an immutable scene graph JSON snapshot to vector PDF 1.4 bytes.
#[wasm_bindgen]
pub fn export_pdf(scene_json: &str, options_json: Option<String>) -> Result<Vec<u8>, JsValue> {
    shim::export_pdf_json(scene_json, options_json.as_deref()).map_err(to_js_err)
}

/// Export an immutable scene graph JSON snapshot to standalone TikZ/LaTeX.
#[wasm_bindgen]
pub fn export_tikz(scene_json: &str, options_json: Option<String>) -> Result<String, JsValue> {
    shim::export_tikz_json(scene_json, options_json.as_deref()).map_err(to_js_err)
}

/// Export an immutable scene graph JSON snapshot to HiDPI PNG bytes.
#[wasm_bindgen]
pub fn export_png(scene_json: &str, options_json: Option<String>) -> Result<Vec<u8>, JsValue> {
    shim::export_png_json(scene_json, options_json.as_deref()).map_err(to_js_err)
}

/// Stateful interactive study session exposed to JavaScript / Web Workers.
#[wasm_bindgen]
pub struct Session {
    inner: p4_engine::Session,
}

#[wasm_bindgen]
impl Session {
    /// Construct a new session from a JSON `Project`.
    #[wasm_bindgen(constructor)]
    pub fn new(project_json: &str) -> Result<Session, JsValue> {
        let inner = shim::session_from_json(project_json).map_err(to_js_err)?;
        Ok(Self { inner })
    }

    /// Run the qualitative study.
    ///
    /// If `progress_cb` is provided, it is invoked with `(fraction: number, message: string)`.
    /// Returning `false` from `progress_cb` cooperatively cancels the study.
    pub fn study(&mut self, progress_cb: Option<js_sys::Function>) -> Result<String, JsValue> {
        let cancelled = Cell::new(false);
        let mut on_progress = |frac: f64, msg: &str| {
            if let Some(ref cb) = progress_cb {
                if let Ok(ret) = cb.call2(
                    &JsValue::NULL,
                    &JsValue::from_f64(frac),
                    &JsValue::from_str(msg),
                ) {
                    if ret.as_bool() == Some(false) {
                        cancelled.set(true);
                    }
                }
            }
        };
        let is_cancelled = || cancelled.get();
        shim::study_json(&mut self.inner, &mut on_progress, &is_cancelled).map_err(to_js_err)
    }

    /// Update RK7(8) integration parameters live without re-running the study.
    pub fn set_integration(&mut self, integration_json: &str) -> Result<(), JsValue> {
        shim::set_integration_json(&mut self.inner, integration_json).map_err(to_js_err)
    }

    pub fn undo_orbit(&mut self) {
        self.inner.undo_orbit();
    }

    pub fn clear_orbits(&mut self) {
        self.inner.clear_orbits();
    }

    pub fn clear_separatrices(&mut self) {
        self.inner.clear_separatrices();
    }

    pub fn undo_arbitrary_curve(&mut self) {
        self.inner.undo_arbitrary_curve();
    }

    pub fn clear_arbitrary_curves(&mut self) {
        self.inner.clear_arbitrary_curves();
    }

    pub fn undo_isocline(&mut self) {
        self.inner.undo_isocline();
    }

    pub fn clear_isoclines(&mut self) {
        self.inner.clear_isoclines();
    }

    pub fn undo_limit_cycle(&mut self) {
        self.inner.undo_limit_cycle();
    }

    pub fn clear_limit_cycles(&mut self) {
        self.inner.clear_limit_cycles();
    }

    /// Integrate an orbit from Cartesian `(x, y)` in direction `dir` (`+1` or `-1`).
    pub fn integrate_orbit(
        &mut self,
        x: f64,
        y: f64,
        dir: i8,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::integrate_orbit_json(&mut self.inner, x, y, dir, view_json.as_deref())
            .map_err(to_js_err)
    }

    /// Continue integrating the most recent orbit from its terminal point.
    pub fn continue_last_orbit(
        &mut self,
        dir: Option<i8>,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::continue_last_orbit_json(&mut self.inner, dir, view_json.as_deref())
            .map_err(to_js_err)
    }

    /// Compute and project all separatrices for all non-virtual studied singularities.
    pub fn plot_all_separatrices(&mut self, view_json: Option<String>) -> Result<String, JsValue> {
        shim::plot_all_separatrices_json(&mut self.inner, view_json.as_deref()).map_err(to_js_err)
    }

    /// Generate a balanced phase portrait (separatrices + saddle connections + global orbits).
    pub fn auto_portrait(
        &mut self,
        density: Option<f64>,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::auto_portrait_json(&mut self.inner, density, view_json.as_deref()).map_err(to_js_err)
    }

    /// Enumerate all integrable separatrix branches for `sing_index` with live status.
    pub fn list_singularity_branches(&self, sing_index: usize) -> Result<String, JsValue> {
        shim::list_singularity_branches_json(&self.inner, sing_index).map_err(to_js_err)
    }

    /// Integrate a single separatrix branch of `sing_index`, replacing any prior trace.
    pub fn plot_single_separatrix(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        epsilon_override: Option<f64>,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::plot_single_separatrix_json(
            &mut self.inner,
            sing_index,
            branch_index,
            epsilon_override,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Continue an already-plotted separatrix branch using the current integration settings.
    pub fn continue_separatrix_branch(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::continue_separatrix_branch_json(
            &mut self.inner,
            sing_index,
            branch_index,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Remove a single plotted separatrix branch for `sing_index`.
    pub fn remove_separatrix_branch(
        &mut self,
        sing_index: usize,
        branch_index: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::remove_separatrix_branch_json(
            &mut self.inner,
            sing_index,
            branch_index,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Compute and project separatrices for a single singularity index.
    pub fn plot_singularity_separatrices(
        &mut self,
        sing_index: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::plot_singularity_separatrices_json(&mut self.inner, sing_index, view_json.as_deref())
            .map_err(to_js_err)
    }

    /// Trace an arbitrary algebraic curve `expr = 0` inside `[x_min, x_max, y_min, y_max]`.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_arbitrary_curve(
        &mut self,
        expr: &str,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::compute_arbitrary_curve_json(
            &mut self.inner,
            expr,
            [x_min, x_max, y_min, y_max],
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Trace an isocline (`slope = Some(k)` for `Q - k*P = 0`, `None` for vertical `P = 0`).
    #[allow(clippy::too_many_arguments)]
    pub fn compute_isoclines(
        &mut self,
        vf_index: usize,
        slope: Option<f64>,
        x_min: f64,
        x_max: f64,
        y_min: f64,
        y_max: f64,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::compute_isoclines_json(
            &mut self.inner,
            vf_index,
            slope,
            [x_min, x_max, y_min, y_max],
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Search for limit cycles intersecting the transverse segment `[(x0, y0), (x1, y1)]`.
    #[allow(clippy::too_many_arguments)]
    pub fn find_limit_cycles(
        &mut self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        grid_samples: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::find_limit_cycles_json(
            &mut self.inner,
            [x0, y0],
            [x1, y1],
            grid_samples,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Search for limit cycles across a transverse segment defined in `section_space`
    /// (`"r2"`, `"disc"`, `"u1"`, `"u2"`, `"v1"`, or `"v2"`).
    #[allow(clippy::too_many_arguments)]
    pub fn find_limit_cycles_in_space(
        &mut self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        section_space: &str,
        grid_samples: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::find_limit_cycles_in_space_json(
            &mut self.inner,
            [x0, y0],
            [x1, y1],
            section_space,
            grid_samples,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Inspect a transverse Poincaré section, returning both located limit cycles
    /// (with periods) and sampled return-map displacement curves `g(s) = P(s) - s`.
    #[allow(clippy::too_many_arguments)]
    pub fn inspect_limit_cycles(
        &mut self,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        section_space: &str,
        grid_samples: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::inspect_limit_cycles_json(
            &mut self.inner,
            [x0, y0],
            [x1, y1],
            section_space,
            grid_samples,
            view_json.as_deref(),
        )
        .map_err(to_js_err)
    }

    /// Sample a normalized direction field (quiver) in view coordinates.
    pub fn compute_direction_field(
        &self,
        density: usize,
        view_json: Option<String>,
    ) -> Result<String, JsValue> {
        shim::compute_direction_field_json(&self.inner, density, view_json.as_deref())
            .map_err(to_js_err)
    }

    /// Return the index of the nearest studied singularity to view coordinates `(u, v)`.
    pub fn find_nearest_singularity(
        &self,
        u: f64,
        v: f64,
        view_json: Option<String>,
    ) -> Result<Option<usize>, JsValue> {
        shim::find_nearest_singularity_json(&self.inner, u, v, view_json.as_deref())
            .map_err(to_js_err)
    }

    /// Re-project the current study scene into a different view configuration JSON.
    pub fn project_scene(&self, view_json: &str) -> Result<String, JsValue> {
        shim::project_scene_json(&self.inner, view_json).map_err(to_js_err)
    }

    /// Re-project the complete scene (study + all plotted overlays) into `view_json`.
    pub fn project_full_scene(&self, view_json: &str) -> Result<String, JsValue> {
        shim::project_full_scene_json(&self.inner, view_json).map_err(to_js_err)
    }
}
