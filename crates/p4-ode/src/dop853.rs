//! Dormand–Prince 8(5,3) (DOP853) adaptive ODE integrator with FSAL stage reuse
//! and 7th-order continuous dense output (Hairer–Nørsett–Wanner, 1993).
//!
//! Coefficients transcribed from Hairer–Nørsett–Wanner `dop853.f` via SciPy's
//! `scipy/integrate/_ivp/dop853_coefficients.py` (BSD-3-Clause).
//!
//! Enforces explicit retry caps (`MAX_RK_RETRIES = 64`) and `is_finite()` guards on
//! every stage, state update, and error norm so `NaN`/`Inf` RHS values cleanly return
//! `Err(OdeError::NonFinite)`.

#![allow(clippy::excessive_precision)]

use crate::OdeError;

const MAX_RK_RETRIES: usize = 64;
const SAFETY: f64 = 0.9;
const MIN_FACTOR: f64 = 0.2;
const MAX_FACTOR: f64 = 6.0;

// Stage matrix rows A[1..12] (main 12-stage step; row 12 is B).
const A_MAIN: [[f64; 12]; 12] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [
        5.26001519587677318785587544488e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        1.97250569845378994544595329183e-2,
        5.91751709536136983633785987549e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        2.95875854768068491816892993775e-2,
        0.0,
        8.87627564304205475450678981324e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        2.41365134159266685502369798665e-1,
        0.0,
        -8.84549479328286085344864962717e-1,
        9.24834003261792003115737966543e-1,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        3.7037037037037037037037037037e-2,
        0.0,
        0.0,
        1.70828608729473871279604482173e-1,
        1.25467687566822425016691814123e-1,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        3.7109375e-2,
        0.0,
        0.0,
        1.70252211019544039314978060272e-1,
        6.02165389804559606850219397283e-2,
        -1.7578125e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        3.70920001185047927108779319836e-2,
        0.0,
        0.0,
        1.70383925712239993810214054705e-1,
        1.07262030446373284651809199168e-1,
        -1.53194377486244017527936158236e-2,
        8.27378916381402288758473766002e-3,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        6.24110958716075717114429577812e-1,
        0.0,
        0.0,
        -3.36089262944694129406857109825,
        -8.68219346841726006818189891453e-1,
        2.75920996994467083049415600797e1,
        2.01540675504778934086186788979e1,
        -4.34898841810699588477366255144e1,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        4.77662536438264365890433908527e-1,
        0.0,
        0.0,
        -2.48811461997166764192642586468,
        -5.90290826836842996371446475743e-1,
        2.12300514481811942347288949897e1,
        1.52792336328824235832596922938e1,
        -3.32882109689848629194453265587e1,
        -2.03312017085086261358222928593e-2,
        0.0,
        0.0,
        0.0,
    ],
    [
        -9.3714243008598732571704021658e-1,
        0.0,
        0.0,
        5.18637242884406370830023853209,
        1.09143734899672957818500254654,
        -8.14978701074692612513997267357,
        -1.85200656599969598641566180701e1,
        2.27394870993505042818970056734e1,
        2.49360555267965238987089396762,
        -3.0467644718982195003823669022,
        0.0,
        0.0,
    ],
    [
        2.27331014751653820792359768449,
        0.0,
        0.0,
        -1.05344954667372501984066689879e1,
        -2.00087205822486249909675718444,
        -1.79589318631187989172765950534e1,
        2.79488845294199600508499808837e1,
        -2.85899827713502369474065508674,
        -8.87285693353062954433549289258,
        1.23605671757943030647266201528e1,
        6.43392746015763530355970484046e-1,
        0.0,
    ],
];

// Solution weights B = A[12, 0..12].
const B: [f64; 12] = [
    5.42937341165687622380535766363e-2,
    0.0,
    0.0,
    0.0,
    0.0,
    4.45031289275240888144113950566,
    1.89151789931450038304281599044,
    -5.8012039600105847814672114227,
    3.1116436695781989440891606237e-1,
    -1.52160949662516078556178806805e-1,
    2.01365400804030348374776537501e-1,
    4.47106157277725905176885569043e-2,
];

