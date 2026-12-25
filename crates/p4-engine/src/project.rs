//! Versioned JSON project schema matching legacy P4/P5 study settings.

use serde::{Deserialize, Serialize};

/// Current canonical JSON project format version.
pub const PROJECT_FORMAT_VERSION: u32 = 1;

/// Complete serializable P4 project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub vector_fields: Vec<VectorFieldSpec>,
    pub separating_curves: Vec<SeparatingCurveSpec>,
    pub vf_regions: Vec<RegionAssignment>,
    pub curve_regions: Vec<RegionAssignment>,
    pub study: StudySettings,
    pub integration: IntegrationSettings,
    pub view: ViewSettings,
    pub colors: ColorPalette,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format_version: PROJECT_FORMAT_VERSION,
            name: "Untitled".to_owned(),
            vector_fields: vec![VectorFieldSpec::default()],
            separating_curves: Vec::new(),
            vf_regions: Vec::new(),
            curve_regions: Vec::new(),
            study: StudySettings::default(),
            integration: IntegrationSettings::default(),
            view: ViewSettings::default(),
            colors: ColorPalette::default(),
        }
    }
}

/// One named parameter assignment (value is an expression supporting `sqrt`, `Pi`, `exp`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamSpec {
    pub label: String,
    pub value: String,
}

/// One polynomial vector field piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VectorFieldSpec {
    pub xdot: String,
    pub ydot: String,
    /// Optional explicit GCF expression (`"0"` or empty means auto-compute `gcd(P, Q)`).
    pub gcf: String,
    pub params: Vec<ParamSpec>,
}

impl Default for VectorFieldSpec {
    fn default() -> Self {
        Self {
            xdot: "x".to_owned(),
            ydot: "-y".to_owned(),
            gcf: "0".to_owned(),
            params: Vec::new(),
        }
    }
}

/// One algebraic separating curve `expr = 0`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeparatingCurveSpec {
    pub expr: String,
    #[serde(default = "default_curve_points")]
    pub num_points: usize,
}

fn default_curve_points() -> usize {
    400
}

/// Region sign assignment mapping a sign vector `signs[k] ∈ {-1, +1}` to an index.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionAssignment {
    pub index: usize,
    pub signs: Vec<i8>,
}

/// Study mode matching legacy `typeofstudy` / `all_crit_points`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyMode {
    All,
    FiniteOnly,
    InfiniteOnly,
    OnePoint,
}

/// Symbolic/numeric study configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StudySettings {
    pub mode: StudyMode,
    pub numeric: bool,
    pub precision: usize,
    pub precision0: usize,
    pub epsilon: f64,
    pub test_sep: bool,
    pub taylor_level: usize,
    pub numeric_level: usize,
    pub max_level: usize,
    pub weakness_level: usize,
    pub p: usize,
    pub q: usize,
    pub x0: f64,
    pub y0: f64,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

impl Default for StudySettings {
    fn default() -> Self {
        Self {
            mode: StudyMode::All,
            numeric: true,
            precision: 8,
            precision0: 0,
            epsilon: 0.01,
            test_sep: false,
            taylor_level: 10,
            numeric_level: 10,
            max_level: 10,
            weakness_level: 5,
            p: 1,
            q: 1,
            x0: 0.0,
            y0: 0.0,
            x_min: -5.0,
            x_max: 5.0,
            y_min: -5.0,
            y_max: 5.0,
        }
    }
}

/// RK7(8) integration settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegrationSettings {
    pub h_min: f64,
    pub h_max: f64,
    pub step_size: f64,
    pub tolerance: f64,
    pub max_points: usize,
    pub branch_h_min: f64,
    pub use_original_vf: bool,
}

impl Default for IntegrationSettings {
    fn default() -> Self {
        Self {
            h_min: 1e-6,
            h_max: 0.1,
            step_size: 0.01,
            tolerance: 1e-8,
            max_points: 2000,
            branch_h_min: 1e-3,
            use_original_vf: true,
        }
    }
}

/// View projection mode for the interactive plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    Disc,
    Plane,
    U1,
    U2,
    V1,
    V2,
}

/// View settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewSettings {
    pub kind: ViewKind,
    pub projection: f64,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            kind: ViewKind::Disc,
            projection: -1.0,
            x_min: -5.0,
            x_max: 5.0,
            y_min: -5.0,
            y_max: 5.0,
        }
    }
}

/// Colour palette echoing legacy `src-gui/p4/color.cpp`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorPalette {
    pub background: String,
    pub foreground: String,
    pub orbit: String,
    pub sep_stable: String,
    pub sep_unstable: String,
    pub sep_center_stable: String,
    pub sep_center_unstable: String,
    pub gcf: String,
    pub separating_curve: String,
    pub arbitrary_curve: String,
    pub isocline: String,
    pub limit_cycle_stable: String,
    pub limit_cycle_unstable: String,
    pub saddle: String,
    pub node_stable: String,
    pub node_unstable: String,
    pub focus_stable: String,
    pub focus_unstable: String,
    pub center: String,
    pub semi_elementary: String,
    pub non_elementary: String,
    #[serde(default = "default_filippov_sliding")]
    pub filippov_sliding: String,
    #[serde(default = "default_filippov_escaping")]
    pub filippov_escaping: String,
    #[serde(default = "default_pseudo_equilibrium")]
    pub pseudo_equilibrium: String,
    #[serde(default = "default_fold_point")]
    pub fold_point: String,
}

fn default_filippov_sliding() -> String {
    "#d97706".to_owned()
}
fn default_filippov_escaping() -> String {
    "#be185d".to_owned()
}
fn default_pseudo_equilibrium() -> String {
    "#059669".to_owned()
}
fn default_fold_point() -> String {
    "#ea580c".to_owned()
}

impl Default for ColorPalette {
    fn default() -> Self {
        Self {
            background: "#ffffff".to_owned(),
            foreground: "#111827".to_owned(),
            orbit: "#1d4ed8".to_owned(),
            sep_stable: "#2563eb".to_owned(),
            sep_unstable: "#dc2626".to_owned(),
            sep_center_stable: "#0891b2".to_owned(),
            sep_center_unstable: "#ea580c".to_owned(),
            gcf: "#7c3aed".to_owned(),
            separating_curve: "#0f766e".to_owned(),
            arbitrary_curve: "#9333ea".to_owned(),
            isocline: "#65a30d".to_owned(),
            limit_cycle_stable: "#15803d".to_owned(),
            limit_cycle_unstable: "#b91c1c".to_owned(),
            saddle: "#dc2626".to_owned(),
            node_stable: "#2563eb".to_owned(),
            node_unstable: "#ea580c".to_owned(),
            focus_stable: "#0d9488".to_owned(),
            focus_unstable: "#d97706".to_owned(),
            center: "#7c3aed".to_owned(),
            semi_elementary: "#0f172a".to_owned(),
            non_elementary: "#be123c".to_owned(),
            filippov_sliding: default_filippov_sliding(),
            filippov_escaping: default_filippov_escaping(),
            pseudo_equilibrium: default_pseudo_equilibrium(),
            fold_point: default_fold_point(),
        }
    }
}
