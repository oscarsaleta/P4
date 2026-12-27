//! Core typed representations for singularity classification, charts,
//! study configuration, blow-up trajectories, and separatrices.

use p4_poly::{Poly1, Vf2};

/// Chart coordinate system matching legacy P4 chart IDs (`0..=4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChartKind {
    R2,
    U1,
    U2,
    V1,
    V2,
}

impl ChartKind {
    pub const fn to_legacy_id(self) -> u8 {
        match self {
            Self::R2 => 0,
            Self::U1 => 1,
            Self::U2 => 2,
            Self::V1 => 3,
            Self::V2 => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::R2 => "R2",
            Self::U1 => "U1",
            Self::U2 => "U2",
            Self::V1 => "V1",
            Self::V2 => "V2",
        }
    }
}

/// Stability classification for nodes and strong foci.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stability {
    Stable,
    Unstable,
}

impl Stability {
    pub const fn to_legacy_sign(self) -> i8 {
        match self {
            Self::Stable => -1,
            Self::Unstable => 1,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Unstable => "unstable",
        }
    }
}

/// Classification of a singularity with purely imaginary eigenvalues.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WeakFocusKind {
    Stable,
    Unstable,
    Center,
    Undetermined,
}

impl WeakFocusKind {
    pub const fn to_legacy_stype(self) -> i8 {
        match self {
            Self::Stable => -1,
            Self::Unstable => 1,
            Self::Center => 4,
            Self::Undetermined => 0,
        }
    }
}

/// Reason a weak focus is proven to be a center.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CenterReason {
    Hamiltonian,
    QuadraticBautin,
    LinearPlusCubic,
}

/// Sector type around a desingularized degenerate singularity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SectorKind {
    Hyperbolic,
    Elliptic,
    Parabolic,
}

/// Study configuration mirroring legacy P4 parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct StudyConfig {
    pub numeric: bool,
    pub precision: usize,
    pub precision0: usize,
    pub epsilon: f64,
    pub test_sep: bool,
    pub taylor_level: usize,
    pub numeric_level: usize,
    pub max_level: usize,
    pub weakness_level: usize,
    pub p_weight: usize,
    pub q_weight: usize,
    pub save_all: bool,
}

impl Default for StudyConfig {
    fn default() -> Self {
        Self {
            numeric: true,
            precision: 15,
            precision0: 0,
            epsilon: 0.01,
            test_sep: false,
            taylor_level: 10,
            numeric_level: 10,
            max_level: 10,
            weakness_level: 5,
            p_weight: 1,
            q_weight: 1,
            save_all: false,
        }
    }
}

impl StudyConfig {
    /// Working decimal digits for `MpFloat` evaluation, ensuring at least `2 * precision + 20`.
    pub fn working_digits(&self) -> usize {
        self.precision0.max(2 * self.precision + 20).max(40)
    }

    /// Tolerance `10^(-precision)` as `f64`.
    pub fn tol_f64(&self) -> f64 {
        10.0_f64.powi(-(self.precision as i32))
    }
}

/// One invariant separatrix branch (for saddles).
#[derive(Clone, Debug, PartialEq)]
pub struct SeparatrixBranch {
    /// Taylor series `y = S(t)` (or `x = S(t)` when swapped).
    pub series: Poly1<f64>,
    /// Legacy orientation sign: `-1` stable, `+1` unstable.
    pub stype: i8,
    /// Optional validation outcome from `separatrice::validate_separatrix`.
    pub validated: Option<bool>,
}

/// Single quasi-homogeneous blow-up chart step (matches legacy `blow_up_steps`).
#[derive(Clone, Debug, PartialEq)]
pub struct BlowupStep {
    pub x0: f64,
    pub y0: f64,
    pub c1: f64,
    pub c2: f64,
    pub d1: i32,
    pub d2: i32,
    pub d3: i32,
    pub d4: i32,
    pub d: i32,
}

/// One desingularized trajectory/separatrix produced by blow-up (legacy `typ = 6`).
#[derive(Clone, Debug, PartialEq)]
pub struct BlowupTrajectory {
    /// Transformation chain from deepest chart back to the original singularity.
    pub steps: Vec<BlowupStep>,
    /// Point on the exceptional divisor in the final chart.
    pub point: (f64, f64),
    /// Linear transformation matrix `[a11, a12, a21, a22]`.
    pub matrix: [f64; 4],
    /// Local normalized vector field in the final chart.
    pub local_vf: Vf2<f64>,
    /// Separatrix Taylor expansion in the final chart.
    pub sep: Poly1<f64>,
    /// Legacy blow-up sector/separatrix type `1..=16`.
    pub stype: i8,
}

