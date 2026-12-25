# C++ Mathematical & Numerical Core (`src-gui/p4/math_*`) *(Archived)*

> **Historical note:** `src-gui/p4/` was removed and replaced by `crates/p4-ode/` and `crates/p4-curves/`. Retained for historical algorithm comparison only.

> **Read this when:** comparing legacy C++ numerical routines with `crates/p4-ode/`.

---

## 1. Core Data Structures & Constants

### Live Structs (`src-gui/p4/structures.hpp`)
All active numerical polynomials, orbits, separatrices, and singularities are **singly linked lists of heap-allocated nodes** with **recursive destructors** (`delete next;`) and **no copy/move constructors** (violating the Rule of Three/Five; long orbits $>10^5$ points risk stack overflow on destruction).

- **`P4Polynom::term1`** (`structures.hpp:31-48`): univariate $c x^i$ (`exp`, `coeff`, `next_term1`).
- **`P4Polynom::term2`** (`structures.hpp:51-68`): bivariate $c x^i y^j$ (`exp_x`, `exp_y`, `coeff`, `next_term2`).
- **`P4Polynom::term3`** (`structures.hpp:71-95`): cylindrical $c r^i \cos^j\theta \sin^k\theta$ (`exp_r`, `exp_Co`, `exp_Si`, `coeff`, `next_term3`).
- **`P4Orbits::orbits_points`** (`structures.hpp:104-134`): `double pcoord[3]`, `color`, `dashes` (`0`=dot, `1`=line), `dir` ($\pm 1$), `type`, `nextpt`.
- **`P4Orbits::orbits`** (`structures.hpp:148-176`): seed `pcoord[3]`, `color`, `firstpt`, `currentpt`, `next`. Reused for limit cycles.
- **`P4Curves::curves` / `isoclines`** (`structures.hpp:194-220`): hybrid `std::vector<term2/term3>` + `std::vector<orbits_points>` *(latent UB if `nextpt` were ever non-null inside a vector)*.
- **`P4Blowup::transformations`** (`structures.hpp:226-247`): one step $(x_0 + c_1 x^{d_1} y^{d_2},\enspace  y_0 + c_2 x^{d_3} y^{d_4})$ and time exponent `d`.
- **`P4Blowup::blow_up_points`** (`structures.hpp:249-301`): one branch of a degenerate singularity (`n`, `x0/y0`, `a11..a22`, `type`, `integrating_in_local_chart`, `point[2]`, `trans`, `vector_field[2]`, `sep`, `first_sep_point`, `last_sep_point`).
- **`P4Blowup::sep`** (`structures.hpp:303-338`): saddle/semi-elementary branch (`type`, `direction`, `d`, `bool notadummy`, `term1 *separatrice`, point list). *Dummy symmetry copies share raw pointers, causing double-free on destruction.*
- **`P4Singularities`** (`structures.hpp:348-563`): `genericsingularity` (`x0, y0, chart, position`) base for `saddle`, `semi_elementary`, `degenerate`, `node`, `strong_focus`, `weak_focus`.
- **Piecewise regions** (`structures.hpp:566-587`): `vfRegionResult`, `curveRegionResult` storing sign vectors.

> **Note:** An abandoned `src-gui/p4/tables.hpp` rewrite was removed in Phase 0; all live code uses `structures.hpp`.

### Key Defaults (`src-gui/p4/custom.hpp`)

