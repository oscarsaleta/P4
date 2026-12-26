//! Fehlberg RK7(8) adaptive ODE integrator (NASA TR R-287, 1968) ported from
//! `src-gui/p4/math_numerics.cpp`, plus bounded Brent 1D root-finding.
//!
//! Fixes the legacy infinite loop on `NaN`/`Inf` RHS values (`math_numerics.cpp:333-345`)
//! by enforcing an explicit retry cap and returning `Err(OdeError::NonFinite)`.

use crate::OdeError;

/// Integration parameters matching P4 defaults (`src-gui/p4/custom.hpp`).
#[derive(Clone, Debug, PartialEq)]
pub struct IntParams {
    pub h_min: f64,
    pub h_max: f64,
    pub step_size: f64,
    pub tolerance: f64,
    pub max_points: usize,
    pub branch_h_min: f64,
    /// `true` = original VF (with GCF factor), `false` = reduced VF.
    pub use_original_vf: bool,
}

impl IntParams {
    /// Validate that all numerical bounds are finite, positive, and properly ordered.
    pub fn validate(&self) -> Result<(), OdeError> {
        if !self.h_min.is_finite()
            || !self.h_max.is_finite()
            || !self.step_size.is_finite()
            || !self.tolerance.is_finite()
        {
            return Err(OdeError::InvalidInput(
                "integration parameters must be finite".into(),
            ));
        }
        if self.h_min <= 0.0 || self.h_max <= 0.0 || self.step_size <= 0.0 || self.tolerance <= 0.0
        {
            return Err(OdeError::InvalidInput(
                "integration parameters must be positive".into(),
            ));
        }
        if self.h_min > self.h_max {
            return Err(OdeError::InvalidInput("h_min must not exceed h_max".into()));
        }
        Ok(())
    }
}

