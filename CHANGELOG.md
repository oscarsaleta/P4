# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/2.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- **Extended singularity descriptions, blow-up transcripts, and sector diagrams** (`p4-poly`, `p4-analysis`, `p4-engine`, `web`, `docs/user-guide.md`, `docs/file-formats-and-ipc.md`, `docs/known-bugs-and-debt.md`):
  - Added ascending-order Taylor formatter `format_poly1_f64` in `p4-poly`.
  - Added `SingularityDetails` (attached to every `Singularity` variant) capturing Jacobians, eigenvalues, eigenvectors, translated/diagonalized/canonical vector fields, semi-elementary center-manifold reduced flow `u' = a_m u^m + ...`, arbitrary-precision `lyapunov_constants_exact` scientific strings (avoiding `f64` underflow), step-by-step `blowup_log` transcripts, and `full_blowup_trajectories` for infinite non-elementary singularities.
  - Added `blow_down_trajectory` (degree-truncated, `NaN`-safe), `SectorKind::{label, short_code}`, `Singularity::format_log_short`, and `Singularity::format_log_extended` — including blown-down `[x(t), y(t)]` invariant separatrices, consecutive hyperbolic/elliptic/parabolic sector listings, Poincaré–Bendixson index formulas, and the classic counterclockwise 5-line ASCII sector diagram (`dl1..dl5`) preserving the `{13..16}` wrap-around elliptic-sector fix.
  - Propagated `StudyResult::{fin_log_extended, inf_log_extended}` and `SingularityDto::{sectors, extended_details}` through `p4-engine` and `web/src/lib/types.ts`.
  - Added a **Short / Extended** segmented toggle alongside **Raw / Formatted** in `OutputPanel.svelte` (preserving monospace alignment for ASCII sector diagrams via `parseFormattedLogLines`), color-coded `H`/`E`/`P` sector sequence badges, and expandable per-singularity extended detail rows in the Singularities table.

### Fixed
- **Full-neighborhood sectors on infinite non-elementary singularities** (`p4-analysis`): `classify_inf_point` now retains the full-neighborhood `sectors` slice (matching `pb_index`) and stores `full_blowup_trajectories` in `SingularityDetails` while keeping `trajectories` filtered to `z2 > 0` for plotting.

## [9.3.0] - 2026-12-29

Minor feature release introducing per-singularity, one-by-one separatrix stepping and inspection, along with clearer study zero-tolerance labeling and automatic multiprecision working digits.

### Added
- **Per-singularity, one-by-one separatrix computation** (`p4-ode`, `p4-engine`, `p4-wasm`, `web`, `docs/user-guide.md`, `docs/file-formats-and-ipc.md`):
  - Added `SeparatrixSource`, `SeparatrixBranchDesc`, `list_singularity_branches`, and `plot_single_separatrix` in `p4-ode` (recording `branch_index` and effective `epsilon` on `SeparatrixTrace`), relaxed `find_blowup_exit_parameter` bounds for large `epsilon` overrides on degenerate systems (e.g. `ex02.inp`), and deduplicated junction points when stitching/continuing traces.
  - Added `SeparatrixBranchInfo`, `SeparatrixUpdateDto`, optional `OrbitDto::{sing_index, branch_index}`, and `Session::{list_singularity_branches, plot_single_separatrix, continue_separatrix_branch, remove_separatrix_branch}` in `p4-engine` and `p4-wasm`; updated `plot_singularity_separatrices` to replace existing traces per singularity and recompute saddle connections.
  - Added a **Selected Singularity Separatrix Inspector** in `PlotToolsPanel` (opened via **Pick Sep.** on the canvas or a **Sep.** button in the Singularities table) with live branch status/stop-reason badges, gold `selected_sep` highlighting across main and Zoom Views, per-branch `Epsilon` input, quick RK7(8) overrides (`h_max`, `max pts`, `tol`), and **Start / Re-integrate**, **Continue**, **Select Next**, **Integrate Next**, **Remove**, and **Plot All for Point** actions.

### Changed
- **Study zero-tolerance label and automatic working digits** (`p4-analysis`, `p4-engine`, `web`, `docs/user-guide.md`, `docs/file-formats-and-ipc.md`):
  - Renamed `Precision` in `StudySettingsPanel` to **Zero tol. (`10⁻ⁿ`)** with a descriptive tooltip (keeping default `study.precision = 8` and preserving the JSON schema key), and hid the `Precision0` / working digits input while always forcing automatic `MpFloat` working precision (`precision0 = 0`, i.e., `max(2 * precision + 20, 40)`) in `to_study_config`.
  - Updated `docs/user-guide.md` and `docs/file-formats-and-ipc.md` to match.

## [9.2.2] - 2026-12-27

Patch release introducing high-contrast P4 Classic color palettes and palette persistence, degenerate infinity styling, per-degree center-manifold dust pruning and eigenvector hardening, and topological forward parameter reference resolution.

### Added
- **High-contrast P4 Classic color palette, degenerate infinity styling, and palette persistence** (`p4-ode`, `p4-engine`, `p4-export`, `web`, `docs/file-formats-and-ipc.md`, `docs/user-guide.md`):
  - Replaced colliding default colors with **P4 Classic Light** and **P4 Classic Dark** palettes matching classic P4 (`v7.0.1`) semantics (e.g., green light-mode / yellow dark-mode orbits distinct from royal-blue stable separatrices, green saddles and centers, magenta saddle-node triangles, crimson unstable nodes/separatrices, cyan/amber center separatrices, and darkened light-mode GCF/arbitrary curves for legibility on white exports).
  - Added `selected_sep`, `weak_focus_unknown`, and `degenerate_inf` default-backed palette keys (plus `#[serde(alias = "saddle_node")]` on `semi_elementary`) and propagated `SeparatrixKind` / `PolylineDto::sep_kind` (`"stable"`, `"unstable"`, `"center_stable"`, `"center_unstable"`) from `p4-ode` through `p4-engine`, Canvas 2D, and all `p4-export` formats.
  - Styled semi-elementary triangles by subtype (`stype1`: saddle-node magenta, unstable node red, saddle green, stable node blue), undetermined weak foci in foreground color, and the Poincaré circle at infinity in `degenerate_inf` at full opacity and thicker stroke when `study.sing_inf === true` (with corresponding legend entries in Canvas and SVG/PDF/TikZ/PNG exports).
  - Expanded `ViewPalettePanel` to expose all 28 palette keys across 4 groups with **P4 Classic Light** / **P4 Classic Dark** / **Reset** presets and **Save Palette (.json)** / **Load Palette (.json)**, persisting custom user palettes in `localStorage` (`p4-web-user-palette-v1`) across built-in example loads and `.inp` imports while auto-migrating unmodified v9.2 default palettes.