| Constant | Default | Range / Meaning |
|---|---|---|
| `DEFAULT_HMA` / `DEFAULT_HMI` | `1e-1` / `1e-6` | Max / min RK7(8) step size (`[1e-32, 10.0]`) |
| `DEFAULT_BRANCHHMI` | `1e-3` | Min step floor near piecewise separating curves |
| `DEFAULT_STEPSIZE` | `0.01` | Initial RK7(8) step size |
| `DEFAULT_TOLERANCE` | `1e-8` | Mixed abs/rel error tolerance (`[1e-32, 1.0]`) |
| `DEFAULT_INTPOINTS` | `200` | Points per integration click (`[1, 32767]`) |
| `DEFAULT_INTCONFIG` | `INTCONFIG_ORIGINAL (1)` | `1` = original VF (with GCF), `0` = reduced VF |
| `DEFAULT_PROJECTION` | `-1.0` | Poincaré stereographic projection point ($< 0$) |
| `ZCOORD` | `sqrt(2)/2` | $R^2 \leftrightarrow$ infinity chart threshold ($r=1$) |
| `RADIUS` / `RADIUS2` | `0.25` / `0.0625` | Inner finite disk radius in PL annulus display |
| `DEFAULT_LCPOINTS` / `DEFAULT_LCGRID` | `2000` / `0.01` | Limit cycle integration steps & section spacing |
| `DEFAULT_GCFPOINTS` / `DEFAULT_CURVEPOINTS` | `40` / `400` | Grid point hints passed to Maple `implicitplot` |

---

## 2. Coordinate Charts & Vector Field Evaluation (`math_charts.cpp`)

- **Dynamic dispatch:** `P4ParentStudy::setupCoordinateTransformations()` (`P4ParentStudy.cpp:461-614`) binds 19 function pointers for either Poincaré (`plweights_ == false`) or Poincaré–Lyapunov (`plweights_ == true`) and active view mode (`plane`, `sphere`, `U1`, `U2`, `V1`, `V2`).
- **Poincaré maps** (`math_charts.cpp:57-314`): `R2_to_psphere`, `psphere_to_R2`, `psphere_ucircle`, `ucircle_psphere`, `{U1,U2,V1,V2,UU1,UU2,VV1,VV2}_to_psphere`, `psphere_to_*`, and axis-swapped `xyrevU1/V1`. Note `V1_to_sphere = VV1_to_psphere` and `V2_to_sphere = VV2_to_psphere`.
- **Poincaré–Lyapunov maps** (`math_charts.cpp:383-979`):
  - **Tagged union convention:** `pcoord[0] == 0.0` is finite `(0, x, y)`; `pcoord[0] == 1.0` is cylinder `(1, r, theta)`. *(Several buggy sites in `math_regions.cpp` invert this check!)*
  - `R2_to_plsphere` solves $x^2 z^p + y^2 z^q - 1 = 0$ via `find_root`.
  - `{U1,V1,U2,V2}_to_cylinder` solve weighted algebraic equations (or trigonometric equations at $s = 0$).
  - `plsphere_to_{U1,U2,V1,V2}` return `floatinfinity()` when a negative base is raised to an even root.
  - `plsphere_annulus` / `annulus_plsphere` map finite disk to $R \le 0.25$ and cylinder to $[0.25, 1]$.
- **Vector field evaluation** (`math_charts.cpp:985-1065`): `eval_r_vec_field`, `eval_{U1,U2,V1,V2}_vec_field`, `eval_vec_field_cyl`. When `config_kindvf_ == INTCONFIG_ORIGINAL`, multiplies by the chart's `gcf_*` polynomial (and by `y[1]` when `singinf_` is true). **Critical bug:** `eval_r_vec_field` and `eval_U1_vec_field` evaluate `vf_.back()` instead of `vf_[K_]`.
- **Discontinuous view splitting** (`math_charts.cpp:1115-1306`): detects segments crossing $X=0$ ($U_1/V_1$) or $Y=0$ ($U_2/V_2$) and splits them with $\pm 10^{-8}$ offsets. **Critical bug:** PL versions pass `p` twice to `plsphere_annulus`, producing `0/0 = NaN`.

---

## 3. Numerical Integrator & Root Finder (`math_numerics.cpp`)