/// Typed classification of a finite or infinite planar singularity.
#[derive(Clone, Debug, PartialEq)]
pub enum Singularity {
    Saddle {
        x0: f64,
        y0: f64,
        /// Linear transformation matrix `[a, b, c, d]` mapping local coords to original.
        matrix: [f64; 4],
        local_vf: Vf2<f64>,
        branches: Vec<SeparatrixBranch>,
        epsilon: f64,
        chart: ChartKind,
        eigenvalue_ratio: (f64, f64),
    },
    Node {
        x0: f64,
        y0: f64,
        stability: Stability,
        chart: ChartKind,
        eigenvalue_ratio: (f64, f64),
    },
    StrongFocus {
        x0: f64,
        y0: f64,
        stability: Stability,
        chart: ChartKind,
    },
    WeakFocus {
        x0: f64,
        y0: f64,
        kind: WeakFocusKind,
        center_reason: Option<CenterReason>,
        weakness_order: Option<usize>,
        lyapunov_constants: Vec<(usize, f64)>,
        chart: ChartKind,
    },
    SemiElementary {
        x0: f64,
        y0: f64,
        matrix: [f64; 4],
        local_vf: Vf2<f64>,
        /// Center manifold type `1..=8` (matches `center_manifold` in `type.mpl`).
        stype1: i8,
        /// `1` when both branches exist (`0` for single-branch infinite semi-elementary).
        stype2: i8,
        center_sep: Poly1<f64>,
        hyperbolic_sep: Poly1<f64>,
        epsilon: f64,
        chart: ChartKind,
    },
    NonElementary {
        x0: f64,
        y0: f64,
        epsilon: f64,
        trajectories: Vec<BlowupTrajectory>,
        sectors: Vec<SectorKind>,
        /// Poincaré–Bendixson index `1 + (e - h) / 2`.
        pb_index: i32,
        chart: ChartKind,
    },
}

impl Singularity {
    pub fn position(&self) -> (f64, f64) {
        match self {
            Self::Saddle { x0, y0, .. }
            | Self::Node { x0, y0, .. }
            | Self::StrongFocus { x0, y0, .. }
            | Self::WeakFocus { x0, y0, .. }
            | Self::SemiElementary { x0, y0, .. }
            | Self::NonElementary { x0, y0, .. } => (*x0, *y0),
        }
    }

    pub fn chart(&self) -> ChartKind {
        match self {
            Self::Saddle { chart, .. }
            | Self::Node { chart, .. }
            | Self::StrongFocus { chart, .. }
            | Self::WeakFocus { chart, .. }
            | Self::SemiElementary { chart, .. }
            | Self::NonElementary { chart, .. } => *chart,
        }
    }

    /// Poincaré–Hopf index of this isolated singularity.
    pub fn poincare_index(&self) -> i32 {
        match self {
            Self::Saddle { .. } => -1,
            Self::Node { .. } | Self::StrongFocus { .. } | Self::WeakFocus { .. } => 1,
            Self::SemiElementary { stype1, .. } => match stype1 {
                1..=4 => 0,
                5 | 8 => 1,
                6 | 7 => -1,
                _ => 0,
            },
            Self::NonElementary { pb_index, .. } => *pb_index,
        }
    }

    /// Format a human-readable summary line in the spirit of legacy `.res` logs.
    pub fn format_log(&self) -> String {
        match self {
            Self::Saddle {
                x0,
                y0,
                eigenvalue_ratio,
                ..
            } => format!(
                "({x0:.6}, {y0:.6}) is a saddle point. Eigenvalue ratio: {:.4}:{:.4}\n",
                eigenvalue_ratio.0, eigenvalue_ratio.1
            ),
            Self::Node {
                x0,
                y0,
                stability,
                eigenvalue_ratio,
                ..
            } => format!(
                "({x0:.6}, {y0:.6}) is a {} node. Eigenvalue ratio: {:.4}:{:.4}\n",
                stability.label(),
                eigenvalue_ratio.0,
                eigenvalue_ratio.1
            ),
            Self::StrongFocus {
                x0, y0, stability, ..
            } => format!(
                "({x0:.6}, {y0:.6}) is a strong {} focus.\n",
                stability.label()
            ),
            Self::WeakFocus {
                x0,
                y0,
                kind,
                center_reason,
                weakness_order,
                lyapunov_constants,
                ..
            } => {
                let mut s = format!("({x0:.6}, {y0:.6}) is a weak focus.\n");
                for (ord, v) in lyapunov_constants {
                    s.push_str(&format!("  V({ord}) = {v:e}\n"));
                }
                match kind {
                    WeakFocusKind::Center => {
                        s.push_str(&format!("  Center ({center_reason:?}).\n"));
                    }
                    WeakFocusKind::Stable => {
                        s.push_str(&format!(
                            "  Weakly stable focus (order {:?}).\n",
                            weakness_order
                        ));
                    }
                    WeakFocusKind::Unstable => {
                        s.push_str(&format!(
                            "  Weakly unstable focus (order {:?}).\n",
                            weakness_order
                        ));
                    }
                    WeakFocusKind::Undetermined => {
                        s.push_str("  Weakness undetermined at configured level.\n");
                    }
                }
                s
            }
            Self::SemiElementary {
                x0, y0, stype1, ..
            } => {
                let label = match stype1 {
                    1..=4 => "saddle-node",
                    5 => "unstable node",
                    6 | 7 => "saddle",
                    _ => "stable node",
                };
                format!("({x0:.6}, {y0:.6}) is semi-elementary ({label}, stype={stype1}).\n")
            }
            Self::NonElementary {
                x0,
                y0,
                pb_index,
                sectors,
                trajectories,
                ..
            } => format!(
                "({x0:.6}, {y0:.6}) is non-elementary (index={pb_index}, sectors={}, trajectories={}).\n",
                sectors.len(),
                trajectories.len()
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StudyConfig;

    #[test]
    fn default_precision_is_15_and_working_digits_auto_scales() {
        let cfg = StudyConfig::default();
        assert_eq!(cfg.precision, 15);
        assert_eq!(cfg.precision0, 0);
        assert!((cfg.tol_f64() - 1e-15).abs() < 1e-30);
        assert_eq!(cfg.working_digits(), 50);

        let override_cfg = StudyConfig {
            precision0: 80,
            ..cfg
        };
        assert_eq!(override_cfg.working_digits(), 80);
    }
}