### Fixed
- **Center-manifold per-degree dust pruning and eigenvector conditioning** (`p4-analysis`, `docs/mathematics.md`): extracted `compute_center_manifold_series` (shared by `compute_center_manifold_jet` and `center_manifold_blow_up`) to finalize and check each reduced degree as soon as higher-order substitutions can no longer affect it, using a per-degree dust threshold anchored to the initial vector-field scale, `StudyConfig::precision`, and the accumulated substitution scale at that degree so rapid high-order growth of `lambda_k` cannot mask a genuine low-degree leading term (fixing `AA16.inp` saddle-node misclassification and Poincaré–Hopf failure); also hardened `eigenvector_2x2` to select the larger-norm row and form its orthogonal unit vector without dividing by a near-zero component.
- **Forward parameter references in expression resolution** (`p4-poly`, `p4-engine`): added `resolve_params` using Kahn's topological sort and wired `parse_vf_spec` to use it so parameters can reference other parameters defined later in the list (such as `l2 = l4+1` before `l4 = (l3^2+1)/4`), while preserving original parameter order, exact rational/numeric promotion, and reporting circular dependencies with the cycle path.

## [9.2.1] - 2026-12-26

Bug-fix and stability patch release hardening polynomial parsing, bivariate and univariate root finding, singularity analysis, DOP853/Filippov ODE integration, publication exports, legacy `.inp` import, desktop save filters, and web UI state synchronization.