// Extra stage rows A[13..16] for 7th-order continuous dense output.
const A_EXTRA: [[f64; 15]; 3] = [
    [
        5.61675022830479523392909219681e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        2.53500210216624811088794765333e-1,
        -2.46239037470802489917441475441e-1,
        -1.24191423263816360469010140626e-1,
        1.5329179827876569731206322685e-1,
        8.20105229563468988491666602057e-3,
        7.56789766054569976138603589584e-3,
        -8.298e-3,
        0.0,
        0.0,
    ],
    [
        3.18346481635021405060768473261e-2,
        0.0,
        0.0,
        0.0,
        0.0,
        2.83009096723667755288322961402e-2,
        5.35419883074385676223797384372e-2,
        -5.49237485713909884646569340306e-2,
        0.0,
        0.0,
        -1.08347328697249322858509316994e-4,
        3.82571090835658412954920192323e-4,
        -3.40465008687404560802977114492e-4,
        1.41312443674632500278074618366e-1,
        0.0,
    ],
    [
        -4.28896301583791923408573538692e-1,
        0.0,
        0.0,
        0.0,
        0.0,
        -4.69762141536116384314449447206,
        7.68342119606259904184240953878,
        4.06898981839711007970213554331,
        3.56727187455281109270669543021e-1,
        0.0,
        0.0,
        0.0,
        -1.39902416515901462129418009734e-3,
        2.9475147891527723389556272149,
        -9.15095847217987001081870187138,
    ],
];

// Embedded 3rd-order and 5th-order error estimator weights (over stages 0..13).
const E3: [f64; 13] = [
    -0.18980075407240762,
    0.0,
    0.0,
    0.0,
    0.0,
    4.450312892752409,
    1.8915178993145003,
    -5.801203960010585,
    -0.4226823213237919,
    -0.1521609496625161,
    0.20136540080403034,
    0.02265179219836082,
    0.0,
];
const E5: [f64; 13] = [
    0.1312004499419488073250102996e-1,
    0.0,
    0.0,
    0.0,
    0.0,
    -0.1225156446376204440720569753e+1,
    -0.4957589496572501915214079952,
    0.1664377182454986536961530415e+1,
    -0.3503288487499736816886487290,
    0.3341791187130174790297318841,
    0.8192320648511571246570742613e-1,
    -0.2235530786388629525884427845e-1,
    0.0,
];

// Dense-output polynomial matrix D[0..4] (over stages 0..16).
const D: [[f64; 16]; 4] = [
    [
        -0.84289382761090128651353491142e+1,
        0.0,
        0.0,
        0.0,
        0.0,
        0.56671495351937776962531783590,
        -0.30689499459498916912797304727e+1,
        0.23846676565120698287728149680e+1,
        0.21170345824450282767155149946e+1,
        -0.87139158377797299206789907490,
        0.22404374302607882758541771650e+1,
        0.63157877876946881815570249290,
        -0.88990336451333310820698117400e-1,
        0.18148505520854727256656404962e+2,
        -0.91946323924783554000451984436e+1,
        -0.44360363875948939664310572000e+1,
    ],
    [
        0.10427508642579134603413151009e+2,
        0.0,
        0.0,
        0.0,
        0.0,
        0.24228349177525818288430175319e+3,
        0.16520045171727028198505394887e+3,
        -0.37454675472269020279518312152e+3,
        -0.22113666853125306036270938578e+2,
        0.77334326684722638389603898808e+1,
        -0.30674084731089398182061213626e+2,
        -0.93321305264302278729567221706e+1,
        0.15697238121770843886131091075e+2,
        -0.31139403219565177677282850411e+2,
        -0.93529243588444783865713862664e+1,
        0.35816841486394083752465898540e+2,
    ],
    [
        0.19985053242002433820987653617e+2,
        0.0,
        0.0,
        0.0,
        0.0,
        -0.38703730874935176555105901742e+3,
        -0.18917813819516756882830838328e+3,
        0.52780815920542364900561016686e+3,
        -0.11573902539959630126141871134e+2,
        0.68812326946963000169666922661e+1,
        -0.10006050966910838403183860980e+1,
        0.77771377980534432092869265740,
        -0.27782057523535084065932004339e+1,
        -0.60196695231264120758267380846e+2,
        0.84320405506677161018159903784e+2,
        0.11992291136182789328035130030e+2,
    ],
    [
        -0.25693933462703749003312586129e+2,
        0.0,
        0.0,
        0.0,
        0.0,
        -0.15418974869023643374053993627e+3,
        -0.23152937917604549567536039109e+3,
        0.35763911791061412378285349910e+3,
        0.93405324183624310003907691704e+2,
        -0.37458323136451633156875139351e+2,
        0.10409964950896230045147246184e+3,
        0.29840293426660503123344363579e+2,
        -0.43533456590011143754432175058e+2,
        0.96324553959188282948394950600e+2,
        -0.39177261675615439165231486172e+2,
        -0.14972683625798562581422125276e+3,
    ],
];