impl Default for IntParams {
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

const MAX_RK_RETRIES: usize = 64;

/// Advance `y` by one adaptive Fehlberg RK7(8) step, updating `hh` in place.
///
/// Immediately returns `Err(OdeError::NonFinite)` if any stage or update produces
/// `NaN`/`Inf`, or `Err(OdeError::ConvergenceFailed)` if `MAX_RK_RETRIES` is exceeded.
pub fn rk78_step(
    deriv: &dyn Fn([f64; 2]) -> [f64; 2],
    y: &mut [f64; 2],
    hh: &mut f64,
    hmi: f64,
    hma: f64,
    tol: f64,
) -> Result<f64, OdeError> {
    if !y[0].is_finite() || !y[1].is_finite() || !hh.is_finite() {
        return Err(OdeError::NonFinite("initial RK7(8) state or step".into()));
    }
    let mut h = *hh;
    if h == 0.0 {
        h = hmi.max(1e-12);
    }
    let direction = if h < 0.0 { -1.0 } else { 1.0 };

    const C0: f64 = 0.048_809_523_809_523_81;
    const C5: f64 = 0.323_809_523_809_523_8;
    const C6: f64 = 0.257_142_857_142_857_1;
    const C8: f64 = 0.032_142_857_142_857_14;

    let mut r = [[0.0_f64; 2]; 13];
    let mut b = [0.0_f64; 2];
    let mut f = [0.0_f64; 2];
    let mut d = 0.0_f64;
    let mut e3 = tol;
    let mut converged = false;

    for _ in 0..MAX_RK_RETRIES {
        r[0] = deriv(*y);

        for k in 0..2 {
            b[k] = y[k] + 0.074_074_074_074_074_07 * r[0][k] * h;
        }
        r[1] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (0.027_777_777_777_777_776 * r[0][k] + 0.083_333_333_333_333_33 * r[1][k]) * h;
        }
        r[2] = deriv(b);

        for k in 0..2 {
            b[k] = y[k] + (0.041_666_666_666_666_664 * r[0][k] + 0.125 * r[2][k]) * h;
        }
        r[3] = deriv(b);

        for k in 0..2 {
            b[k] = y[k] + (0.416_666_666_666_666_7 * r[0][k] - 1.5625 * (r[2][k] - r[3][k])) * h;
        }
        r[4] = deriv(b);

        for k in 0..2 {
            b[k] = y[k] + (0.05 * r[0][k] + 0.25 * r[3][k] + 0.2 * r[4][k]) * h;
        }
        r[5] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (-0.231_481_481_481_481_48 * r[0][k] + 1.157_407_407_407_407_4 * r[3][k]
                    - 2.407_407_407_407_407_4 * r[4][k]
                    + 2.314_814_814_814_815 * r[5][k])
                    * h;
        }
        r[6] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (0.103_333_333_333_333_33 * r[0][k] + 0.271_111_111_111_111_14 * r[4][k]
                    - 0.222_222_222_222_222_2 * r[5][k]
                    + 0.014_444_444_444_444_444 * r[6][k])
                    * h;
        }
        r[7] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (2.0 * r[0][k] - 8.833_333_333_333_334 * r[3][k]
                    + 15.644_444_444_444_444 * r[4][k]
                    - 11.888_888_888_888_89 * r[5][k]
                    + 0.744_444_444_444_444_5 * r[6][k]
                    + 3.0 * r[7][k])
                    * h;
        }
        r[8] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (-0.842_592_592_592_592_6 * r[0][k] + 0.212_962_962_962_962_97 * r[3][k]
                    - 7.229_629_629_629_629 * r[4][k]
                    + 5.759_259_259_259_259_5 * r[5][k]
                    - 0.316_666_666_666_666_65 * r[6][k]
                    + 2.833_333_333_333_333_5 * r[7][k]
                    - 0.083_333_333_333_333_33 * r[8][k])
                    * h;
        }
        r[9] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (0.581_219_512_195_121_9 * r[0][k] - 2.079_268_292_682_926_7 * r[3][k]
                    + 4.386_341_463_414_634_5 * r[4][k]
                    - 3.670_731_707_317_073_3 * r[5][k]
                    + 0.520_243_902_439_024_4 * r[6][k]
                    + 0.548_780_487_804_878_1 * r[7][k]
                    + 0.274_390_243_902_439_05 * r[8][k]
                    + 0.439_024_390_243_902_44 * r[9][k])
                    * h;
        }
        r[10] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (0.014_634_146_341_463_415 * r[0][k]
                    - 0.146_341_463_414_634_14 * (r[5][k] - r[9][k])
                    - 0.014_634_146_341_463_415 * r[6][k]
                    - 0.073_170_731_707_317_07 * (r[7][k] - r[8][k]))
                    * h;
        }
        r[11] = deriv(b);

        for k in 0..2 {
            b[k] = y[k]
                + (-0.433_414_634_146_341_46 * r[0][k] - 2.079_268_292_682_926_7 * r[3][k]
                    + 4.386_341_463_414_634_5 * r[4][k]
                    - 3.524_390_243_902_439 * r[5][k]
                    + 0.534_878_048_780_487_8 * r[6][k]
                    + 0.621_951_219_512_195_1 * r[7][k]
                    + 0.201_219_512_195_121_96 * r[8][k]
                    + 0.292_682_926_829_268_3 * r[9][k]
                    + r[11][k])
                    * h;
        }
        r[12] = deriv(b);

        d = 0.0;
        let mut dd = 0.0;
        for k in 0..2 {
            let mid = C5 * r[5][k] + C6 * (r[6][k] + r[7][k]) + C8 * (r[8][k] + r[9][k]);
            f[k] = y[k] + h * (mid + C0 * (r[11][k] + r[12][k]));
            b[k] = y[k] + h * (mid + C0 * (r[0][k] + r[10][k]));
            d += (f[k] - b[k]).abs();
            dd += f[k].abs();
        }
        d *= 0.5;
        e3 = tol * (1.0 + dd * 1e-2);

        if !f[0].is_finite() || !f[1].is_finite() || !d.is_finite() {
            if h.abs() <= hmi {
                return Err(OdeError::NonFinite(
                    "RK7(8) step diverged to NaN/Inf".into(),
                ));
            }
            h *= 0.25;
            if h.abs() < hmi {
                h = hmi * direction;
            }
            continue;
        }

        if h.abs() <= hmi || d < e3 {
            converged = true;
            break;
        }

        let ratio = (e3 / d.max(1e-300)).max(1e-12);
        h = h * 0.9 * ratio.powf(0.125);
        if !h.is_finite() || h.abs() < hmi {
            h = hmi * direction;
        }
    }

    if !converged {
        return Err(OdeError::ConvergenceFailed(
            "RK7(8) exceeded maximum step retries".into(),
        ));
    }

    let h_taken = h;
    let d_clamped = d.max(e3 / 512.0);
    let mut h_next = h * 0.9 * (e3 / d_clamped).powf(0.125);
    if h_next.abs() > hma {
        h_next = hma * direction;
    }
    if !h_next.is_finite() || h_next.abs() < hmi {
        h_next = hmi * direction;
    }
    *y = f;
    *hh = h_next;
    Ok(h_taken)
}