### Fixed
- **Parameter scrubbing `busy` coordination and overlay reset** (`web`): `refreshAfterParamChange` now coordinates with `busy` and defers queued scrubs until idle, cancels pending scrubs on manual study/cancel/load/import, clears stale `arbitraryCurves`, `isoclines`, drafts, and hover state after replacing the backend `Session`, and rebuilds `undoHistory` to match re-integrated orbits and limit cycles.
- **Overlay undo history and orbit seed synchronization** (`web`): extracted `overlayHistory.ts` helpers so bidirectional (`'both'`) orbits store 1-to-1 `{ x, y, dir }` seeds, sidebar Undo for curves/isoclines removes matching `undoHistory` entries, `runAutoPortrait` clears stale `'orbit'` undo entries, and `undoOrbit`/`undoLimitCycle` now guard `busy` and handle worker errors cleanly.
- **ZoomWindow cancellation error clearing and view-bound sanitization** (`web`): cancelling a study now clears stale `"Study cancelled."` errors and bumps request sequencing in `ZoomWindow.svelte`, and a shared `sanitizeViewSettings` / `parseBoundInput` helper sanitizes blank, non-finite, inverted, or degenerate view bounds in both `ZoomWindow` and `App.svelte`.
- **Isocline VF index clamping and return map clearing** (`web`): `isoVfIndex` is now reset on example/file/hash loads, adjusted when a vector field is removed, clamped before `computeIsoclines`, and bounded via `max` in `PlotToolsPanel.svelte`; clearing limit cycles also clears `lastLcSearch` so `ReturnMapPlot` hides immediately.
- **PlotCanvas cancelled pointer gestures** (`web`): `onpointercancel` now clears drag state and releases pointer capture without firing `onclickpoint`, preventing unintended orbit/limit-cycle seeds on cancelled touch gestures.
- **LaTeX multiplication before fractions** (`web`): `exprToLatex` now preserves explicit `\cdot` before `\frac{...}{...}` so expressions like `2 * 1/3` render as `2 \cdot \frac{1}{3}` instead of `2 \frac{1}{3}`.
- **Desktop save dialog filters for PDF and LaTeX/TikZ** (`src-tauri`): `save_file` now registers file-extension filters for `.pdf` and `.tex` alongside `.json`, `.svg`, and `.png`.
- **View-bound validation and arbitrary-curve study guard** (`p4-engine`): `validate_view` now rejects inverted or degenerate bounds (`x_min >= x_max` or `y_min >= y_max`), and `Session::compute_arbitrary_curve` now returns `EngineError::NotStudied` before `study()` instead of evaluating against empty parameters.
- **Legacy `.inp` validation and final curve `numPoints` lookahead** (`p4-engine`, `p4-wasm`, `p4-tools`): `import_inp` now rejects zero `p`/`q` weights, `num_vf == 0`, and non-finite floats (`NaN`/`inf`), avoids misreading `numParams` as `num_points` when the final P5 separating curve omits `numPoints`, and validates imported projects through `Session::new` in `import_inp_json` and `p4 convert`.
- **PNG pixel budget guard** (`p4-export`): `render_png` now enforces `MAX_PNG_PIXELS` (`33,554,432` px) with checked multiplication before allocating the canvas buffer, returning `ExportError::InvalidDimensions` instead of OOM-aborting on `wasm32` at extreme `width × height × png_scale` settings.
- **Multi-row export legend layout** (`p4-export`): SVG, PDF, TikZ, and PNG exports now wrap legend entries across multiple rows via `layout_legend` and expand the footer height automatically, preventing right-margin overflow on 11-entry piecewise scenes and narrow exports.
- **TikZ title comment escaping** (`p4-export`): `render_tikz` now strips `\r` and `\r\n` alongside `\n` in title comments so carriage returns cannot terminate TeX `%` comments.
- **SVG palette color validation** (`p4-export`): `render_svg` now validates palette hex strings via `Rgb::from_hex` consistently with PDF, TikZ, and PNG exporters.
- **Flow arrow placement across non-finite gaps** (`p4-export`): `flow_arrow_triangles` now splits polylines at non-finite vertices (matching `split_screen_runs`) and shares the 64-arrow cap across runs, preventing arrows from bridging across `NaN`/`Inf` breaks.
- **Limit-cycle backward Floquet fallback** (`p4-ode`): `inspect_limit_cycles` now runs the backward Poincaré-return Floquet fallback on both `dir = +1` and `dir = -1` passes whenever forward perturbations escape, preventing strongly repelling limit cycles from being misclassified as stable.
- **Tangential Filippov pseudo-equilibrium detection** (`p4-ode`): sliding-mode pseudo-equilibrium detection now checks the sign of the tangential speed `v · T` (with `T = (-h_y, h_x) / |∇h|`) instead of `v_cur · v_next <= 0`, preventing false stops on tightly curved sliding manifolds when a step bends `>= 90°`.
- **Exact piecewise boundary crossing nudge** (`p4-ode`): `integrate_orbit` now falls back to the normalized outgoing vector field direction (and then the incoming step direction) when a step lands exactly on a separating curve (`alpha == 1.0`, `ev.point == next_y`), avoiding zero-length nudges and duplicate crossing events.
- **Sphere projection overflow and PL radius relative precision** (`p4-ode`): `r2_to_psphere` and chart-to-sphere projections now normalize with `hypot` instead of squaring coordinates (preventing overflow past `1.34e154`), and `solve_pl_radius` uses an overflow-safe analytic bracket with a relative stopping criterion so large Poincaré–Lyapunov coordinates stay accurate.
- **Numeric `MpFloat` partial-mode charts and Hamiltonian consistency** (`p4-poly`, `p4-analysis`): `study_vector_field_mpf` now computes Poincaré and Poincaré–Lyapunov charts in `FiniteOnly`/`OnePoint` modes (matching `study_vector_field_rbig`), and uses `Poly2::<f64>::hamiltonian_approx` with the same divergence tolerance as `analyze_bendixson_dulac_f64` so `is_hamiltonian` and `hamiltonian_expr` agree.
- **Poincaré–Lyapunov `sing_inf` detection and factoring** (`p4-poly`, `p4-analysis`): `pl_charts` now detects a line of singularities at infinity (`z2 = 0`) across all four charts, factors out `z2` (and `r` in cylinder coordinates when divisible), exposes `PlCharts::sing_inf`, and classifies desingularized equator singularities in both exact `RBig` and numeric `MpFloat` infinite studies.
- **Infinite singularity classification finiteness guard** (`p4-analysis`): `classify_inf_point` now rejects non-finite `x0`, `l1`, `b`, `l2`, and overflowing saddle/node eigenvalue ratios with `AnalysisError::NonFinite` instead of falling through to a stable node.
- **Expression parser unary and power depth limit** (`p4-poly`): `Parser::parse_unary` now parses unary `+`/`-` chains iteratively while enforcing `MAX_DEPTH` alongside `Parser::parse_power`, preventing stack overflows on deeply nested expressions like `----...1` or `2^2^...1`.
- **Canvas flow-arrow viewport clipping and cap** (`web`): `collectFlowArrowsForSubPath` now Liang–Barsky clips segments to `[-40, width + 40] × [-40, height + 40]` and caps arrows at `64` per subpath (matching `p4-export`), preventing UI freezes under deep zoom or large plane/chart coordinates.
- **Parameter slider pinned bounds** (`web`): `ParameterSliders.svelte` now initializes and pins inferred slider bounds per parameter key via `reconcilePinnedBounds`, preventing Play mode from diverging exponentially and dragging from jumping across powers of 10.
- **Piecewise region synchronization in web UI** (`web`): adding/removing separating curves or removing vector fields now synchronizes `vf_regions` and `curve_regions` sign columns and indices (resolving the persisting `deleteSeparatingCurve` bug class), parses empty sign strings to `[]`, clamps VF/curve index inputs, and adds a **Curve Region Sign Assignments** editor.
- **Default export camera validation** (`p4-export`): `ExportOptions::resolve` now validates non-disc `view` bounds and validates the resolved camera identically for both explicit and default cameras (with overflow-safe midpoints in `ExportCamera::default_for`), preventing `NaN`/`inf` output in SVG, PDF, TikZ, and PNG exports.
- **PNG rasterizer off-screen `i32` overflow** (`p4-export`): `Canvas::fill_circle`, `draw_text`, `fill_rect`, and `fill_poly` now guard finiteness and clip bounding boxes in `f64` before casting to `i32` (with checked pixel offsets in `draw_text`), eliminating panics and coordinate wrap under deep zoom/pan.
- **Multi-line P5 `.inp` parameter expression parsing** (`p4-engine`): `read_expr_items` now rejects operator-containing token lists and uses structural lookahead (`ParamLabels` vs. `VfParams`) so spaced multi-line expressions like `"1 / 2"` followed by `"3"` or `"sqrt(2)"` are no longer mis-split.
- **Singularity index preservation in piecewise systems** (`p4-engine`): `plot_all_separatrices` and `auto_portrait` now remap `sing_index` and `SaddleConnection::{from_sing, to_sing}` back to original `self.singularities` indices after filtering virtual singularities, and `plot_singularity_separatrices` stamps `sing_index` consistently.
- **Overridden view projection in `Session` methods** (`p4-engine`): `Session` now passes a `CompiledSystem` matching the overridden `ViewSettings` projection via `compiled_for_comp` into `p4-ode` across `auto_portrait`, `inspect_limit_cycles`, `find_limit_cycles_in_space`, orbits, separatrices, and direction fields.
- **ODE validation and panic-hazard guards** (`p4-ode`): added `IntParams::validate()` and `CompiledSystem::compile` shape/weight checks, replaced unchecked `.len() - 1` indexing with safe lookups, guarded `SpatialGrid` against `i32` overflow on escaping Plane-view orbits, and guarded `solve_pl_radius` / `chart_to_sphere` against `p == 0` / `q == 0` underflow.
- **Non-elementary blow-up separatrix marching** (`p4-ode`): `plot_singularity_separatrices` now brackets and bisects `t_exit` along `traj.sep` via `find_blowup_exit_parameter` and marches 40 points cleanly to `epsilon` (matching saddle and semi-elementary branches) instead of stalling under a hardcoded 500-step DOP853 budget.
- **Filippov secondary curve crossing and exit side** (`p4-ode`): when a sliding trajectory crosses a secondary separating curve `h_2 = 0`, `integrate_orbit` now advances past `h_2 = 0` along the sliding tangent before probing adjacent regions, chooses the exit side from the Lie-derivative sign instead of hardcoded `+grad(h_1)`, and updates Poincaré/PL cylinder state consistently.
- **Piecewise limit-cycle return-map crossings** (`p4-ode`): `poincare_return` now stops at `ev.point`, checks for pre-crossing Poincaré section intersections, accumulates only the partial physical time, and nudges slightly into `ev.to_region` instead of committing the old-VF step `next_y`, eliminating `O(h)` discontinuities that broke Brent refinement and Floquet multipliers.
- **Auto Portrait backward orbit orientation, jumps, and crossings** (`p4-ode`): `compute_auto_portrait` now negates `dir` on reversed backward points so flow arrows stay chronologically consistent, preserves `connected = false` jump breaks across reversal, and merges reversed backward piecewise crossings with swapped regions.
- **Separatrix GCF sign orientation** (`p4-ode`): `plot_singularity_separatrices` now flips separatrix stability and integration direction when `use_original_vf = true` and `G < 0`, preventing separatrices from integrating back into the singularity, and `continue_separatrix` now honors `last.dir`.
- **Blow-up divisor root tolerance scaling** (`p4-analysis`): `real_roots_sorted_f64` now scales `res_tol` directly with `max_c` instead of `max_c.max(1.0)`, preventing spurious real roots on unnormalized vector fields with small coefficients (`< 1e-8`).
- **Univariate-`P` bivariate residual verification** (`p4-roots`): the `p.degree_y() == 0` irrational-root branch in `solve_bivariate_rbig` now strips cancellation noise, polishes candidates via 2D Newton, and checks `|P|`/`|Q|` residuals before accepting, eliminating spurious huge solutions when `Q`'s leading `y`-coefficient vanishes at an irrational `x` root.
- **Bivariate irrational fiber recovery** (`p4-roots`): `solve_bivariate_with_shear` now strips cancellation noise when evaluating substituted polynomials at irrational `u` roots and gathers candidates from `qs_y` when `ps_y` drops degree, recovering all roots on vanishing fibers such as `(x^2 - 2)^2 (y - 1) = 0, (y^2 - 3)^2 (x - 1) = 0`.
- **Krawczyk overflow, 1-ULP boxes, and `Interval::mul` NaN propagation** (`p4-roots`): `Interval::mul` now propagates `NaN` instead of swallowing `0 * Inf`, and `solve_bivariate_krawczyk` subdivides on non-finite interval evaluations and routes un-splittable 1-ULP boxes to leaf candidate evaluation.
- **Aberth–Ehrlich overflow detection** (`p4-roots`): `real_roots_aberth_f64` and `real_roots_aberth_mpf` now detect monic normalization overflow and skipped/non-finite root updates, returning `Err(RootsError::ConvergenceFailed)` instead of silently exiting with `Ok(vec![])`.