/// Metadata for a single accepted DOP853 step (used to construct dense output).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dop853Step {
    pub h_taken: f64,
    pub y0: [f64; 2],
    pub y1: [f64; 2],
    pub f0: [f64; 2],
    pub f1: [f64; 2],
}

/// Continuous interpolant over a single accepted step `t ∈ [t0, t0 + h_taken]`,
/// parameterized by `theta = (t - t0) / h_taken ∈ [0, 1]`.
///
/// Supports both 4th-order cubic Hermite (0 extra RHS calls) and DOP853's
/// 7th-order continuous polynomial (3 extra RHS calls).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DenseOutput {
    pub h_taken: f64,
    pub y0: [f64; 2],
    pub y1: [f64; 2],
    rcont: [[f64; 2]; 8],
    order7: bool,
}

impl DenseOutput {
    /// Build a 4th-order cubic Hermite interpolant with zero extra RHS evaluations.
    pub fn hermite(step: &Dop853Step) -> Self {
        let r0 = step.y0;
        let r1 = [step.y1[0] - step.y0[0], step.y1[1] - step.y0[1]];
        let r2 = [
            step.h_taken * step.f0[0] - r1[0],
            step.h_taken * step.f0[1] - r1[1],
        ];
        let r3 = [
            r1[0] - step.h_taken * step.f1[0] - r2[0],
            r1[1] - step.h_taken * step.f1[1] - r2[1],
        ];
        Self {
            h_taken: step.h_taken,
            y0: step.y0,
            y1: step.y1,
            rcont: [r0, r1, r2, r3, [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]],
            order7: false,
        }
    }

    /// Evaluate the interpolant at normalized step coordinate `theta ∈ [0, 1]`.
    #[inline]
    pub fn eval(&self, theta: f64) -> [f64; 2] {
        let t = theta.clamp(0.0, 1.0);
        let t1 = 1.0 - t;
        let r = &self.rcont;
        if self.order7 {
            [
                r[0][0]
                    + t * (r[1][0]
                        + t1 * (r[2][0]
                            + t * (r[3][0]
                                + t1 * (r[4][0] + t * (r[5][0] + t1 * (r[6][0] + t * r[7][0])))))),
                r[0][1]
                    + t * (r[1][1]
                        + t1 * (r[2][1]
                            + t * (r[3][1]
                                + t1 * (r[4][1] + t * (r[5][1] + t1 * (r[6][1] + t * r[7][1])))))),
            ]
        } else {
            [
                r[0][0] + t * (r[1][0] + t1 * (r[2][0] + t * r[3][0])),
                r[0][1] + t * (r[1][1] + t1 * (r[2][1] + t * r[3][1])),
            ]
        }
    }

    /// Returns `true` if this interpolant uses the full 7th-order DOP853 polynomial.
    #[inline]
    pub fn is_order7(&self) -> bool {
        self.order7
    }
}

/// Stateful DOP853 stepper carrying preallocated stage scratch buffers and the FSAL
/// derivative from the previous accepted step.
#[derive(Clone, Debug)]
pub struct Dop853Stepper {
    fsal_f: Option<[f64; 2]>,
    stages: [[f64; 2]; 16],
    /// Cumulative number of RHS evaluations performed by this stepper.
    pub rhs_evals: usize,
}

impl Default for Dop853Stepper {
    fn default() -> Self {
        Self::new()
    }
}

impl Dop853Stepper {
    /// Create a new DOP853 stepper with empty FSAL cache.
    pub fn new() -> Self {
        Self {
            fsal_f: None,
            stages: [[0.0; 2]; 16],
            rhs_evals: 0,
        }
    }

    /// Invalidate the cached FSAL derivative (must be called after a chart switch,
    /// antipodal jump, piecewise region change, or time-direction reversal).
    /// Preserves `rhs_evals`.
    #[inline]
    pub fn reset(&mut self) {
        self.fsal_f = None;
    }

