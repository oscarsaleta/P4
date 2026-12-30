# Known Bugs, Issues & Technical Debt Audit

> **Read this when:** triaging active defects, numerical edge cases, or technical debt in the current pure-Rust engine, Tauri desktop wrapper, or Svelte 5 web app.

All findings below were verified directly against `main` (`3958ea58`, post-v9.1.0).

---

## 1. Active Bugs

None — all audited P0–P2 bugs have been resolved.

---

## 2. Structural & Codebase Technical Debt

1. **Dead/diverged TypeScript exporter (`web/src/lib/exportSvg.ts`):** `sceneToSvg` and `exportCanvasPng` (~350 lines) are unused in production (all exports go through `p4-export` WASM; only `triggerDownload` is imported by `App.svelte`) and have already drifted from `crates/p4-export/`. Meanwhile `web/src/lib/renderer.ts` duplicates projection/marker/arrow geometry from `crates/p4-export/src/geometry.rs`.
2. **`web/src/App.svelte` remains a 1,578-line god-component:** `App.svelte` still owns ~1,170 lines of `<script>` (55+ reactive variables, worker orchestration, persistence, updater, exports, undo, shortcuts) and 234 lines of CSS.
3. **Unvalidated `localStorage` project hydration (`web/src/App.svelte:175-190`):** Does not deep-merge `defaultProject()` (unlike `web/src/lib/urlState.ts:42-55`), risking `TypeError` on older/partial stored JSON.
4. **Unused public configuration & palette fields:** `IntParams::branch_h_min` (`crates/p4-ode/src/integrator.rs:17`), `TraceConfig::newton_iters` (`crates/p4-curves/src/tracer.rs:29`), `StudyType::OnePoint` bounds (`crates/p4-analysis/src/study.rs:28-35`), and `ColorPalette::sep_center_{stable,unstable}` (`crates/p4-engine/src/project.rs:212-213`, `web/src/lib/types.ts:68-69`). Also `web/src/components/ViewPalettePanel.svelte:38-55` exposes only 15 of 25 palette keys, and `web/src/lib/types.ts:328` defaults `test_sep: true` vs `false` in `crates/p4-engine/src/project.rs:132`.
5. **Redundant symbolic / numerical work & hot-loop allocations:** Per-step `Poly2` derivative allocations inside Filippov sliding RHS (`crates/p4-ode/src/piecewise.rs:143-144, 165-166, 206-207, 252-253`); duplicate exact bivariate GCD recomputation in `Session::study` (`crates/p4-engine/src/session.rs:483-502`); Marching Squares refining all 4 cell edges instead of only crossing edges (`crates/p4-curves/src/tracer.rs:734-737`); duplicated chart crossing-event construction (`crates/p4-ode/src/orbits.rs:355-448` vs `462-620`); dead allocations/branches (`crates/p4-roots/src/bivariate.rs:289-290`, `crates/p4-roots/src/rur.rs:274`, `crates/p4-roots/src/univariate.rs:215-218`, `crates/p4-ode/src/separatrices.rs:9, 394-396`).
6. **P5 import, CLI & analysis parity gaps:** P5 `.inp` import silently drops per-VF study settings for `v_idx > 0` (`crates/p4-engine/src/inp.rs:437-446`); `compute_center_manifold_jet` ignores `config.test_sep` (`crates/p4-analysis/src/classify.rs:285-374`); `square_free_poly2_rbig` silently exits `MAX_PRS_STEPS` instead of returning `Err` (`crates/p4-poly/src/gcd.rs:441-460`); `rk78_step` lacks `Dop853Stepper`'s parameter sanitization (`crates/p4-ode/src/integrator.rs:42-60`); `p4` CLI ignores `--study-only` when paired with `--auto-portrait` and exits `2` on `--help`/`--version` (`crates/p4-tools/src/bin/p4.rs:265-274, 559-562`); `Singularity::WeakFocus::lyapunov_constants` still stores `f64` (though `SingularityDetails::lyapunov_constants_exact` now preserves arbitrary-precision `MpFloat` scientific strings for logs and DTOs).
7. **Disabled desktop CSP (`src-tauri/tauri.conf.json:24`):** `"csp": null` disables Content Security Policy in the Tauri WebView instead of pinning a minimal local/WASM policy.

---

## Related Docs

- [`docs/engineering-standards.md`](engineering-standards.md) — numerical rigor and regression standards.
- [`docs/development.md`](development.md) — workspace architecture, build commands, and release workflow.