## [9.2.0] - 2026-12-26

Minor feature release completing the post-v9.0 modernization roadmap: pure-Rust publication exports (`p4-export`), expanded `p4` CLI (`render`/`batch`), DOP853 integrator with FSAL & dense output, full Filippov sliding-mode integration, Krawczyk/RUR bivariate root solvers, singular-point curve branch following, Criterion benchmarks & optional `rayon` parallelism, KaTeX typesetting, shareable URLs, desktop update checker, UI refinements, and P0 stability fixes.

### Added
- **KaTeX chart expressions & Canvas 2D batching evaluation** (`p4-analysis`, `web`, `docs/development.md`, `docs/mathematics.md`): emits transformed infinity chart ODEs (`U1`, `V1`, `U2`, `V2` in `(z1, z2)`) into `inf_log`, formats scientific notation and chart equations cleanly with KaTeX in light and dark themes, batches direction-field rendering to 2 draw calls total and flow arrows to 1 fill per polyline, avoids redundant HiDPI canvas backing-store reallocations during pan/zoom, and documents Chromium 60-frame benchmark results, `web/dist` bundle/PWA font precaching checks, and the decision to stay on Canvas 2D.
- **Criterion benchmark suite, optional `rayon` parallelism & fused Horner evaluation** (`p4-poly`, `p4-ode`, `p4-roots`, `p4-curves`, `p4-engine`, `p4-tools`, `justfile`, `docs/engineering-standards.md`, `docs/mathematics.md`): added `#![forbid(unsafe_code)]` SIMD-friendly `CompiledVf2` (`eval_pair`, `eval_batch_4`) with `f64::mul_add` wired into `CompiledSystem` (1.8×–7.7× faster polynomial eval), opt-in `parallel` feature using `rayon` for limit-cycle sweeps (5.29×), separatrices (1.88×), and curve quadtrees (up to 3.13×) while keeping `p4-wasm` thread-free, and Criterion harnesses across `p4-poly`, `p4-ode`, `p4-roots`, and `p4-curves`.
- **Singular-point branch following in `p4-curves`** (`p4-curves`, `docs/mathematics.md`): detects nodal, cuspidal, and tacnodal self-intersections (`F = 0, ∇F = 0`) via exact-Hessian Newton with damped Levenberg–Marquardt fallback (`find_singular_points_f64`), resolves local exclusion-disk branches using tangent and vector-curvature matching, traces half-branches inward to the singularity, and splices them into continuous curves with tangent-aware segment stitching.
- **Krawczyk interval Newton subdivision & exact RUR bivariate solvers** (`p4-roots`, `docs/mathematics.md`): added outward-rounded IEEE-754 interval arithmetic (`next_up_f64`/`next_down_f64`, MSRV 1.80 safe) and 2D Krawczyk branch-and-prune isolation (`solve_bivariate_krawczyk`, `solve_bivariate_mpf_in_box`) for high-degree systems, plus exact Rational Univariate Representation (`compute_rur_rbig`, `solve_bivariate_rur_rbig`) with D5 dynamic splitting over `Q[u]/(f(u))`.
- **Full Filippov sliding-mode integration** (`p4-ode`, `p4-engine`, `docs/mathematics.md`): implemented attracting sliding (forward) and escaping (backward) trajectory integration along switching manifolds using the Filippov convex-combination vector field `f_S` with bounded gradient-Newton manifold projection, dense-output Brent fold/tangency exit (`FilippovMode::Tangent`), secondary curve transition handling, and pseudo-equilibrium termination (`StopReason::HitPseudoEquilibrium`, mapped in `p4-engine` scene DTOs).
- **DOP853 adaptive integrator with FSAL & 7th-order dense output** (`p4-ode`, `docs/mathematics.md`): implemented Dormand–Prince 8(5,3) (`Dop853Stepper`, `DenseOutput`) with Hairer–Nørsett–Wanner's combined 5th/3rd-order error norm, FSAL stage reuse (reset cleanly on chart/region/direction changes), and 7th-order continuous dense output (with 4th-order cubic Hermite fallback) for switching-manifold crossing localization and Poincaré section return-map refinement.
- **Cross-platform desktop update checker** (`src-tauri/`, `web/`, `docs/user-guide.md`): checks GitHub Releases for newer stable versions on desktop startup (throttled to once every 24 hours, silent when offline) and manually via **About → Check for Updates**, displaying a top-bar update badge, release notes, per-OS install hints, version skipping, and direct installer download links for macOS (`.dmg`), Windows (`.exe`/`.msi`), and Linux (`.AppImage`/`.deb`) validated against the official P4 GitHub repository URL.
- **Pure-Rust `p4-export` crate & publication exports** (`p4-export`, `p4-wasm`, `web/`): immutable `#![forbid(unsafe_code)]` scene-graph exporter emitting vector **SVG**, vector **PDF 1.4**, **TikZ/PGFPlots**, and HiDPI **PNG** (with Liang–Barsky viewport clipping and pure-Rust RFC 1951 fixed-Huffman RLE PNG encoding), wired into `p4-wasm` and the web toolbar.
- **Expanded `p4` CLI (`render` & batch `study`)** (`p4-tools`, `justfile`, `docs/standalone-tools.md`): added `p4 render <file.json|.inp> -o <out.svg|pdf|tex|png>` (with layout, legend, flow-arrow, direction-field, and auto-portrait flags) and `p4 study --batch <dir|manifest.json>` (alias `p4 batch`) for scripted regression pipelines.
- **KaTeX math rendering** (`web/`): renders vector field previews, separating curves, Hamiltonian `H(x, y)`, Bendixson–Dulac divergence, Poincaré–Hopf index sums, and study logs with KaTeX in both light and dark themes (with a Formatted/Raw log toggle and automatic PWA precaching of bundled KaTeX fonts).
- **Shareable URL-hash project state (`#p4=...`)** (`web/`, `docs/user-guide.md`): encodes compact default-stripped projects using `deflate-raw` compression (`#p4=z1.` with `#p4=j1.` fallback) via a **Share** button, and hydrates shared URLs on load and `hashchange` without any backend server.
- **Expanded built-in example library** (`p4-engine`): added 6 canonical systems — Takens–Bogdanov (Nilpotent Blow-up), Kukles Cubic Weak Focus, Liénard System on Poincaré–Lyapunov `(1, 2)`, Hamiltonian with GCF Factor, Dicritical Star Singularity, and Piecewise Filippov Sliding-Mode.
- **Singularity hover-linking & keyboard shortcuts** (`web/`, `docs/user-guide.md`): bidirectional hover highlighting between rows in the Singularities table and markers on the main canvas and Zoom Views, plus keyboard shortcuts (`1`–`6` tool modes, `R` reset view, `Cmd/Ctrl+Z` overlay undo, `A` Auto Portrait, `F` direction field, `?` Help, `Esc` reset/close).
- **Playwright end-to-end browser test suite** (`web/`, `.github/workflows/ci.yml`, `justfile`, `docs/development.md`): added 7 Chromium E2E tests covering real WASM loading, study execution, examples & KaTeX, interactive tools/shortcuts/hover/zoom, theme persistence, `#p4=` sharing, SVG/PDF/TikZ/PNG downloads, and offline PWA service worker caching, integrated into CI.
- **Expandable output & plot panels** (`web/`, `docs/user-guide.md`): double-click a Singularities / Finite Log / Infinite Log tab or use the new diagonal-arrow button right of **Raw** to expand the output panel to full height (hiding the plot), and use the matching button beside **Reset view** to expand the plot (hiding the output panel); icons switch to inward arrows when expanded and `Esc` restores the default layout.