    /// Advance `y` by one adaptive DOP853 step, updating `y` and `hh` in place.
    ///
    /// Returns metadata for the accepted step so callers can request 4th-order Hermite
    /// or 7th-order DOP853 dense output without re-integrating.
    pub fn step(
        &mut self,
        deriv: &mut dyn FnMut([f64; 2]) -> [f64; 2],
        y: &mut [f64; 2],
        hh: &mut f64,
        hmi: f64,
        hma: f64,
        tol: f64,
    ) -> Result<Dop853Step, OdeError> {
        if !y[0].is_finite() || !y[1].is_finite() || !hh.is_finite() {
            return Err(OdeError::NonFinite("initial DOP853 state or step".into()));
        }
        let y0 = *y;
        let mut h = *hh;
        let h_min = hmi.abs().max(1e-15);
        let h_max = hma.abs().max(h_min);
        if h == 0.0 {
            h = h_min;
        }
        let direction = if h < 0.0 { -1.0 } else { 1.0 };
        if h.abs() > h_max {
            h = h_max * direction;
        }

        let f0 = if let Some(cached) = self.fsal_f {
            cached
        } else {
            self.rhs_evals += 1;
            deriv(y0)
        };
        if !f0[0].is_finite() || !f0[1].is_finite() {
            return Err(OdeError::NonFinite("DOP853 initial derivative".into()));
        }
        self.stages[0] = f0;

        let mut converged = false;
        let mut y_new = y0;
        let mut f_new = f0;
        let mut err_norm = 0.0_f64;

        for _ in 0..MAX_RK_RETRIES {
            let mut non_finite = false;
            for (s, row) in A_MAIN.iter().enumerate().skip(1) {
                let mut sx = 0.0_f64;
                let mut sy = 0.0_f64;
                for (j, &a_sj) in row.iter().enumerate().take(s) {
                    if a_sj != 0.0 {
                        sx += a_sj * self.stages[j][0];
                        sy += a_sj * self.stages[j][1];
                    }
                }
                let arg = [y0[0] + h * sx, y0[1] + h * sy];
                if !arg[0].is_finite() || !arg[1].is_finite() {
                    non_finite = true;
                    break;
                }
                self.rhs_evals += 1;
                let ks = deriv(arg);
                if !ks[0].is_finite() || !ks[1].is_finite() {
                    non_finite = true;
                    break;
                }
                self.stages[s] = ks;
            }

            if !non_finite {
                let mut bx = 0.0_f64;
                let mut by = 0.0_f64;
                for (j, &bj) in B.iter().enumerate() {
                    if bj != 0.0 {
                        bx += bj * self.stages[j][0];
                        by += bj * self.stages[j][1];
                    }
                }
                y_new = [y0[0] + h * bx, y0[1] + h * by];
                if !y_new[0].is_finite() || !y_new[1].is_finite() {
                    non_finite = true;
                }
            }

            if !non_finite {
                self.rhs_evals += 1;
                f_new = deriv(y_new);
                if !f_new[0].is_finite() || !f_new[1].is_finite() {
                    non_finite = true;
                } else {
                    self.stages[12] = f_new;
                }
            }

            if non_finite {
                if h.abs() <= h_min {
                    return Err(OdeError::NonFinite(
                        "DOP853 step diverged to NaN/Inf".into(),
                    ));
                }
                h *= 0.25;
                if h.abs() < h_min {
                    h = h_min * direction;
                }
                continue;
            }

            // Hairer–Nørsett–Wanner 5th/3rd-order combined error norm (eq. 5.2)
            let mut err5_sq = 0.0_f64;
            let mut err3_sq = 0.0_f64;
            for k in 0..2 {
                let sc = tol * (1.0 + 1e-2 * y0[k].abs().max(y_new[k].abs()));
                let mut e5 = 0.0_f64;
                let mut e3 = 0.0_f64;
                for j in 0..13 {
                    if E5[j] != 0.0 {
                        e5 += E5[j] * self.stages[j][k];
                    }
                    if E3[j] != 0.0 {
                        e3 += E3[j] * self.stages[j][k];
                    }
                }
                let r5 = e5 / sc;
                let r3 = e3 / sc;
                err5_sq += r5 * r5;
                err3_sq += r3 * r3;
            }
            let denom = err5_sq + 0.01 * err3_sq;
            err_norm = if !err5_sq.is_finite() || !err3_sq.is_finite() || !denom.is_finite() {
                f64::INFINITY
            } else if denom == 0.0 {
                0.0
            } else {
                h.abs() * (err5_sq / denom.sqrt()) * std::f64::consts::FRAC_1_SQRT_2
            };

            if !err_norm.is_finite() {
                if h.abs() <= h_min {
                    return Err(OdeError::NonFinite("DOP853 error norm non-finite".into()));
                }
                h *= 0.25;
                if h.abs() < h_min {
                    h = h_min * direction;
                }
                continue;
            }

            if h.abs() <= h_min || err_norm <= 1.0 {
                converged = true;
                break;
            }

            let factor = (SAFETY * err_norm.powf(-0.125)).clamp(MIN_FACTOR, 0.9);
            h *= factor;
            if !h.is_finite() || h.abs() < h_min {
                h = h_min * direction;
            }
        }

        if !converged {
            return Err(OdeError::ConvergenceFailed(
                "DOP853 exceeded maximum step retries".into(),
            ));
        }

        let h_taken = h;
        let factor = if err_norm == 0.0 {
            MAX_FACTOR
        } else {
            (SAFETY * err_norm.powf(-0.125)).clamp(MIN_FACTOR, MAX_FACTOR)
        };
        let mut h_next = h_taken * factor;
        if h_next.abs() > h_max {
            h_next = h_max * direction;
        }
        if !h_next.is_finite() || h_next.abs() < h_min {
            h_next = h_min * direction;
        }

        *y = y_new;
        *hh = h_next;
        self.fsal_f = Some(f_new);
        Ok(Dop853Step {
            h_taken,
            y0,
            y1: y_new,
            f0,
            f1: f_new,
        })
    }

