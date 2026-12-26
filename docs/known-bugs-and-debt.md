# Known Bugs, Issues & Technical Debt Audit

> **Read this when:** triaging active defects, numerical edge cases, or technical debt in the current pure-Rust engine, Tauri desktop wrapper, or Svelte 5 web app.

All findings below were verified directly against `main` (`3958ea58`, post-v9.1.0).

---

## 1. Legacy v8.0.1-beta Audit Disposition

All legacy C++/Qt5/Maple modules (`src-gui/`, `src-mpl/`, `compile_install_p4`, `P4.pro`) were removed in v9.0.0. Their audited bug classes and legacy GitHub issues (`#7`, `#28`, `#40`, `#47`, `#75`, `#76`) were eliminated in the pure-Rust rewrite (`crates/*`, `web/`, `src-tauri/`):

- **Fixed / eliminated:** multi-VF `.back()` vs `[K_]` evaluation, missing `t += h` and `chart_U2` in blow-up separatrix plotting, inverted PL `R2`/`cyl` tags and `isInTheSameRegion` sign check, `plsphere_annulus` duplicate `p` argument, `hhi` reset on `V2`/PL branches, `rk78` infinite loop on `NaN`/`Inf`, `lyapunov_mpf` precision discard and `atoi`/`diff`/`G`/`prod_poly`/`createtbl` memory/UB bugs, `separatrice` exit codes and `find_step` bounds, Maple `se_inf`/`blowing_up2`/`weak_focus`/`type.mpl`/`p4gcf`/`separatingcurves` bugs, `.inp` missing-space sign rows and multi-curve clearing, and macOS icon/bundle config (Tauri `src-tauri/tauri.conf.json` bundles `.icns`/`.ico`/`.png`).
- **Persisting bug class (`deleteSeparatingCurve` stale sign columns):** Although `p4-engine`'s `validate_regions` (`crates/p4-engine/src/session.rs:133-167`) now rejects mismatched region sign vectors instead of silently corrupting memory, the UI mutation bug itself persists in `web/src/App.svelte:1265, 1274-1275` and `web/src/components/PiecewiseEditor.svelte:55-63` (listed as **P1** below).
- **Display-only caveat (sub-`f64` Lyapunov constants):** `MpFloat` stability classification (`crates/p4-analysis/src/classify.rs:584-594`) and `lyapunov_mpf` CLI output (`crates/p4-tools/src/bin/lyapunov_mpf.rs:66-67`) preserve subnormal values below $5 \times 10^{-324}$ without misclassifying weak foci as centers, but `Singularity::WeakFocus::lyapunov_constants` (`crates/p4-analysis/src/types.rs:195`, `crates/p4-analysis/src/classify.rs:579-582`) stores `Vec<(usize, f64)>`, so sub-`f64` focal values still format as `0` in study logs.

---

## 2. P0 — Critical Bugs (Deadlocks, Wrong Dynamics, Numerical Divergence)

None — all audited P0 bugs have been resolved.

---

## 3. P1 — High-Severity Bugs (Wrong Math, Panics, UI Corruption, Freezes)