### Fehlberg RK7(8) (`math_numerics.cpp:133-357`)
- **Tableau:** Classic **13-stage Fehlberg RK7(8)** (NASA TR R-287, 1968), NOT Dormand–Prince.
- **Local extrapolation:** 7th-order estimate $b_k$, 8th-order advance $f_k$.
- **Error control (`math_numerics.cpp:328-356`):**
  - $d = \frac{1}{2}(|f_0 - b_0| + |f_1 - b_1|)$, $\text{dd} = |f_0| + |f_1|$.
  - Threshold: $e_3 = e_1(1 + 10^{-2}\thinspace \text{dd})$.
  - Accept iff $(|h| \le h_{\min} \text{ or } d < e_3)$ **and** both components are finite non-NaN.
  - Step update: $h \leftarrow 0.9\thinspace h\thinspace (e_3 / d)^{1/8}$ (computed via triple `sqrt`), with $d$ floored at $e_3 / 512$ on accept (max growth $\approx 1.96\times$).
  - **Infinite-loop bug:** if `f` becomes `NaN`/`Inf`, the accept condition stays `false` forever even at `hmi`.

### Scalar Root Finder (`math_numerics.cpp:39-128`)
`find_root(f, df, value[2])` chains three phases (used exclusively by PL chart conversions):
1. `bisection(f, value, 0.01)`
2. `regula_falsi(f, value, 0.01)` *(bug: missing `fabs()` on `f(y) < sPrecision2`)*
3. `newton(f, df, y, 1e-8)` (no iteration cap, no zero-derivative guard)

---

## 4. Orbits, Regions & Piecewise Crossing

- **`math_orbits.cpp`:** `prepareVfForIntegration(pcoord)` sets global `gVFResults.K_`. `integrateOrbit` flips `dir` if `INTCONFIG_ORIGINAL` and `gcf < 0`. `integrate_orbit` advances `points_to_int` steps, updating UI step size every `UPDATEFREQ_STEPSIZE = 100` steps.
  - **Adaptive step bug:** `integrate_lyapunov_orbit` (`:398,422`) and the `V2` branch of `integrate_poincare_orbit` (`:343`) overwrite `hhi = hhi0` after every step, throwing away RK7(8)'s adaptive step size.
- **Piecewise boundary crossing (`math_orbits.cpp:209-380`, `math_separatrice.cpp:193-453`):** After each tentative step, checks `getVFIndex_*(y) == gVFResults.K_`. On mismatch, lowers `h_min = config_branchhmi_`, halves `h_max` and `hhi0`, and retries until the step stays in region `K_` or $|h| < \text{branchhmi}$, then steps across. No Filippov sliding detection or exact root-finding of the curve is performed.
- **`math_changedir.cpp`:** Returns `1` (flip sign) when active chart's `gcf < 0`.
- **`math_regions.cpp` & `P4InputVF.cpp:3712-3965`:** `isInsideRegion_*` checks sign tuples; `_epsilon` variants relax boundaries by $\pm 10^{-8}$ so singularities on switching curves are treated as real. `markSingularity` assigns `position_*` codes using spherical distance $< 10^{-8}$ *(contains value-copy mutation bug)*.
- **`math_findpoint.cpp`:** Matches clicked coordinates to the nearest saddle, semi-elementary, or degenerate point in the same region and binds the 5 global separatrix handler pointers (`start_plot_sep`, `cont_plot_sep`, `plot_next_sep`, `select_next_sep`, `change_epsilon`).

---

## 5. Separatrix Computation