    /// Compute the full 7th-order DOP853 dense-output polynomial for the immediately
    /// preceding accepted `step` (3 extra RHS evaluations).
    ///
    /// Falls back to 4th-order cubic Hermite if any extra stage is non-finite.
    pub fn dense_output(
        &mut self,
        deriv: &mut dyn FnMut([f64; 2]) -> [f64; 2],
        step: &Dop853Step,
    ) -> DenseOutput {
        let h = step.h_taken;
        let y0 = step.y0;
        let y1 = step.y1;

        for (offset, row) in A_EXTRA.iter().enumerate() {
            let s = 13 + offset;
            let mut sx = 0.0_f64;
            let mut sy = 0.0_f64;
            for (j, &a_sj) in row.iter().enumerate().take(s) {
                if a_sj != 0.0 {
                    sx += a_sj * self.stages[j][0];
                    sy += a_sj * self.stages[j][1];
                }
            }
            let arg = [y0[0] + h * sx, y0[1] + h * sy];
            if !arg[0].is_finite() || !arg[1].is_finite() {
                return DenseOutput::hermite(step);
            }
            self.rhs_evals += 1;
            let ks = deriv(arg);
            if !ks[0].is_finite() || !ks[1].is_finite() {
                return DenseOutput::hermite(step);
            }
            self.stages[s] = ks;
        }

        let r0 = y0;
        let r1 = [y1[0] - y0[0], y1[1] - y0[1]];
        let r2 = [h * step.f0[0] - r1[0], h * step.f0[1] - r1[1]];
        let r3 = [
            r1[0] - h * step.f1[0] - r2[0],
            r1[1] - h * step.f1[1] - r2[1],
        ];
        let mut rcont = [r0, r1, r2, r3, [0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]];
        for (d_idx, d_row) in D.iter().enumerate() {
            let mut dx = 0.0_f64;
            let mut dy = 0.0_f64;
            for (j, &d_j) in d_row.iter().enumerate() {
                if d_j != 0.0 {
                    dx += d_j * self.stages[j][0];
                    dy += d_j * self.stages[j][1];
                }
            }
            let val = [h * dx, h * dy];
            if !val[0].is_finite() || !val[1].is_finite() {
                return DenseOutput::hermite(step);
            }
            rcont[4 + d_idx] = val;
        }

        DenseOutput {
            h_taken: h,
            y0,
            y1,
            rcont,
            order7: true,
        }
    }
}