/// Bounded Brent's method for a scalar root of `f` on bracket `[a, b]` with `f(a)*f(b) <= 0`.
pub fn brent_root(
    f: &dyn Fn(f64) -> f64,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iters: usize,
) -> Result<f64, OdeError> {
    let mut fa = f(a);
    let mut fb = f(b);
    if !fa.is_finite() || !fb.is_finite() {
        return Err(OdeError::NonFinite(
            "non-finite bracket endpoint in Brent".into(),
        ));
    }
    if fa.abs() <= tol {
        return Ok(a);
    }
    if fb.abs() <= tol {
        return Ok(b);
    }
    if fa * fb > 0.0 {
        return Err(OdeError::InvalidInput("Brent bracket has same sign".into()));
    }
    if fa.abs() < fb.abs() {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut fa, &mut fb);
    }
    let mut c = a;
    let mut fc = fa;
    let mut d = 0.0_f64;
    let mut mflag = true;

    for _ in 0..max_iters {
        if fb.abs() <= tol || (b - a).abs() <= tol {
            return Ok(b);
        }
        let mut s = if (fa - fc).abs() > 1e-30 && (fb - fc).abs() > 1e-30 {
            a * fb * fc / ((fa - fb) * (fa - fc))
                + b * fa * fc / ((fb - fa) * (fb - fc))
                + c * fa * fb / ((fc - fa) * (fc - fb))
        } else {
            b - fb * (b - a) / (fb - fa)
        };
        let lo_bound = (3.0 * a + b) * 0.25;
        let between = (s > lo_bound.min(b)) && (s < lo_bound.max(b));
        let cond2 = mflag && (s - b).abs() >= (b - c).abs() * 0.5;
        let cond3 = !mflag && (s - b).abs() >= (c - d).abs() * 0.5;
        let cond4 = mflag && (b - c).abs() < tol;
        let cond5 = !mflag && (c - d).abs() < tol;
        if !s.is_finite() || !between || cond2 || cond3 || cond4 || cond5 {
            s = 0.5 * (a + b);
            mflag = true;
        } else {
            mflag = false;
        }
        let fs = f(s);
        if !fs.is_finite() {
            return Err(OdeError::NonFinite("non-finite evaluation in Brent".into()));
        }
        d = c;
        c = b;
        fc = fb;
        if fa * fs < 0.0 {
            b = s;
            fb = fs;
        } else {
            a = s;
            fa = fs;
        }
        if fa.abs() < fb.abs() {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut fa, &mut fb);
        }
    }
    Err(OdeError::ConvergenceFailed(
        "Brent root-finder exceeded max iterations".into(),
    ))
}
