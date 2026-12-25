# Next Steps Plan (Post-v9.0.0)

> **Status:** Planning backlog — tracks remaining deferred/simplified items from the v9.0.0 pure-Rust rewrite alongside proposed post-v9.0 features, diagnostics, performance work, and UX improvements.

> **Read this when:** choosing, scoping, or implementing the next P4 feature, numerical upgrade, or frontend improvement.

P4 **v9.0.0** completed the core modernization strategy documented in [`modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md): legacy C++/Qt5 and Maple sources were removed, the `#![forbid(unsafe_code)]` pure-Rust workspace (`crates/*`) ships with `dashu` multiprecision, and users run P4 locally via the Svelte 5 + TypeScript + WebAssembly web app / offline PWA (`web/`), the Tauri v2 desktop wrapper (`src-tauri/`), or the native CLIs (`p4-tools`).

This document captures:
1. Items from the original modernization vision that remain unimplemented or use a simpler design in v9.0.0.
2. Proposed post-v9.0 enhancements grouped into actionable tracks.

---

## 1. Remaining Items from the Modernization Strategy

- [ ] **Dedicated `p4-export` crate & PDF/headless export**
  - *Current state:* Vector SVG and HiDPI PNG exports exist only in the browser frontend ([`web/src/lib/exportSvg.ts`](../web/src/lib/exportSvg.ts)). There is no PDF export, and the `p4` CLI ([`crates/p4-tools/src/bin/p4.rs`](../crates/p4-tools/src/bin/p4.rs)) only outputs JSON (`study` and `convert`).
  - *Target:* Add a pure-Rust `#![forbid(unsafe_code)]` `crates/p4-export/` crate consuming immutable scene graphs (`p4-engine::scene`) and emitting **SVG**, **PDF**, optional **TikZ/PGFPlots**, and HiDPI **PNG**. Reuse it from both the browser/desktop app (via `p4-wasm` or native Tauri) and a new `p4 render` CLI subcommand.
  - *Verification:* Golden snapshot tests for SVG/PDF/TikZ output across Poincaré disc, PL annulus, and planar views, ensuring parity with the interactive canvas renderer.

- [ ] **DOP853 / Vern8 integrator with FSAL & dense output**
  - *Current state:* [`crates/p4-ode/src/integrator.rs`](../crates/p4-ode/src/integrator.rs) runs Fehlberg RK7(8) (13 stages per step, no FSAL reuse, no continuous dense output).
  - *Target:* Upgrade to DOP853 or Vern8 with FSAL and continuous dense-output polynomials so orbits are smoother, switching-manifold events can be localized directly on the interpolant, and stiff/long trajectories require fewer RHS evaluations.
  - *Verification:* Compare accuracy, energy conservation (harmonic oscillator, Lotka–Volterra), and RHS evaluation counts against RK7(8) across the canonical ODE suite in [`engineering-standards.md`](engineering-standards.md).

- [ ] **Full Filippov sliding-mode integration**
  - *Current state:* [`crates/p4-ode/src/piecewise.rs`](../crates/p4-ode/src/piecewise.rs) performs exact Brent crossing detection and classifies `Crossing`, `Sliding`, `Escaping`, and `Tangent` points via Lie derivatives, but [`crates/p4-ode/src/orbits.rs`](../crates/p4-ode/src/orbits.rs) currently terminates integration on sliding/escaping hits (`StopReason::HitSliding` / `StopReason::HitEscaping`).
  - *Target:* Integrate along attracting sliding (and backward along escaping) segments using the Filippov convex-combination vector field:
    $$f_S = \frac{(L_{f^+} h)\, f^- - (L_{f^-} h)\, f^+}{L_{f^+} h - L_{f^-} h}$$
    leaving the switching manifold cleanly at fold/tangency points (`L_{f^\pm} h = 0`) and stopping at pseudo-equilibria (`f_S = 0`).
  - *Verification:* Unit and integration tests on planar Filippov systems with crossing, sliding, escaping, fold points, and pseudo-equilibria (including the built-in Filippov circle example).

- [ ] **Interval Newton / Krawczyk subdivision & RUR in `p4-roots`**
  - *Current state:* [`crates/p4-roots/src/bivariate.rs`](../crates/p4-roots/src/bivariate.rs) relies on exact Sylvester resultant $\operatorname{Res}_y(P, Q)$, generic shearing, Sturm/Aberth–Ehrlich isolation, and 2D Newton polishing. Resultant degree grows as $O(d^2)$.
  - *Target:* Add an interval Newton / Krawczyk subdivision numeric fallback (and evaluate Rational Univariate Representation for exact mode) so higher-degree systems remain fast and certified without resultant blow-up.
  - *Verification:* Benchmark and root-count checks on degree 4–7 bivariate systems, verifying backward residuals and uniqueness/completeness in bounded domains.

- [ ] **Singular-point branch following in `p4-curves`**
  - *Current state:* [`crates/p4-curves/src/tracer.rs`](../crates/p4-curves/src/tracer.rs) performs square-free decomposition and adaptive quadtree refinement near $\nabla F = 0$, halting Newton projection when $\|\nabla F\|^2 < 10^{-24}$.
  - *Target:* Resolve and explicitly trace branches through nodal, cuspidal, and tacnodal self-intersections ($\nabla F = 0$) so connected implicit curves do not fragment or misconnect at singularities.
  - *Verification:* Continuity and residual tests on lemniscates, nodal cubics, cusps, and intersecting algebraic curves.

- [ ] **Performance benchmarks, parallelism & SIMD**
  - *Current state:* No `criterion` benchmark suite exists yet; native builds do not parallelize batch tasks with `rayon` (and the web app uses a single Web Worker); [`crates/p4-poly/src/poly2.rs`](../crates/p4-poly/src/poly2.rs) uses scalar nested 2D Horner evaluation.
  - *Target:*
    - Add a `criterion` benchmark harness covering canonical degree 2–7 systems (reporting wall-clock time, RHS evaluation count, and accuracy).
    - Add optional `rayon` parallelism in native builds (gated so `p4-wasm` remains thread-free) and evaluate multi-worker fan-out in the browser for limit-cycle sweeps, batch orbit integration, and curve tiling.
    - Benchmark and optionally add SIMD fused `(P, Q)` evaluation for hot RK integration loops.
  - *Verification:* Reproducible baseline benchmark numbers recorded before and after each optimization PR.

- [ ] **Frontend LaTeX typesetting & GPU rendering evaluation**
  - *Current state:* Equations, chart expressions, and logs render as plain text; [`web/src/lib/renderer.ts`](../web/src/lib/renderer.ts) uses HiDPI Canvas 2D.
  - *Target:*
    - Integrate **KaTeX** to typeset vector fields, transformed chart expressions ($U_1, V_1, U_2, V_2$), Lyapunov constants, and study summaries.
    - Benchmark Canvas 2D frame times under dense direction fields and large orbit sets; evaluate WebGL2/WebGPU rendering only if Canvas 2D falls short of smooth 60–120 Hz pan/zoom.
  - *Verification:* Bundle-size check (including offline PWA caching), visual light/dark theme checks, and frame-time measurements.

---

## 2. Proposed Post-v9.0 Improvements & Additions

### Track A — Interactive Exploration & Visualization

- [ ] **Interactive parameter sliders & bifurcation explorer**
  - Add per-parameter min/max/step sliders (plus play/pause animation) with debounced re-study and overlay refresh for exploring Hopf, saddle-node, homoclinic, and Bautin bifurcations in real time.
- [ ] **Direction field (quiver) & trajectory flow arrows**
  - Add an optional normalized direction field overlay on the Poincaré disc, PL annulus, and planar views, plus directional arrowheads along orbits, separatrices, and limit cycles to improve immediate readability in interactive use and exported figures.
- [ ] **One-click "Auto Portrait" & homoclinic/heteroclinic detection**
  - Seed evenly spaced global orbits (e.g., Jobard–Lefer style) alongside all separatrices to generate a balanced phase portrait in a single click.
  - Flag candidate homoclinic/heteroclinic saddle connections when an unstable separatrix enters a tolerance neighborhood of a saddle's stable manifold with compatible orientation.
- [ ] **Poincaré return map inspector & period reporting**
  - Report the computed period $T$ alongside the Floquet multiplier $\mu$ for each detected limit cycle.
  - Render an interactive 1D sparkline/plot of the return displacement $g(s) = P(s) - s$ along the user's transverse Poincaré section so users can immediately see why a cycle was (or was not) located.

### Track B — Qualitative Analysis & Diagnostics

- [ ] **Complete Filippov piecewise visualization**
  - Style crossing, sliding, and escaping segments of separating curves distinctly on the canvas and in exports.
  - Locate, classify, and render **pseudo-equilibria** and **fold/tangency points** ($\nabla h \cdot f^\pm = 0$) in the Singularities table and plot.
- [x] **Poincaré–Hopf index sum verification**
  - Compute and display $\sum \operatorname{ind}(p)$ on the Poincaré sphere (expected sum $= 2$ for isolated singularities on $S^2$, accounting for antipodal pairing) as an automatic topological sanity check after every study.
- [x] **Exact Hamiltonian $H(x, y)$ & Bendixson–Dulac divergence check**
  - Compute and display the exact Hamiltonian $H(x, y)$ when a Hamiltonian center is identified.
  - Evaluate $\operatorname{div}(P, Q) = \partial_x P + \partial_y Q$ sign checks (constant sign on simply connected regions) to certify non-existence of limit cycles.
- [ ] **Limit cycle search across compactified PO/PL charts**
  - Extend [`crates/p4-ode/src/limit_cycles.rs`](../crates/p4-ode/src/limit_cycles.rs) so transverse Poincaré sections can cross the outer annulus/charts rather than operating strictly in finite $\mathbb{R}^2$.

### Track C — Publication Export & CLI Workflows

- [ ] **Shared `p4-export` crate (`SVG`, `PDF`, `TikZ/PGFPlots`, `PNG`)**
  - Implement immutable scene-graph export in Rust so browser, desktop, and CLI produce identical publication-grade figures (with optional legend, axes/frame, and custom line weights).
- [ ] **Expanded `p4` CLI (`render` & batch `study`)**
  - Add `p4 render <file.json|.inp> -o <out.svg|pdf|tex|png>` and batch directory/manifest study commands to [`crates/p4-tools/src/bin/p4.rs`](../crates/p4-tools/src/bin/p4.rs) for scripting and regression pipelines.
- [ ] **KaTeX math rendering in web & desktop UI**
  - Render equations, chart transforms, Lyapunov constants, and study logs cleanly with KaTeX in both light and dark themes.

### Track D — Shareability, UX & Codebase Hygiene

- [ ] **Shareable URL-hash project state (`#p4=...`)**
  - Encode compact projects into a compressed URL fragment so live phase portraits can be linked directly from papers, lecture slides, and bug reports without any backend server.
- [ ] **Expanded built-in example library**
  - Extend [`crates/p4-engine/src/examples.rs`](../crates/p4-engine/src/examples.rs) with:
    - Takens–Bogdanov (nilpotent blow-up)
    - Kukles cubic weak focus ($V_1 \dots V_5$)
    - Liénard system on Poincaré–Lyapunov $(p, q) = (1, 2)$
    - Hamiltonian system with GCF factor
    - Dicritical star singularity
    - Piecewise Filippov sliding-mode example
- [ ] **Component decomposition of `web/src/App.svelte`**
  - Split the ~1,740-line [`web/src/App.svelte`](../web/src/App.svelte) into focused Svelte 5 components (top toolbar, equation editor, piecewise editor, study settings, plot tools, view/palette panel, singularities & log tabs) while keeping `$state` proxy unwrapping clean.
- [ ] **Playwright E2E tests**
  - Add end-to-end browser tests exercising real WASM loading, study execution, canvas rendering, interactive tools, theme switching, offline PWA caching, and SVG/PNG exports.
- [ ] **Interactive quality-of-life polish**
  - Hover-linking between rows in the Singularities table and markers on the canvas/zoom views.
  - Keyboard shortcuts (`R` reset view, `Cmd/Ctrl+Z` undo, tool mode hotkeys).

---

## Suggested Sequencing

1. **Quick, high-value wins:** Expanded examples library, keyboard shortcuts, Singularities table ↔ canvas hover-linking, URL-hash sharing, and Poincaré–Hopf index sum readout.
2. **Visual & teaching impact:** Flow arrows / direction field overlay, interactive parameter sliders, Poincaré return map inspector + period $T$, and KaTeX typesetting.
3. **Core math & numerical depth:** Full Filippov sliding-mode integration & visualization, DOP853 with dense output, `criterion` benchmarks, exact Hamiltonian/Bendixson–Dulac diagnostics, and Krawczyk/branch-following upgrades.
4. **Publication & architecture:** `p4-export` crate (`SVG`/`PDF`/`TikZ`/`PNG`) + `p4 render` CLI, `App.svelte` decomposition, and Playwright E2E coverage.

---

## Related Docs

- [`modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — completed v9.0.0 rewrite roadmap and architectural decisions.
- [`engineering-standards.md`](engineering-standards.md) — numerical rigor, performance standards, and canonical benchmark suite.
- [`development.md`](development.md) — workspace architecture, build commands, and release workflow.
- [`mathematics.md`](mathematics.md) — equations, compactifications, sign conventions, and algorithms.