### ODE & Integration (`crates/p4-ode/`)
| File & Line | Bug & Impact | Recommended Fix |
|---|---|---|
| `crates/p4-ode/src/separatrices.rs:88-89, 134, 168-181, 220, 245-246, 315, 383-384` | Separatrix tracing ignores negative GCF sign under `use_original_vf = true` (the default). Singularities are classified on the reduced VF, so whenever `G(x0, y0) < 0`, original-VF time is reversed and separatrices (plus `continue_separatrix`) integrate straight back into the singularity instead of outward. | Flip integration `dir` when `params.use_original_vf && sys.eval_gcf_chart(...) < 0.0` (or match orientation to `G`'s sign). |
| `crates/p4-ode/src/portrait.rs:470-499` | `compute_auto_portrait` reverses backward orbit points (`bwd_pts.into_iter().rev()`) into forward chronological order while keeping `dir = -1`, drawing inverted flow arrows on the first half of every orbit (`<--- seed --->`). Also overwrites `pt.connected` (bridging antipodal jumps with chords) and drops backward piecewise `crossings` (`crossings: fwd_raw.crossings`). | Negate `dir` to `+1` on reversed backward points, preserve jump `connected` flags across reversal, and merge reversed backward crossings. |
| `crates/p4-ode/src/limit_cycles.rs:384-415` | Piecewise `poincare_return` detects a separating-curve crossing at `ev.point` (`alpha ∈ (0, 1)`) and updates `state.vf_idx`, but still commits `state.y = next_y` computed under the old VF. The resulting `O(h)` discontinuities in `P(s)` break Brent refinement and corrupt finite-difference Floquet multipliers. | Stop at `ev.point` and nudge epsilon into `ev.to_region` before continuing (matching `integrate_orbit`). |
| `crates/p4-ode/src/orbits.rs:912-965` | When a Filippov sliding trajectory hits a secondary separating curve `h_2 = 0`, `adjacent_regions_on_curve(sl.curve_index, pt)` probes `pt ± 1e-6 * grad(h_1)`, which still lies on `h_2 = 0` (`sign = 0` wildcard in `vf_index_at`), retaining stale pre-crossing regions. Exiting sliding also nudges unconditionally along `+grad(h_1)` regardless of flow direction. | Advance slightly along the sliding tangent past `h_2 = 0` before probing adjacent regions, and select exit side from the Lie-derivative sign. |
| `crates/p4-ode/src/separatrices.rs:267-308` | Non-elementary blow-up separatrix tracing integrates `traj.local_vf` from `t0 = 1e-4` with hardcoded `max_blow_steps = 500` and `h_max = 0.05` (max total time `25.0`, ignoring `params`), stalling before reaching `epsilon` on center manifolds (`x' = a_m x^m`, `m >= 2`) and seeding `integrate_orbit` directly on the singularity. | March along `traj.sep` (matching saddle/semi-elementary) or scale step/time budget dynamically until reaching `target_eps`. |
| `crates/p4-ode/src/{portrait.rs:287-289, orbits.rs:173,753,1311, limit_cycles.rs:361, piecewise.rs:123-134, charts.rs:171-172}` | Unchecked panic hazards on extreme or unvalidated public inputs: `SpatialGrid::is_far` `cx + dx` `i32` overflow on escaping Plane-view orbits (`|x| >= 2^31 * cell`), `.clamp(h_min, h_max)` panic on inverted/`NaN` bounds, `.len() - 1` underflow on empty VF/chart vectors or mismatched `reduced_fields.len()`, and `(2 * p - 1)` / `(2 * q - 1)` `usize` underflow in `solve_pl_radius` when `p == 0` or `q == 0`. | Use saturating/checked arithmetic, clip to view bounds before grid lookup, and validate inputs returning `Err(OdeError::...)`. |

### Roots & Symbolic Analysis (`crates/p4-roots/`, `crates/p4-analysis/`)
| File & Line | Bug & Impact | Recommended Fix |
|---|---|---|
| `crates/p4-roots/src/bivariate.rs:335-350` | In `solve_bivariate_with_shear`, when `compute_rur_rbig` falls back to shear `lambda = 0` on a coprime system with an irrational fiber where `P(u, y)` vanishes identically (e.g., `(x^2 - 2)^2 (y - 1) = 0`, `(y^2 - 3)^2 (x - 1) = 0`), rounding noise keeps `ps_y` nonzero at full degree; `real_roots_aberth_mpf(&ps_y)` yields spurious candidates so `if y_candidates.is_empty()` skips `qs_y`, dropping all roots on that fiber. | Detect near-zero `ps_y` (or gather candidates from both `ps_y` and `qs_y` / trigger shear on tiny leading coefficients). |
| `crates/p4-roots/src/bivariate.rs:422-432` | Pure-univariate `p` branch (`p.degree_y() == 0`) with an irrational `x` root where `q`'s leading `y`-coeff vanishes (e.g., `P = x^2 - 2`, `Q = (x^2 - 2)y + 1`) evaluates `q(xm, y) ≈ eps*y + 1` and pushes `y ≈ -1/eps` directly into `out` without residual verification or polishing, fabricating huge spurious solutions. | Verify `|P(x, y)|` and `|Q(x, y)|` residuals and polish candidates before accepting. |
| `crates/p4-roots/src/interval.rs:195-204, 429-436, 514-525` | `solve_bivariate_krawczyk` discards boxes when `!fp.is_finite()` / `!fq.is_finite()` instead of subdividing (dropping all roots on high-degree or large-coefficient systems on `[-1000, 1000]^2`), drops 1-ULP boxes (`mid == bx.lo || mid == bx.hi`) without leaf evaluation, and `Interval::mul` uses `f64::min`/`max`, silently swallowing `0 * Inf = NaN` into a finite interval. | Subdivide on overflow, route un-splittable boxes to leaf candidate evaluation, and propagate `NaN` explicitly in `Interval::mul`. |
| `crates/p4-roots/src/numeric.rs:103-130, 221-260` | In `real_roots_aberth_{f64,mpf}`, if polynomial/derivative evaluation overflows on the initial Cauchy circle for every root, `complex_div_*` returns `None` and `continue`s; `max_step` stays `0.0`, triggering early exit and returning `Ok(vec![])` instead of `Err(RootsError::ConvergenceFailed)`. | Track skipped/non-finite roots and return an error (or rescale polynomial) rather than treating zero updates as convergence. |
| `crates/p4-analysis/src/blowup.rs:463-475` | `real_roots_sorted_f64` computes `res_tol = tol.max(1e-8) * max_c.max(1.0)`. On unnormalized vector fields with small coefficients (`max_c < 1e-8`), the `1.0` floor injects spurious real roots from critical points of `t_g(v)` (e.g., `1e-9 * (1 + v^2)^2` at `v = 0`), corrupting blow-up classification. | Scale `res_tol` directly with `max_c` (or normalize `vf` before blow-up). |

### Engine, Import & Export (`crates/p4-engine/`, `crates/p4-export/`)
| File & Line | Bug & Impact | Recommended Fix |
|---|---|---|
| `crates/p4-engine/src/session.rs:583, 819-826, 970-979, 1035-1044` | `auto_portrait`, `inspect_limit_cycles`, and `find_limit_cycles_in_space` accept an overridden `view: Option<ViewSettings>` and use the new `projection` for DTO projection, but `p4-ode` reads the stale `self.compiled.comp` baked during `study()`. In `SectionSpace::Disc` or `ViewKind::Disc`, changing `view.projection` searches the wrong physical curve and renders results misaligned with the drawn section. | Pass the overridden `Compactification` into `p4-ode` (or update `comp` in a lightweight view clone). |
| `crates/p4-engine/src/session.rs:795-801, 820-826` | `plot_all_separatrices` and `auto_portrait` filter out virtual singularities before calling `p4_ode::plot_all_separatrices`, so `trace.sing_index` and `SaddleConnectionDto::{from_sing, to_sing}` hold compacted indices instead of `SingularityDto.index`, pointing to the wrong singularities in piecewise systems with virtual singularities. | Preserve original `self.singularities` indices when constructing `sing_index` / mapping connections. |
| `crates/p4-engine/src/inp.rs:169-189` | `read_expr_items` splits the first line on whitespace whenever `toks.len() == count` and the next line parses as `usize` or contains `'('`. In multi-line P5 `.inp` files, a multi-token expression like `"1 / 2"` followed by `"3"` or `"sqrt(2)"` is mis-split into 3 parameter values, corrupting the rest of the file. | Only use single-line tokenization when `lines.len()` cannot satisfy the multi-line count or via stricter structural lookahead. |
| `crates/p4-export/src/png.rs:285-296, 382-400` | `Canvas::fill_circle` and `Canvas::draw_text` add `pad` / `ry * s` after saturating `f64 as i32` casts. Far off-screen coordinates (`>= 2.15e9 px` under deep zoom/pan) panic with `i32` overflow in debug builds and wrap in release builds. | Guard off-screen coordinates or use saturating `i32` arithmetic. |
| `crates/p4-export/src/lib.rs:199-215`, `crates/p4-export/src/geometry.rs:22-38` | When `options.camera` is `None`, `ExportOptions::resolve` constructs `ExportCamera::default_for` without validating `view` bounds or the resulting camera; non-finite or overflowing bounds (`x_max - x_min = +inf` → `scale = 0.0`) emit literal `NaN`/`inf` into PDF/TikZ output. | Validate the resolved camera identically for both `Some` and `None`. |

### Web Frontend (`web/`)
| File & Line | Bug & Impact | Recommended Fix |
|---|---|---|
| `web/src/App.svelte:1265, 1274-1275`, `web/src/components/PiecewiseEditor.svelte:55-63` | *(Persisting descendant of legacy `P4InputVF::deleteSeparatingCurve`)* Adding or removing separating curves does not update `project.vf_regions[*].signs` or `project.curve_regions`, and removing a VF does not prune/reindex `project.vf_regions`; `PiecewiseEditor` parses empty `""` as `[1]` and provides no editor for `curve_regions`. Any curve/VF edit on a piecewise project triggers `Session::new` region validation failures. | Synchronize `vf_regions`/`curve_regions` on curve/VF add/remove, parse empty sign strings to `[]`, and expose/clean `curve_regions`. |
| `web/src/components/ParameterSliders.svelte:65-67`, `web/src/lib/paramSliders.ts:28-44` | `getBounds(entry)` recomputes `inferSliderBounds(entry.value)` whenever `customBounds[entry.key]` is unset. Dragging or running Play animation mutates `entry.value`, causing `max` to retreat ahead of the value (`max >= 2 * value`) so Play mode diverges exponentially toward `Infinity` and dragging jumps 10× across powers of 10. | Initialize and pin bounds per parameter key on first mount/discovery rather than recomputing from live `entry.value`. |
| `web/src/lib/renderer.ts:195-217` | `collectFlowArrowsForSubPath` sums unclipped screen-space lengths and pushes arrow targets with no cap (unlike `crates/p4-export/src/geometry.rs:265-298`, which clips off-screen segments and caps `max_arrows = 64`). Large Plane/chart coordinates or deep zoom (`cam.scale = 1e6`) allocate millions of entries per frame and freeze the UI. | Clip segments to the viewport and enforce a per-subpath arrow cap matching `p4-export`. |

---

## 4. P2 — Medium-Severity Bugs

- **Analysis & polynomials (`crates/p4-analysis/`, `crates/p4-poly/`):**
  - `crates/p4-analysis/src/infinity.rs:110-125, 297-318`: `classify_inf_point` lacks finiteness guards on `x0, l1, b, l2`; `NaN` falls through to the `else` branch and misclassifies as `Singularity::Node { stability: Stable }`.
  - `crates/p4-poly/src/charts.rs:180-277`, `crates/p4-analysis/src/infinity.rs:588-653, 829-890`: Poincaré–Lyapunov `(p, q)` charts do not detect or factor out a line of singularities at infinity (`sing_inf` hardcoded `false`), silently skipping `p_z20.is_zero()`.
  - `crates/p4-analysis/src/study.rs:345-349, 394-403`: `study_vector_field_mpf` omits compactification charts in `FiniteOnly`/`OnePoint` modes (diverging from `study_vector_field_rbig`), and can report `is_hamiltonian == true` (tolerance-based) with `hamiltonian_expr == None` (exact `0.0` divergence check in `Poly2::hamiltonian`).
  - `crates/p4-poly/src/parser.rs:285-292, 326-341`: `MAX_DEPTH = 64` is checked in `parse_expr` but bypassed in `parse_unary`, allowing deeply nested unary chains (`----...1`) to stack-overflow.
- **ODE & integration (`crates/p4-ode/`):**
  - `crates/p4-ode/src/orbits.rs:1286-1300`: Exact boundary crossing (`alpha == 1.0`, `ev.point == next_y`) yields zero nudge direction `dx = dy = 0`, leaving the state on the switching curve and risking duplicate crossing events.
  - `crates/p4-ode/src/limit_cycles.rs:607-643`: Backward Floquet fallback is gated on `dir < 0`, so strongly repelling cycles found during the `dir = +1` pass whose forward perturbation escapes fall through to `0.5` (`Stable`), trace forward, and get deduplicated on pass 2.
  - `crates/p4-ode/src/orbits.rs:1092-1125`: Pseudo-equilibrium detection checks `cur_eval.velocity · next_eval.velocity <= 0.0` rather than tangential sign `v · T`, falsely halting on tightly curved sliding manifolds whenever a step rotates `>= 90°`.
  - `crates/p4-ode/src/charts.rs:61-62, 187-189`: `solve_pl_radius` stops on absolute `1e-14` tolerance (losing relative accuracy for `|x| >= 1e14`), and `r2_to_psphere` squares `x, y` directly instead of using `hypot` (overflowing for `|x| > 1.34e154`).
- **Engine, export & desktop (`crates/p4-engine/`, `crates/p4-export/`, `crates/p4-wasm/`, `src-tauri/`):**
  - `crates/p4-export/src/lib.rs:191, 216`, `crates/p4-export/src/png.rs:593-597, 964`: `width = 8192, height = 8192, png_scale = 4` allocates ~6.5 GB peak across canvas and scanline buffers, unconditionally aborting with OOM on 32-bit `wasm32`.
  - `crates/p4-export/src/svg.rs:221-222`: `render_svg` skips `Rgb::from_hex` palette validation (silently accepting malformed colors rejected by PDF/TikZ/PNG).
  - `crates/p4-export/src/tikz.rs:719`: Title comment escaping replaces `\n` but not `\r` (CR is TeX end-of-line catcode 5, terminating `%` comments).
  - `crates/p4-export/src/{svg.rs:589, pdf.rs:647, tikz.rs:711, png.rs:956}`: Single-row legend overflows the right margin for 11-entry piecewise scenes (~829 px) even at default `width = 800`, and for narrow exports (`width < 609`).
  - `crates/p4-export/src/geometry.rs:285-290`: `flow_arrow_triangles` skips non-finite points into one flat vector instead of splitting subpaths like `split_screen_runs`, bridging across embedded `NaN` gaps.
  - `crates/p4-engine/src/inp.rs:161-167, 250-254, 309-345`, `crates/p4-wasm/src/shim.rs:19-22`: `import_inp` / `import_inp_json` / `p4 convert` do not reject `p == 0`, `q == 0`, `num_vf == 0`, or non-finite floats (`NaN`/`inf`), and can misread `numParams` as `num_points` if the final separating curve omits `numPoints`.
  - `crates/p4-engine/src/session.rs:105-116, 881-903`: `validate_view` does not reject inverted/degenerate bounds (`x_min >= x_max` or `y_min >= y_max`), and `compute_arbitrary_curve` lacks the `NotStudied` guard (evaluating against empty `shared_params`).
  - `src-tauri/src/lib.rs:79-89`: Desktop `save_file` dialog registers filters for `.json`, `.svg`, and `.png` but omits `.pdf` and `.tex`.
- **Web frontend (`web/`):**
  - `web/src/App.svelte:861-944`: Parameter scrubbing (`refreshAfterParamChange`) does not coordinate with `busy` (racing with active studies/separatrices) and fails to clear `arbitraryCurves`, `isoclines`, and `undoHistory` after replacing the backend `Session`.
  - `web/src/App.svelte:511-521, 614-621, 662-682, 716-736, 1109-1141`: `undoHistory` and `orbitSeeds` desynchronize (`'both'` pushes 2 orbits / 1 seed; sidebar Undo for curves/isoclines leaves stale `undoHistory` entries; `runAutoPortrait` leaves stale `'orbit'` undo entries; `undoOrbit`/`undoLimitCycle` lack `busy` and `try/catch` guards).
  - `web/src/components/ZoomWindow.svelte:47-67, 108-137`, `web/src/App.svelte:445, 476-481, 1050-1055`: Cancelling a study leaves a permanent `"Study cancelled."` error on open `ZoomWindow`s because `studyKey === 0` returns early without clearing `err`; blank/inverted `x_min`/`x_max`/`y_min`/`y_max` inputs are not sanitized before sending to Rust.
  - `web/src/components/PlotCanvas.svelte:156-170, 193`: `onpointercancel={onPointerUp}` triggers `onclickpoint` on cancelled touches/gestures when `!moved`.
  - `web/src/App.svelte:138, 495, 1324`, `web/src/components/PlotToolsPanel.svelte:145`: `isoVfIndex` is not clamped/reset on example switch or VF removal; clearing limit cycles leaves `lastLcSearch` stale in `ReturnMapPlot`.
  - `web/src/lib/mathLatex.ts:82-85`: Multiplication regex strips `\cdot` before `\frac` (since `\frac` starts with `\`), rendering `2 * 1/3` as `2 \frac{1}{3}`.

---

## 5. Structural & Codebase Technical Debt

1. **Dead/diverged TypeScript exporter (`web/src/lib/exportSvg.ts`):** `sceneToSvg` and `exportCanvasPng` (~350 lines) are unused in production (all exports go through `p4-export` WASM; only `triggerDownload` is imported by `App.svelte`) and have already drifted from `crates/p4-export/`. Meanwhile `web/src/lib/renderer.ts` duplicates projection/marker/arrow geometry from `crates/p4-export/src/geometry.rs`.
2. **`web/src/App.svelte` remains a 1,578-line god-component:** Despite `docs/next-steps-plan.md` marking decomposition complete, `App.svelte` still owns ~1,170 lines of `<script>` (55+ reactive variables, worker orchestration, persistence, updater, exports, undo, shortcuts) and 234 lines of CSS.
3. **Unvalidated `localStorage` project hydration (`web/src/App.svelte:175-190`):** Does not deep-merge `defaultProject()` (unlike `web/src/lib/urlState.ts:42-55`), risking `TypeError` on older/partial stored JSON.
4. **Unused public configuration & palette fields:** `IntParams::branch_h_min` (`crates/p4-ode/src/integrator.rs:17`), `TraceConfig::newton_iters` (`crates/p4-curves/src/tracer.rs:29`), `StudyType::OnePoint` bounds (`crates/p4-analysis/src/study.rs:28-35`), and `ColorPalette::sep_center_{stable,unstable}` (`crates/p4-engine/src/project.rs:212-213`, `web/src/lib/types.ts:68-69`). Also `web/src/components/ViewPalettePanel.svelte:38-55` exposes only 15 of 25 palette keys, and `web/src/lib/types.ts:328` defaults `test_sep: true` vs `false` in `crates/p4-engine/src/project.rs:132`.
5. **Redundant symbolic / numerical work & hot-loop allocations:** Per-step `Poly2` derivative allocations inside Filippov sliding RHS (`crates/p4-ode/src/piecewise.rs:143-144, 165-166, 206-207, 252-253`); duplicate exact bivariate GCD recomputation in `Session::study` (`crates/p4-engine/src/session.rs:483-502`); Marching Squares refining all 4 cell edges instead of only crossing edges (`crates/p4-curves/src/tracer.rs:734-737`); duplicated chart crossing-event construction (`crates/p4-ode/src/orbits.rs:355-448` vs `462-620`); dead allocations/branches (`crates/p4-roots/src/bivariate.rs:289-290`, `crates/p4-roots/src/rur.rs:274`, `crates/p4-roots/src/univariate.rs:215-218`, `crates/p4-ode/src/separatrices.rs:9, 394-396`).
6. **P5 import, CLI & analysis parity gaps:** P5 `.inp` import silently drops per-VF study settings for `v_idx > 0` (`crates/p4-engine/src/inp.rs:437-446`); `compute_center_manifold_jet` ignores `config.test_sep` (`crates/p4-analysis/src/classify.rs:285-374`); `square_free_poly2_rbig` silently exits `MAX_PRS_STEPS` instead of returning `Err` (`crates/p4-poly/src/gcd.rs:441-460`); `rk78_step` lacks `Dop853Stepper`'s parameter sanitization (`crates/p4-ode/src/integrator.rs:42-60`); `p4` CLI ignores `--study-only` when paired with `--auto-portrait` and exits `2` on `--help`/`--version` (`crates/p4-tools/src/bin/p4.rs:265-274, 559-562`); `Singularity::WeakFocus::lyapunov_constants` stores `f64` instead of string/`MpFloat`.
7. **Disabled desktop CSP (`src-tauri/tauri.conf.json:24`):** `"csp": null` disables Content Security Policy in the Tauri WebView instead of pinning a minimal local/WASM policy.

---

## Related Docs

- [`docs/engineering-standards.md`](engineering-standards.md) — numerical rigor and regression standards.
- [`docs/next-steps-plan.md`](next-steps-plan.md) — post-v9.0 roadmap and feature tracks.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — completed v9.0.0 rewrite record.
- [`docs/development.md`](development.md) — workspace architecture, build commands, and release workflow.