### Changed
- **Single-row plot toolbar with Export dropdown** (`web/`, `docs/user-guide.md`): moved SVG, PDF, TikZ, and PNG export actions, the **Include legend** toggle, and PNG resolution selection (`1×`, `2×`, `3×`) into an accessible, viewport-aware **Export** popover menu so all plot toolbar controls fit on a single row on desktop viewports and stay within narrow mobile screens.
- **Compact theme toggle button** (`web/`, `docs/user-guide.md`): replaced the segmented three-button theme switcher with a single compact animated square icon button at the rightmost end of the top bar, defaulting to **Auto** (half-light/half-dark) and cycling through **Dark**, **Light**, and **Auto** on click.
- **Component decomposition of `web/src/App.svelte`** (`web/`): refactored the monolithic `App.svelte` into 8 focused Svelte 5 components (`TopBar`, `EquationEditor`, `PiecewiseEditor`, `StudySettingsPanel`, `PlotToolsPanel`, `ViewPalettePanel`, `PlotToolbar`, `OutputPanel`) with shared layout utilities in `web/src/app.css`.
- **Unified WASM export pipeline** (`web/`): switched browser SVG and PNG downloads to the shared `p4-export` WASM crate alongside new PDF and TikZ exports for identical publication output across browser, desktop, and CLI.

