//! Core typed representations for singularity classification, charts,
//! study configuration, blow-up trajectories, and separatrices.

use p4_poly::{format_poly1_f64, format_poly2_f64, Poly1, Vf2};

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

impl SectorKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hyperbolic => "hyperbolic",
            Self::Elliptic => "elliptic",
            Self::Parabolic => "parabolic",
        }
    }

    pub const fn short_code(self) -> &'static str {
        match self {
            Self::Hyperbolic => "HYP",
            Self::Elliptic => "ELL",
            Self::Parabolic => "PAR",
        }
    }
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
    /// Retained for API/config compatibility. Extended logs and singularity
    /// details are always populated so the UI can switch Short/Extended views
    /// without re-running the study.
    pub save_all: bool,
}

impl Default for StudyConfig {
    fn default() -> Self {
        Self {
            numeric: true,
            precision: 8,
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

/// Extended analytical details captured during singularity classification.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SingularityDetails {
    /// Local Jacobian `[dP/dx, dP/dy, dQ/dx, dQ/dy]`.
    pub jacobian: Option<[f64; 4]>,
    /// Real eigenvalues `(lambda1, lambda2)` for saddles, nodes, and semi-elementary points.
    pub real_eigenvalues: Option<(f64, f64)>,
    /// Complex conjugate eigenvalues `(re, im)` with `im >= 0` for foci and weak foci.
    pub complex_eigenvalues: Option<(f64, f64)>,
    /// Eigenvectors `(v1, v2)` corresponding to `real_eigenvalues`.
    pub eigenvectors: Option<([f64; 2], [f64; 2])>,
    /// Translated vector field at the origin (populated when `(x0, y0) != (0, 0)`).
    pub translated_vf: Option<Vf2<f64>>,
    /// Diagonalized or weak-focus canonical vector field before 1000-normalization.
    pub diagonalized_vf: Option<Vf2<f64>>,
    /// Leading term `(m, a_m)` of the reduced flow `u' = a_m * u^m + ...` on the center manifold.
    pub center_leading_term: Option<(usize, f64)>,
    /// High-precision `MpFloat` scientific strings for Lyapunov constants (avoids `f64` underflow).
    pub lyapunov_constants_exact: Vec<(usize, String)>,
    /// Step-by-step Newton polygon and directional blow-up transcript.
    pub blowup_log: Vec<String>,
    /// Full counterclockwise blow-up trajectories (for infinite points whose plotted
    /// `trajectories` list is filtered to `z2 > 0`).
    pub full_blowup_trajectories: Option<Vec<BlowupTrajectory>>,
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
        details: Box<SingularityDetails>,
    },
    Node {
        x0: f64,
        y0: f64,
        stability: Stability,
        chart: ChartKind,
        eigenvalue_ratio: (f64, f64),
        details: Box<SingularityDetails>,
    },
    StrongFocus {
        x0: f64,
        y0: f64,
        stability: Stability,
        chart: ChartKind,
        details: Box<SingularityDetails>,
    },
    WeakFocus {
        x0: f64,
        y0: f64,
        kind: WeakFocusKind,
        center_reason: Option<CenterReason>,
        weakness_order: Option<usize>,
        lyapunov_constants: Vec<(usize, f64)>,
        chart: ChartKind,
        details: Box<SingularityDetails>,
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
        details: Box<SingularityDetails>,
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
        details: Box<SingularityDetails>,
    },
}

fn format_chart_vf(vf: &Vf2<f64>, chart: ChartKind) -> String {
    if chart == ChartKind::R2 {
        format!(
            "x' = {}, y' = {}",
            format_poly2_f64(&vf.p),
            format_poly2_f64(&vf.q)
        )
    } else {
        let p = format_poly2_f64(&vf.p)
            .replace('x', "z1")
            .replace('y', "z2");
        let q = format_poly2_f64(&vf.q)
            .replace('x', "z1")
            .replace('y', "z2");
        format!("z1' = {p}, z2' = {q}")
    }
}

fn format_scalar_compact(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let a = v.abs();
    if a == 0.0 {
        "0".to_owned()
    } else if (1e-4..1e6).contains(&a) {
        let rounded = (v * 1e6).round() / 1e6;
        format!("{rounded}")
    } else {
        format!("{v:.6e}")
    }
}

fn format_local_vf(vf: &Vf2<f64>) -> String {
    format!(
        "u' = {}, v' = {}",
        format_poly2_f64(&vf.p).replace('x', "u").replace('y', "v"),
        format_poly2_f64(&vf.q).replace('x', "u").replace('y', "v")
    )
}

fn is_blowup_unstable(stype: i8) -> bool {
    matches!(stype, 1 | 3 | 5 | 7 | 9 | 10 | 13 | 14)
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

    pub fn details(&self) -> &SingularityDetails {
        match self {
            Self::Saddle { details, .. }
            | Self::Node { details, .. }
            | Self::StrongFocus { details, .. }
            | Self::WeakFocus { details, .. }
            | Self::SemiElementary { details, .. }
            | Self::NonElementary { details, .. } => details,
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

    /// Format a compact summary line in the spirit of legacy `.res` logs.
    pub fn format_log_short(&self) -> String {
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
                details,
                ..
            } => {
                let mut s = format!("({x0:.6}, {y0:.6}) is a weak focus.\n");
                if !details.lyapunov_constants_exact.is_empty() {
                    for (ord, v) in &details.lyapunov_constants_exact {
                        s.push_str(&format!("  V({ord}) = {v}\n"));
                    }
                } else {
                    for (ord, v) in lyapunov_constants {
                        s.push_str(&format!("  V({ord}) = {v:e}\n"));
                    }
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
            Self::SemiElementary { x0, y0, stype1, .. } => {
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
            } => {
                if sectors.is_empty() {
                    format!(
                        "({x0:.6}, {y0:.6}) is non-elementary (index={pb_index}, sectors=0, trajectories={}).\n",
                        trajectories.len()
                    )
                } else {
                    let (mut h, mut e, mut p) = (0usize, 0usize, 0usize);
                    for sec in sectors {
                        match sec {
                            SectorKind::Hyperbolic => h += 1,
                            SectorKind::Elliptic => e += 1,
                            SectorKind::Parabolic => p += 1,
                        }
                    }
                    format!(
                        "({x0:.6}, {y0:.6}) is non-elementary (index={pb_index}, sectors={} [{h}H, {e}E, {p}P], trajectories={}).\n",
                        sectors.len(),
                        trajectories.len()
                    )
                }
            }
        }
    }

    /// Format a human-readable summary line in the spirit of legacy `.res` logs.
    pub fn format_log(&self) -> String {
        self.format_log_short()
    }

    /// Format an extended analytical description including Jacobian, eigenvalues,
    /// eigenvectors, normal forms, separatrix Taylor expansions, blow-up log,
    /// ordered sectors, and the counterclockwise ASCII sector diagram.
    pub fn format_log_extended(&self) -> String {
        let mut s = self.format_log_short();
        let details = self.details();
        let chart = self.chart();

        if let Some([a, b, c, d]) = details.jacobian {
            let delta = a * d - b * c;
            let rho = a + d;
            let sigma = rho * rho - 4.0 * delta;
            s.push_str(&format!(
                "  Jacobian = [[{}, {}], [{}, {}]]\n",
                format_scalar_compact(a),
                format_scalar_compact(b),
                format_scalar_compact(c),
                format_scalar_compact(d),
            ));
            s.push_str(&format!(
                "  Delta = {}, Rho = {}, Sigma = {}\n",
                format_scalar_compact(delta),
                format_scalar_compact(rho),
                format_scalar_compact(sigma),
            ));
        }

        match self {
            Self::Saddle {
                local_vf, branches, ..
            } => {
                if let Some((l1, l2)) = details.real_eigenvalues {
                    s.push_str(&format!(
                        "  Eigenvalues: {{{}, {}}}\n",
                        format_scalar_compact(l1),
                        format_scalar_compact(l2)
                    ));
                }
                if let Some((v1, v2)) = details.eigenvectors {
                    s.push_str(&format!(
                        "  Eigenvectors: {{[{}, {}], [{}, {}]}}\n",
                        format_scalar_compact(v1[0]),
                        format_scalar_compact(v1[1]),
                        format_scalar_compact(v2[0]),
                        format_scalar_compact(v2[1]),
                    ));
                }
                if let Some(ref tf) = details.translated_vf {
                    s.push_str(&format!(
                        "  Translated VF: {}\n",
                        format_chart_vf(tf, chart)
                    ));
                }
                if let Some(ref df) = details.diagonalized_vf {
                    s.push_str(&format!("  Diagonalized VF: {}\n", format_local_vf(df)));
                }
                s.push_str(&format!(
                    "  1000-normalized VF: {}\n",
                    format_local_vf(local_vf)
                ));
                for (i, br) in branches.iter().enumerate() {
                    let stab = if br.stype < 0 { "stable" } else { "unstable" };
                    let poly_str = format_poly1_f64(&br.series, "t");
                    let param = if i == 0 {
                        format!("[t, {poly_str}]")
                    } else {
                        format!("[{poly_str}, t]")
                    };
                    match br.validated {
                        Some(ok) => s.push_str(&format!(
                            "  Separatrix ({stab}): {param} (validated: {})\n",
                            if ok { "yes" } else { "no" }
                        )),
                        None => s.push_str(&format!("  Separatrix ({stab}): {param}\n")),
                    }
                }
            }
            Self::Node { .. } => {
                if let Some((l1, l2)) = details.real_eigenvalues {
                    if (l1 - l2).abs() <= 1e-10 * l1.abs().max(l2.abs()).max(1.0) {
                        s.push_str(&format!(
                            "  Eigenvalues: {{{}, {}}} (repeated)\n",
                            format_scalar_compact(l1),
                            format_scalar_compact(l2)
                        ));
                    } else {
                        s.push_str(&format!(
                            "  Eigenvalues: {{{}, {}}}\n",
                            format_scalar_compact(l1),
                            format_scalar_compact(l2)
                        ));
                    }
                }
                if let Some((v1, v2)) = details.eigenvectors {
                    s.push_str(&format!(
                        "  Eigenvectors: {{[{}, {}], [{}, {}]}}\n",
                        format_scalar_compact(v1[0]),
                        format_scalar_compact(v1[1]),
                        format_scalar_compact(v2[0]),
                        format_scalar_compact(v2[1]),
                    ));
                }
            }
            Self::StrongFocus { .. } => {
                if let Some((re, im)) = details.complex_eigenvalues {
                    s.push_str(&format!(
                        "  Eigenvalues: {} ± {}*i\n",
                        format_scalar_compact(re),
                        format_scalar_compact(im)
                    ));
                }
            }
            Self::WeakFocus { .. } => {
                if let Some((_, im)) = details.complex_eigenvalues {
                    s.push_str(&format!(
                        "  Eigenvalues: ± {}*i\n",
                        format_scalar_compact(im)
                    ));
                }
                if let Some(ref df) = details.diagonalized_vf {
                    s.push_str(&format!(
                        "  Canonical normal form: {}\n",
                        format_local_vf(df)
                    ));
                }
            }
            Self::SemiElementary {
                local_vf,
                stype1,
                stype2,
                center_sep,
                hyperbolic_sep,
                ..
            } => {
                if let Some((l1, l2)) = details.real_eigenvalues {
                    s.push_str(&format!(
                        "  Eigenvalues: {{{}, {}}}\n",
                        format_scalar_compact(l1),
                        format_scalar_compact(l2)
                    ));
                }
                if let Some((v1, v2)) = details.eigenvectors {
                    s.push_str(&format!(
                        "  Eigenvectors: {{[{}, {}], [{}, {}]}}\n",
                        format_scalar_compact(v1[0]),
                        format_scalar_compact(v1[1]),
                        format_scalar_compact(v2[0]),
                        format_scalar_compact(v2[1]),
                    ));
                }
                if let Some(ref tf) = details.translated_vf {
                    s.push_str(&format!(
                        "  Translated VF: {}\n",
                        format_chart_vf(tf, chart)
                    ));
                }
                if let Some(ref df) = details.diagonalized_vf {
                    s.push_str(&format!("  Diagonalized VF: {}\n", format_local_vf(df)));
                }
                s.push_str(&format!(
                    "  1000-normalized VF: {}\n",
                    format_local_vf(local_vf)
                ));
                if let Some((m, am)) = details.center_leading_term {
                    let mp1 = m + 1;
                    s.push_str(&format!(
                        "  Center manifold reduced flow: u' = {}*u^{m} + O(u^{mp1})\n",
                        format_scalar_compact(am)
                    ));
                }
                let center_label = match stype1 {
                    6 => "unstable center separatrix",
                    7 => "stable center separatrix",
                    _ => "center separatrix",
                };
                let hyp_label = match stype1 {
                    1 | 3 | 5 | 7 => "unstable separatrix",
                    _ => "stable separatrix",
                };
                if *stype2 != 0 {
                    s.push_str(&format!(
                        "  {center_label}: [t, {}]\n",
                        format_poly1_f64(center_sep, "t")
                    ));
                } else {
                    s.push_str(&format!(
                        "  {center_label}: [t, 0] (invariant line at infinity)\n"
                    ));
                }
                s.push_str(&format!(
                    "  {hyp_label}: [{}, t]\n",
                    format_poly1_f64(hyperbolic_sep, "t")
                ));
            }
            Self::NonElementary {
                trajectories,
                sectors,
                pb_index,
                ..
            } => {
                if !details.blowup_log.is_empty() {
                    s.push_str("  Blow-up log:\n");
                    for line in &details.blowup_log {
                        s.push_str("    ");
                        s.push_str(line);
                        s.push('\n');
                    }
                }
                let full_trajs = details
                    .full_blowup_trajectories
                    .as_deref()
                    .unwrap_or(trajectories);
                let computed_sectors;
                let active_sectors: &[SectorKind] = if sectors.len() == full_trajs.len() {
                    sectors
                } else {
                    computed_sectors = crate::blowup::classify_sectors_and_index(full_trajs).0;
                    &computed_sectors
                };

                if full_trajs.is_empty() {
                    s.push_str(&format!(
                        "  No isolated invariant separatrices (radial/star-like neighborhood); index = {pb_index}.\n"
                    ));
                } else {
                    s.push_str("\n  The invariant separatrices are (t > 0):\n");
                    let (mut h, mut e, mut p) = (0usize, 0usize, 0usize);
                    for (idx, traj) in full_trajs.iter().enumerate() {
                        let stab = if is_blowup_unstable(traj.stype) {
                            "unstable"
                        } else {
                            "stable"
                        };
                        let (px, py) = crate::blowup::blow_down_trajectory(traj, 16);
                        let half_tag = if chart != ChartKind::R2 {
                            match crate::blowup::trajectory_z2_sign(traj) {
                                1 => " (z2 > 0)",
                                -1 => " (z2 < 0)",
                                _ => " (z2 = 0)",
                            }
                        } else {
                            ""
                        };
                        s.push_str(&format!(
                            "  [{:02}]: [{}, {}] : {stab}{half_tag}\n",
                            idx + 1,
                            format_poly1_f64(&px, "t"),
                            format_poly1_f64(&py, "t"),
                        ));
                        let sec = active_sectors[idx];
                        match sec {
                            SectorKind::Hyperbolic => h += 1,
                            SectorKind::Elliptic => e += 1,
                            SectorKind::Parabolic => p += 1,
                        }
                        s.push_str(&format!("    -> {} sector\n", sec.label()));
                    }
                    s.push_str(&format!(
                        "  Sectors: {h} hyperbolic, {e} elliptic, {p} parabolic\n"
                    ));
                    s.push_str(&format!(
                        "  Poincaré–Bendixson index: 1 + ({e} - {h}) / 2 = {pb_index}\n"
                    ));

                    // Ported from v7.0.1:src-mpl/blowup.mpl:318-473 (`write_trajectors`),
                    // using the fixed `active_sectors` slice so wrap-around {13..16}
                    // elliptic sectors are labeled accurately.
                    let mut dl1 = String::new();
                    let mut dl2 = String::from(" ");
                    let mut dl3 = String::new();
                    let mut dl4 = String::new();
                    let mut dl5 = String::new();
                    for (idx, traj) in full_trajs.iter().enumerate() {
                        dl1.push_str("   |    ");
                        if is_blowup_unstable(traj.stype) {
                            dl2.push_str("  ^  ");
                        } else {
                            dl2.push_str("  v  ");
                        }
                        dl2.push_str(active_sectors[idx].short_code());
                        dl3.push_str("   |    ");
                        if matches!(traj.stype, 2 | 3 | 5 | 6 | 10 | 12 | 13) {
                            dl4.push_str("-<-*");
                        } else if matches!(traj.stype, 1 | 4 | 7 | 8 | 9 | 11 | 15) {
                            dl4.push_str("->-*");
                        } else {
                            dl4.push_str("****");
                        }
                        if matches!(traj.stype, 1 | 4 | 7 | 8 | 10 | 12 | 16) {
                            dl4.push_str("-<- ");
                        } else if matches!(traj.stype, 2 | 3 | 5 | 6 | 9 | 11 | 14) {
                            dl4.push_str("->- ");
                        } else {
                            dl4.push_str("*** ");
                        }
                        dl5.push_str(&format!("  {:02}    ", idx + 1));
                    }
                    s.push_str("  Sector representation (counterclockwise):\n");
                    s.push_str(&format!("  {dl1}\n  {dl2}\n  {dl3}\n  {dl4}\n  {dl5}\n"));
                }
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::StudyConfig;

    #[test]
    fn default_precision_is_8_and_working_digits_auto_scales() {
        let cfg = StudyConfig::default();
        assert_eq!(cfg.precision, 8);
        assert_eq!(cfg.precision0, 0);
        assert!((cfg.tol_f64() - 1e-8).abs() < 1e-23);
        assert_eq!(cfg.working_digits(), 40);

        let override_cfg = StudyConfig {
            precision0: 80,
            ..cfg
        };
        assert_eq!(override_cfg.working_digits(), 80);
    }
}