/// Stateless convenience wrapper for taking a single adaptive DOP853 step.
pub fn dop853_step(
    deriv: &dyn Fn([f64; 2]) -> [f64; 2],
    y: &mut [f64; 2],
    hh: &mut f64,
    hmi: f64,
    hma: f64,
    tol: f64,
) -> Result<f64, OdeError> {
    let mut stepper = Dop853Stepper::new();
    let mut f = |s| deriv(s);
    stepper
        .step(&mut f, y, hh, hmi, hma, tol)
        .map(|s| s.h_taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spike_terms(scale: f64, tol: f64) -> (f64, f64, f64, f64, f64) {
        let k10 = B[11] * scale;
        let k11 = -B[10] * scale;
        assert_eq!(B[10] * k10 + B[11] * k11, 0.0);
        let e5 = E5[10] * k10 + E5[11] * k11;
        let e3 = E3[10] * k10 + E3[11] * k11;
        let r5 = e5 / tol;
        let r3 = e3 / tol;
        let err5_sq = r5 * r5;
        let err3_sq = r3 * r3;
        let denom = err5_sq + 0.01 * err3_sq;
        (k10, k11, err5_sq, err3_sq, denom)
    }

    fn run_spike_deriv(
        k10: f64,
        k11: f64,
        only_first_attempt: bool,
    ) -> impl FnMut([f64; 2]) -> [f64; 2] {
        let mut call = 0usize;
        move |_state: [f64; 2]| {
            let c = call;
            call += 1;
            if c == 0 {
                return [0.0, 0.0];
            }
            let attempt = (c - 1) / 12;
            let slot = (c - 1) % 12;
            if only_first_attempt && attempt > 0 {
                return [0.0, 0.0];
            }
            match slot {
                9 => [k10, 0.0],
                10 => [k11, 0.0],
                _ => [0.0, 0.0],
            }
        }
    }

    #[test]
    fn error_norm_overflow_rejects_and_returns_non_finite_at_h_min() {
        let tol = 1e-8;
        let (k10, k11, err5_sq, _err3_sq, denom) = spike_terms(2.0_f64.powi(510), tol);
        assert!(err5_sq.is_infinite() || denom.is_infinite());

        let mut stepper = Dop853Stepper::new();
        let mut deriv = run_spike_deriv(k10, k11, false);
        let mut y = [0.0, 0.0];
        let mut hh = 0.1;
        let res = stepper.step(&mut deriv, &mut y, &mut hh, 0.1, 0.1, tol);
        assert!(
            matches!(res, Err(OdeError::NonFinite(_))),
            "expected Err(NonFinite), got {res:?}"
        );
    }

    #[test]
    fn error_norm_overflow_shrinks_step_and_recovers() {
        let tol = 1e-8;
        let (k10, k11, err5_sq, _err3_sq, denom) = spike_terms(2.0_f64.powi(510), tol);
        assert!(err5_sq.is_infinite() || denom.is_infinite());

        let mut stepper = Dop853Stepper::new();
        let mut deriv = run_spike_deriv(k10, k11, true);
        let mut y = [0.0, 0.0];
        let mut hh = 0.1;
        let step = stepper
            .step(&mut deriv, &mut y, &mut hh, 1e-6, 0.5, tol)
            .expect("expected step to shrink and recover");
        assert!(
            step.h_taken < 0.05,
            "expected rejected step to shrink below 0.05, got {}",
            step.h_taken
        );
    }

    #[test]
    fn denom_near_f64_max_does_not_underflow_err_norm_to_zero() {
        let tol = 3.5e-8;
        let (k10, k11, err5_sq, err3_sq, denom) = spike_terms(2.0_f64.powi(494), tol);
        assert!(err5_sq.is_finite());
        assert!(err3_sq.is_finite());
        assert!(denom.is_finite());
        assert!(
            (2.0 * denom).is_infinite(),
            "expected 2.0 * denom to overflow for regression test, got {denom:e}"
        );

        let mut stepper = Dop853Stepper::new();
        let mut deriv = run_spike_deriv(k10, k11, true);
        let mut y = [0.0, 0.0];
        let mut hh = 0.1;
        let step = stepper
            .step(&mut deriv, &mut y, &mut hh, 1e-6, 0.5, tol)
            .expect("expected step to shrink and recover");
        assert!(
            step.h_taken < 0.05,
            "expected huge finite err_norm to shrink step below 0.05, got {}",
            step.h_taken
        );
    }
}