### Fixed
- **Canvas 2D pan/zoom frame drops** (`web/`, `docs/development.md`): switched immutable worker scene DTOs and camera state to `$state.raw` to eliminate Svelte 5 proxy overhead, grouped polylines and flow arrows into batched draw calls per style, and added inlined projection with sub-pixel (`0.75 px`) vertex decimation (bringing dense portrait pan/zoom to the 60 Hz frame-time floor).
- **Desktop save dialog deadlock** (`src-tauri/`): converted the Tauri `save_file` command to `async fn` using the non-blocking `dialog.save_file(...)` callback over `tauri::async_runtime::channel` and `spawn_blocking` for disk writes, eliminating the main UI thread deadlock when saving projects or exporting figures.
- **DOP853 error-norm overflow acceptance** (`p4-ode`): mapped non-finite `err5_sq`, `err3_sq`, or `denom` values to `f64::INFINITY` instead of `0.0` and avoided premature overflow in `(2.0 * denom).sqrt()`, ensuring divergent steps shrink `h` or return `Err(OdeError::NonFinite)` rather than being silently accepted and enlarged by `MAX_FACTOR`.
- **Antipodal jump sign & flow direction on `sing_inf` systems** (`p4-ode`): corrected the Poincaré antipodal sign flip across a line of singularities at infinity to `(-1)^(d - 2 + g_eff) = -dir_vec_field * (-1)^g_eff` (accounting for the prior `z2` division and odd-degree GCF factors under `use_original_vf`) and negated `dir_i8`/`dir_sign` on sign reversal, preventing infinite chart ping-pong and reversed downstream flow arrows.

## [9.1.0] - 2026-12-25

Minor feature release adding interactive bifurcation exploration, Auto Portrait, flow visualization, Filippov piecewise styling, qualitative diagnostics, and a formalized mathematical reference.

### Added
- **Interactive parameter sliders & bifurcation explorer** (`web/`): per-parameter min/max/step sliders, play/pause animation, and debounced live re-study and overlay refresh for exploring bifurcations in real time.
- **Auto Portrait & saddle connection detection** (`p4-ode`, `p4-engine`, `web/`): one-click global orbit seeding (Jobard–Lefer style) combined with all separatrices, plus automatic candidate homoclinic/heteroclinic saddle connection detection.
- **Direction field (quiver) & trajectory flow arrows** (`p4-engine`, `web/`): optional normalized direction field overlay on Poincaré, Poincaré–Lyapunov, and planar views, plus directional flow arrowheads on orbits, separatrices, and limit cycles across the main canvas, zoom windows, and SVG exports.
- **Limit cycle period reporting & Poincaré return map inspector** (`p4-ode`, `p4-engine`, `web/`): reports period `T` alongside Floquet multiplier `μ` for detected limit cycles and renders an interactive 1D return displacement plot (`g(s) = P(s) - s`) along the transverse Poincaré section.
- **Compactified Poincaré / Poincaré–Lyapunov limit cycle sections** (`p4-ode`, `p4-engine`, `web/`): extends limit cycle search so transverse Poincaré sections can cross the outer compactified charts rather than operating strictly in finite ℝ².
- **Filippov piecewise visualization & boundary points** (`p4-analysis`, `p4-engine`, `web/`): distinct canvas and SVG styling for crossing, sliding, and escaping segments along separating curves, plus detection, classification, and display of pseudo-equilibria and fold/tangency points (`∇h · f± = 0`).
- **Exact Hamiltonian `H(x, y)` & Bendixson–Dulac divergence diagnostics** (`p4-poly`, `p4-analysis`, `p4-engine`, `web/`): recovers the exact symbolic Hamiltonian polynomial when `∂P/∂x + ∂Q/∂y ≡ 0` and checks divergence sign constancy (`div(P, Q) = ∂P/∂x + ∂Q/∂y`) to certify non-existence of limit cycles.
- **Poincaré–Hopf index sum verification** (`p4-analysis`, `p4-engine`, `web/`): computes and displays the topological index sum (`∑ ind(p) = 2` on the Poincaré sphere S², accounting for antipodal pairing) as an automatic sanity check after every study.
- **Theme switcher & version build tooltip** (`web/`, CI): persistent light/dark/auto UI theme switcher with adaptive high-contrast dark plot palette (preserving custom user colors), plus a version badge tooltip displaying the build commit SHA and timestamp.
- **Curve undo, orbit continuation & integration guards** (`p4-engine`, `p4-wasm`, `web/`): undo actions for arbitrary implicit curves and isoclines, continuation of the most recent orbit from its terminal point, and strict validation guards on positive/finite integration parameters (`h_min`, `h_max`, `step_size`, `tolerance`, `branch_h_min`, `max_points`).
- **Post-v9.0 roadmap** (`docs/next-steps-plan.md`): tracks deferred modernization items and post-v9.0 feature tracks.

### Changed
- **Formal mathematical reference** (`docs/mathematics.md`, `README.md`): rewrote `docs/mathematics.md` into a 15-section formal mathematical justification and technical reference covering all foundational methods and post-v9.0 diagnostics with theorem statements, exact formulas, sign/tolerance conventions, soundness guarantees/limitations, source-file mappings, and 42 primary literature citations; added a researcher-facing link section in `README.md`.

### Fixed
- Corrected the documented Poincaré–Lyapunov display annulus projection formula in `docs/mathematics.md` to match `plsphere_to_annulus` / `annulus_to_plsphere` in `crates/p4-ode/src/charts.rs`.
- Fixed GitHub MathJax compatibility and GFM math escaping/fenced block formatting across `docs/*.md` (including replacing disallowed `\operatorname` macros).