### Saddle & Semi-Elementary (`math_separatrice.cpp`, `math_saddlesep.cpp`, `math_sesep.cpp`)
1. **Exit parameter (`findInitialSepPoint`, `:542-607`):** Finds $t_{\text{exit}}$ with $t^2 + g(t)^2 \in [(\varepsilon \cdot 0.99)^2, (\varepsilon \cdot 1.01)^2]$ via doubling/halving + bisection.
2. **Local Taylor trace (`plot_separatrice`, `:620-883`):** Steps $h = t_{\text{exit}} / 100$ for up to 100 points, mapping local $(t, g(t))$ or $(g(t), t)$ via matrix $A$ into chart/sphere coordinates. Aborts if the endpoint leaves the singularity's VF region. Uses `findSepColor2` to flip stable/unstable color when `gcf < 0`.
3. **Global RK7(8) continuation (`integrate_sep`, `:464-525`):** Continues from $t_{\text{exit}}$ using `integrate_{poincare,lyapunov}_sep`. Direction $\pm 1$ handles forward (unstable) vs. backward (stable) integration. Crossing $z_2 < 0$ when `singinf_` is true jumps antipodally (`dashes = false`) and flips `dir`/`hhi`/`type` if `dir_vec_field_ == 1`.

### Degenerate / Blow-Up (`math_desep.cpp`)
1. **Blow-down composition (`make_transformations`, `:62-75`):** Applies `trans` in reverse order to map final blow-up coordinates back to the singularity's physical chart.
2. **Taylor seeding (`plot_sep_blow_up`, `:364-586`):** Steps with $h = \varepsilon / 100$ directly in the blow-up chart. **Critical bug:** `t` is never incremented (`t += h` missing!), so all 100 points sit at $t = 0$. Also missing `case chart_U2:`.
3. **Local blow-up chart integration (`integrate_blow_up`, `:80-350`):** Integrates the desingularized blow-up vector field (`de_sep->vector_field[0..1]`) via global trampoline `sVecField` while `integrating_in_local_chart == true`. Hands off to global `integrate_sep` once $y_0^2 + y_1^2 \ge 1.0$ or a separating curve is hit.

---

## 6. Limit Cycles (`math_limitcycles.cpp`, `math_p4.cpp`)

- **Section setup (`:150-200`):** Sorts endpoints lexicographically, builds $L(x,y) = ax + by + c$ (Poincaré homogenized $aX + bY + cZ$; PL $a r^q \cos\theta + b r^p \sin\theta + c r^{p+q}$).
- **Return map (`eval_orbit`, `:55-142`):** Integrates up to `config_lc_numpoints_` steps looking for the **2nd sign change** of $L$, then bisects the integration step size until $|L| \le 10^{-8}$ or $|h_2| \le h_{\min}$.
- **Major limitations:**
  - `searchLimitCycle` does a grid scan and takes the **midpoint** of a sign-change bracket — no Brent/secant root-finding on $P(s) - s = 0$ ($O(\text{grid})$ accuracy only).
  - No stability classification (no Floquet multiplier).
  - `storeLimitCycle` always re-integrates **forward** even for backward-detected (repelling) cycles, causing them to spiral away.

---

## 7. Implicit & Auxiliary Curves + Polynomial Hotspots

- **No native C++ curve tracer:** `math_gcf.cpp`, `math_isoclines.cpp`, and `math_arbitrarycurve.cpp` are near-identical copy-pasted async state machines driving Maple's `p4gcf.m` (`FindSingularities()` → `plots[implicitplot]`):
  - Poincaré: 5 states (`R2`, `U1`, `V1`, `U2`, `V2`).
  - PL: 5 states (`LYP_R2` polar, `CYL1..CYL4` quadrants).
- **`math_separatingcurves.cpp`:** Reads precomputed 5-chart polylines from `_sepcurves.tab`.
- **Polynomial hotspot (`math_polynom.cpp:39-167`):** `eval_term1/2/3` traverse heap linked lists calling `std::pow(val, double(exp))` on **every monomial**, executed 13 times per RK7(8) step. `dumpPoly1/2/3` return pointers to a `static QByteArray` (non-reentrant). `printterm2/3` use unbounded `sprintf` into `char buf[100]`.

---

## Related Docs
- [`docs/mathematics.md`](mathematics.md) — underlying mathematical equations.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — full severity-ranked bug list with line numbers.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — replacing linked lists, `rk78`, and Maple `implicitplot`.