## [9.0.0] - 2026-12-24

Major rewrite replacing the legacy C++/Qt5 + Maple desktop application with a pure-Rust engine, native CLIs, and a Svelte 5 + TypeScript + WebAssembly static web application.

### Added
- **Pure-Rust symbolic & numerical workspace** (`#![forbid(unsafe_code)]` across all math/IO crates, `dashu` multiprecision, zero external CAS or GMP/MPFR deps):
  - `p4-poly`: expression parser, exact/numeric polynomials, univariate/bivariate GCD, Yun square-free decomposition, Bareiss Sylvester resultant, Poincaré & Poincaré–Lyapunov chart transforms.
  - `p4-roots`: univariate Sturm sequence isolation + Aberth–Ehrlich polishing and bivariate Sylvester resultant real root solvers.
  - `p4-analysis`: Lyapunov constant DP solver, in-process separatrix validator, finite/infinite singularity classification, monotone-chain Newton-polygon quasi-homogeneous blow-up, and single-VF study orchestrator.
  - `p4-curves`: adaptive quadtree + Marching Squares + exact-gradient Newton implicit curve tracer (with square-free decomposition for even-multiplicity factors).
  - `p4-ode`: typed `SpherePoint` compactifications, Fehlberg RK7(8) integrator, Brent root-finder, orbits, separatrices, Brent/Floquet limit cycles, and piecewise Filippov crossings.
  - `p4-engine`: WASM-safe JSON v1 project schema, legacy P4/P5 `.inp` importer (including spaceless region lines), 6 built-in canonical examples, and stateful `Session`.
  - `p4-wasm`: thin `wasm-bindgen` bindings over `p4-engine` for browser Web Workers.
  - `p4-tools`: native `p4` CLI (`study`, `convert`) alongside drop-in `lyapunov`, `lyapunov_mpf`, and `separatrice` CLIs.
- **Svelte 5 + TypeScript + WebAssembly web app (`web/`)**:
  - Runs locally in a Web Worker (no backend server).
  - HiDPI Canvas 2D phase portrait renderer with Poincaré / PL `(p, q)` annulus, planar/chart views, legacy singularity symbols & colors, pan & zoom, and synchronized secondary zoom windows.
  - Interactive tools: orbits (click/manual), separatrices (all/pick), arbitrary implicit curves, isoclines (including vertical nullcline `P = 0`), limit cycle search with Floquet multiplier display, palette customization, JSON save/load, legacy `.inp` import, and `localStorage` autosave.
  - Vector **SVG** (optional legend) and high-DPI **PNG** (1×/2×/3×) export.
  - Offline **PWA** support (web app manifest, service worker, master `assets/icon.svg`, and rasterized app icons).
  - Native `<dialog>` Help & About views and [`docs/user-guide.md`](docs/user-guide.md).
  - GitHub Actions CI (Rust across Ubuntu/macOS/Windows, `wasm-pack`, Svelte/Vitest) and GitHub Pages deployment workflow.
- **Desktop app & release packaging (`src-tauri/`, `.github/workflows/release.yml`)**: thin Tauri v2 desktop wrapper around `web/dist` with native Save dialogs, rasterized platform icons, and a cross-platform GitHub Release workflow.
- **Optional developer workflow (`justfile`)**: grouped, documented recipes for setup, running, building, testing, linting/CI, and cleanup (requires optional `just` CLI; all raw `cargo`, `wasm-pack`, and `npm` commands work without it).
- **Expanded automated tests**: property tests (`proptest`), golden mathematical benchmarks (Bautin foci/centers, cusp, Lotka–Volterra, Van der Pol, Filippov crossings), CLI/IPC error tests, native WASM shim tests, and Vitest renderer/SVG tests.

### Fixed
- Legacy `realroot.mpl`: duplicate `f[1]` output.
- Legacy `type.mpl`: `dir=-1`/`y=0` sign bugs and mislabeled `stype=5` stability.
- Legacy `weakfocus.mpl`: disk `sumtables/` dependency and `mpfr_get_d` underflow.
- Legacy `blowup.mpl`: missing `trf :=` assignments, wrap-around elliptic sector omission, and missing recursion cap.
- Legacy `infinity.mpl`: hardcoded `x+1` translation instead of `x+x0`.
- Legacy `math_charts.cpp`, `math_regions.cpp`, `math_orbits.cpp`, `math_numerics.cpp`, `math_desep.cpp`, `math_limitcycles.cpp`, and `P4InputVF.cpp` bugs documented in `docs/known-bugs-and-debt.md`.

### Removed
- Legacy C++/Qt5 GUI (`src-gui/`), Maple engine (`src-mpl/`), vendored `mpfr/`/`mpir/`, qmake build files, legacy packaging scripts, and `help/` (all preserved in git history).
- Legacy EPS, XFig, and JPEG exports (replaced by SVG and PNG).

## [8.0.1-beta] - 2018-07-20

Pre-release merging P4 and P5 into a single program.

### Added
- Piecewise planar differential equations, per-vector-field isoclines, and arbitrary curves plotted on top of the study.

### Changed
- Major C++/Qt modernization and memory-management overhaul.
- Minimum Qt version required: Qt 5.5.0.

### Removed
- Dropped the Boost library dependency.

### Fixed
- Bug from `v8.0.0-beta` that prevented computing arbitrary curves.

## [7.0.1] - 2017-11-15

### Added
- Plot background color selection (black default or white) and printed image color scheme selection (black or white).
- Boost library dependency to manage zoom-window persistence.

### Changed
- Expanded Save/Load into a `name.conf` file persisting window state/geometry, zoom windows, cached output, and finite/infinite results panels alongside parameters.
- Made the plot window adapt to toolbar size so buttons stay visible across OS themes.

### Removed
- Redundant *Parameters*, *Vector field*, and collapse buttons.

### Fixed
- Qt > 5.5 API compilation error introduced in `v7.0.0-beta`.

## [6.0.0] - 2017-10-04

### Added
- macOS platform support.

### Changed
- Low-level code cleanup and memory-management improvements.

## [5.0.0] - 2017-05-26

### Added
- Isocline plotting in the Plot window for any double-precision slope and `inf`, supporting multiple curves with individual or bulk deletion.

### Changed
- Changed arbitrary curves to a linked-list structure so multiple curves can be plotted and deleted individually or all at once.
- Repositioned *Terminate* and *Clear* buttons in the Output window so they no longer cover Maple output.
- Updated and compressed Help documentation and images.

## [4.0.0] - 2017-05-09

### Added
- Arbitrary curve plotting overlaid on phase portraits without interfering with separatrices or other structures.

### Removed
- Legacy Reduce code paths from executables (commented out in source), reducing binary size.

## [3.6.2] - 2017-04-26

### Changed
- Updated the authors list.
- Improved eigenvalue ratio approximation for nodes and saddles in numeric mode.

## [3.6.1] - 2017-04-07

### Fixed
- Maple algebraic-mode bug affecting real root computation when algebraic roots could not be simplified cleanly into the real plane.

## [3.6.0] - 2017-04-04

### Removed
- Non-functional Reduce UI options from Linux builds.

## [3.5.0] - 2017-04-03

### Added
- Eigenvalue ratio output for saddles and nodes at infinity.
- Hamiltonian function display in Maple output for Hamiltonian systems.

### Changed
- Hidden the background console window in Windows builds.

### Fixed
- Orbit integration buttons not resetting when coordinates were entered manually instead of clicking the plot.

## [3.4.1-1] - 2017-03-27

### Changed
- Updated README documentation with `lyapunov_mpf` details and Qt Creator compilation instructions.

## [3.4.0] - 2017-03-27

### Added
- Multiprecision Lyapunov constants executable `lyapunov_mpf`, invoked when `precision > 0`.

## [3.3.7] - 2017-03-17

### Added
- Eigenvalue ratio output for finite saddles and nodes (rational approximation in numeric mode).

## [3.3.6] - 2017-03-16

### Fixed
- European `LC_NUMERIC` locale bug that caused P4 to crash when clicking *Plot*.

## [3.3.5] - 2017-02-28

### Changed
- Updated symbolic Maple code to compute true symbolic Lyapunov constants.

## [3.3.4] - 2017-02-22

### Changed
- Improved `compile_install_linux` shell config reporting.
- Lowered required C++ standard in `.pro` files from C++14 to C++11.

### Fixed
- False *"C++ compiler not found"* errors caused by `ldconfig` permissions.
- Partially fixed symbolic Lyapunov constants being computed numerically.

## [3.3.3-1] - 2016-12-23

### Changed
- Packaging and installation release (64-bit Linux and Windows builds).

## [3.3.2] - 2016-12-14

### Added
- Linux tarball/install scripts and Windows installer release (64-bit, Qt 5.5.1/5.7.0, Maple required).

## [3.3.1-1] - 2016-11-24

### Added
- Automated Linux install/uninstall scripts (`installP4.sh` / `uninstallP4.sh`) and Windows installer release.

## [3.3] - 2016-11-15

### Added
- Initial 64-bit GitHub binary release (Linux Qt 5.7.0 / Windows mingw-qt5).

[Unreleased]: https://github.com/oscarsaleta/P4/compare/v9.3.0...HEAD
[9.3.0]: https://github.com/oscarsaleta/P4/compare/v9.2.2...v9.3.0
[9.2.2]: https://github.com/oscarsaleta/P4/compare/v9.2.1...v9.2.2
[9.2.1]: https://github.com/oscarsaleta/P4/compare/v9.2.0...v9.2.1
[9.2.0]: https://github.com/oscarsaleta/P4/compare/v9.1.0...v9.2.0
[9.1.0]: https://github.com/oscarsaleta/P4/compare/v9.0.0...v9.1.0
[9.0.0]: https://github.com/oscarsaleta/P4/compare/v8.0.1-beta...v9.0.0
[8.0.1-beta]: https://github.com/oscarsaleta/P4/compare/v7.0.1...v8.0.1-beta
[7.0.1]: https://github.com/oscarsaleta/P4/compare/v6.0.0...v7.0.1
[6.0.0]: https://github.com/oscarsaleta/P4/compare/v5.0.0...v6.0.0
[5.0.0]: https://github.com/oscarsaleta/P4/compare/v4.0.0...v5.0.0
[4.0.0]: https://github.com/oscarsaleta/P4/compare/v3.6.2...v4.0.0
[3.6.2]: https://github.com/oscarsaleta/P4/compare/v3.6.1...v3.6.2
[3.6.1]: https://github.com/oscarsaleta/P4/compare/v3.6.0...v3.6.1
[3.6.0]: https://github.com/oscarsaleta/P4/compare/v3.5.0...v3.6.0
[3.5.0]: https://github.com/oscarsaleta/P4/compare/v3.4.1-1...v3.5.0
[3.4.1-1]: https://github.com/oscarsaleta/P4/compare/v3.4.0...v3.4.1-1
[3.4.0]: https://github.com/oscarsaleta/P4/compare/v3.3.7...v3.4.0
[3.3.7]: https://github.com/oscarsaleta/P4/compare/v3.3.6...v3.3.7
[3.3.6]: https://github.com/oscarsaleta/P4/compare/v3.3.5...v3.3.6
[3.3.5]: https://github.com/oscarsaleta/P4/compare/v3.3.4...v3.3.5
[3.3.4]: https://github.com/oscarsaleta/P4/compare/v3.3.3-1...v3.3.4
[3.3.3-1]: https://github.com/oscarsaleta/P4/compare/v3.3.2...v3.3.3-1
[3.3.2]: https://github.com/oscarsaleta/P4/compare/v3.3.1-1...v3.3.2
[3.3.1-1]: https://github.com/oscarsaleta/P4/compare/v3.3...v3.3.1-1
[3.3]: https://github.com/oscarsaleta/P4/releases/tag/v3.3
