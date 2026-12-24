# Modernization & Rust Rewrite Roadmap *(Completed)*

> **Status:** All phases are complete — P4 is now a Maple-free, Qt-free pure-Rust engine (`crates/*`) with a Svelte 5 + TypeScript + WebAssembly static web app (`web/`) and native CLIs (`p4-tools`).

> **Read this when:** reviewing architectural decisions behind the pure-Rust & WebAssembly rewrite.

---

## 1. Vision

Transform P4 from a 1996-era Qt 5 + Maple desktop monolith into a **fast, memory-safe, Maple-free, cross-platform** (macOS Apple Silicon, Linux, Windows) scientific tool for planar polynomial and piecewise polynomial dynamical systems — with exact mathematical rigor, automated regression testing, GPU-accelerated HiDPI rendering, and zero external CAS dependency.

### Confirmed Project Direction & Architectural Decisions

1. **Eliminate Maple completely in pure Rust:** Replace `p4.m` and `p4gcf.m` with pure-Rust polynomial algebra, real root isolation, singularity/blow-up analysis, and implicit curve tracing (`#![forbid(unsafe_code)]`, zero global mutable state).
2. **Pure-Rust `dashu` multiprecision (no C/FFI math deps):** Use `dashu-int`, `dashu-ratio` (`RBig`), and `dashu-float` (`MpFloat`) rather than `rug`/GMP/MPFR for effortless builds on macOS Apple Silicon, Linux, Windows, and potential WebAssembly.
3. **Rust-core-first priority (legacy Qt 5 GUI deferred):** Do **not** prioritize porting `src-gui/p4/` to CMake/Qt 6 ahead of `p4-core` unless the user explicitly requests it. Building the Maple-free core first avoids throwaway UI work before the engine exists.
4. **Golden tests & CI mandatory:** Every new math module adds analytical/exact (`RBig` / `MpFloat` / `f64`) regression tests under `cargo test --workspace` and stays green in [`.github/workflows/ci.yml`](../.github/workflows/ci.yml).
5. **UI decision (resolved in v9.0.0):** Shipped as a static **Svelte 5 + TypeScript + WebAssembly** web app / offline PWA (`web/`) running in a Web Worker, plus a thin **Tauri v2** desktop wrapper (`src-tauri/`) around `web/dist`.

---

## 2. Phased Migration Strategy

```mermaid
flowchart LR
    P0["Phase 0 [done]<br/>Repo Hygiene & CI<br/>(Remove QtCreator + Rust CI)"]
    P1["Phase 1 [done]<br/>Rust p4-core Bootstrap<br/>(p4-poly, lyapunov, separatrice)"]
    P2["Phase 2 [done]<br/>Maple-Free Symbolic & Curves<br/>(GCD, p4-roots, blow-up, p4-curves)"]
    P3["Phase 3 [done]<br/>ODE Core & Web/Desktop UI<br/>(p4-ode, p4-wasm, web, src-tauri)"]
    P4["Post-v9.0 [planned]<br/>Next Steps Plan<br/>(p4-export, DOP853, Filippov)"]
    P0 --> P1 --> P2 --> P3 --> P4
```

### Phase 0 — Repo Hygiene & CI *(Done)*
- **[x]** Delete drifted `QtCreator/` duplicate (after keeping the fixed Windows `$$PWD/../../mpir` paths in `src-gui/lyapunov_mpf/lyapunov_mpf.pro`), remove committed ELF binaries, dead `tables.hpp`, and obsolete `.travis.yml`.
- **[x]** Add **GitHub Actions** CI (`.github/workflows/ci.yml`) on `ubuntu-latest` for the Rust workspace (`rustfmt`, `clippy -D warnings`, `cargo test`) and WebAssembly/Svelte web app, plus manual-dispatch cross-platform Rust tests (`.github/workflows/cross-platform.yml`) on `macos-latest` and `windows-latest`.

### Phase 1 — Bootstrap Pure-Rust `p4-core` & Drop-In CLIs *(Done)*
- **[x] `p4-poly` + `lyapunov` / `lyapunov_mpf` (`p4-analysis`, `p4-tools`)**: Eliminated $2^{2k-1}$ `sumtables` explosion with **$O(k^2)$ dynamic programming** over generic scalar `T` (`f64`, pure-Rust `MpFloat` via `dashu-float`, exact `dashu_ratio::RBig`). Zero native C library dependencies, zero temp-file leaks, zero UAFs, zero subnormal underflow.
- **[x] `separatrice` (`p4-analysis`, `p4-tools`)**: Clean tangency validator with Horner evaluation, explicit error codes (`0`=fail, `1`=pass, `2`=error), `NaN`/zero-magnitude guards, and bounded bracket/bisection.
- **[x]** Build an initial **headless golden mathematical test suite** (`cargo test --workspace` in `crates/p4-analysis/tests/golden_math.rs` and `crates/p4-tools/tests/cli_ipc.rs`) covering exact Lyapunov composition cross-checks, Bautin quadratic weak foci ($V_1\dots V_3$) and 4 center strata, cubic $V_1\dots V_5$, subnormal multiprecision, and separatrix tangency edge cases.

### Phase 2 — Maple-Free Symbolic & Curve Engine *(Done)*
Ordered backlog to replace `p4.m` and `p4gcf.m` completely in pure Rust:
1. **[x] Extend `p4-poly`:** Equation/parameter expression parser, bivariate $\gcd(P,Q)$ over $\mathbb{Q}[x,y]$ & square-free factorization (`gcd.mpl`), Sylvester resultant, Hamiltonian divergence check, and Poincaré / PL $(p,q)$ chart substitutions & `PolyBundle`.
2. **[x] Build `p4-roots`:** Univariate Sturm real root isolation + Aberth–Ehrlich / Newton / `MpFloat` polishing; bivariate Sylvester resultant $\operatorname{Res}_y(P,Q)$ with generic shear and 2D Newton polish (`realroot.mpl`).
3. **[x] Extend `p4-analysis`:** Elementary & semi-elementary classification, invariant/center manifold Taylor jets (`type.mpl`), $O(N \log N)$ monotone-chain Newton polygon + quasi-homogeneous directional blow-up tree & Poincaré–Bendixson index (`blowup.mpl`), infinite singularities (`infinity.mpl`), and single-VF study orchestration.
4. **[x] Build `p4-curves`:** Native adaptive quadtree + Marching Squares + exact-gradient Newton projection for GCFs, separating curves, arbitrary curves, and isoclines (`p4gcf.m`, `separatingcurves.mpl`, eliminating `plots[implicitplot]`).
5. **[x] Build `p4-engine`:** Versioned JSON project format, legacy P4/P5 `.inp` importer (handling missing-space region lines), built-in examples, WASM-safe `Session`, and unified `p4` CLI (`study` / `convert`).

### Phase 3 — ODE Core & Modern UI *(Done — Core & Web/Desktop UI; `p4-export` Deferred)*
- **[x] Build `p4-ode`:** Type-safe compactification charts (`SpherePoint`), Fehlberg RK7(8) with NaN/Inf exit & preserved adaptive steps, separatrices (fixing `math_desep.cpp`), Brent/Floquet limit-cycle root-finding (backward integration for repelling cycles), and exact Filippov crossing/sliding detection.
- **[x] Build web & desktop frontends (`p4-wasm`, `web/`, `src-tauri/`):** Static Svelte 5 + TypeScript + WebAssembly web app / offline PWA running inside a Web Worker with HiDPI Canvas 2D rendering, interactive tools, client-side SVG/PNG export, and a thin Tauri v2 desktop wrapper with native Save dialogs.
- **[ ] Build `p4-export` *(deferred to [`docs/next-steps-plan.md`](next-steps-plan.md))*:** Shared pure-Rust scene-graph exporter for vector SVG/PDF/TikZ and HiDPI PNG, powering both the app and headless `p4 render` CLI.
- *Legacy Qt 6 track (superseded):* The optional legacy C++/Qt 5 port plan in [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) was superseded when legacy C++/Qt/Maple sources were removed in v9.0.0.

---

## 3. Shipped Rust Workspace Architecture (`crates/*`)

All pure-Rust math/IO crates enforce `#![forbid(unsafe_code)]` and **zero global mutable state** (only `p4-wasm` is exempt because `#[wasm_bindgen]` emits `unsafe` glue):

| Crate | Replaces | Implemented in v9.0.0 & Deferred Upgrades |
|---|---|---|
| `p4-poly` | `term1/2/3`, `math_polynom`, `gcd.mpl`, `num_coeff.mpl`, Maple parser | Sparse contiguous arrays generic over `f64`, `dashu-float` `MpFloat`, and `dashu-ratio` `RBig`; nested **2D Horner** evaluation (zero `pow()`); univariate/bivariate GCD, square-free factorization, Bareiss Sylvester resultant, Poincaré & PL chart transforms, and expression parser *(SIMD fused `(P, Q)` eval deferred)* |
| `p4-roots` | `realroot.mpl` (`solve`, `fsolve`, `allvalues`) | **Univariate:** Sturm real root isolation + Aberth–Ehrlich & Newton/`MpFloat` polishing. **Bivariate:** exact resultant $\operatorname{Res}_y(P,Q)$ with generic shear + 2D Newton polish *(Krawczyk/interval subdivision & RUR deferred)* |
| `p4-analysis` | `type.mpl`, `weakfocus.mpl`, `blowup.mpl`, `infinity.mpl`, `lyapunov*`, `separatrice` | Elementary/semi-elementary classification; invariant/center manifold jets; integrated tangency validator; **$O(k^2)$ DP** Lyapunov solver; $O(N \log N)$ monotone-chain Newton polygon + quasi-homogeneous blow-up tree; infinite singularities & single-VF study |
| `p4-ode` | `math_charts`, `math_numerics`, `math_orbits`, `math_separatrice`, `math_desep`, `math_limitcycles`, `math_regions` | Type-safe `enum SpherePoint { Poincare([f64; 3]), PlFinite([f64; 2]), PlCylinder { r: f64, theta: f64 } }`; Fehlberg **RK7(8)** with NaN/Inf exit & preserved adaptive steps; **exact Brent crossing detection** + Filippov Lie-derivative classification; Brent limit-cycle finder on $g(s)=P(s)-s$ + Floquet multiplier $\mu = P'(s^*)$ + backward integration for repelling cycles *(DOP853/dense output, full sliding-mode integration & `rayon` parallelism deferred)* |
| `p4-curves` | `p4gcf.mpl`, `separatingcurves.mpl`, `math_gcf`, `math_isoclines`, `math_arbitrarycurve` | Adaptive quadtree + Marching Squares + exact-gradient Newton projection onto $F(x,y) = 0$; square-free decomposition for even-multiplicity factors *(singular-point branch following deferred)* |
| `p4-engine` | `P4InputVF` I/O, `P4ParentStudy`/`P4VFStudy` loaders, `writelog.mpl` | WASM-safe versioned JSON project format (`format_version: 1`), legacy P4/P5 `.inp` importer, built-in examples, scene DTOs, and interactive `Session` |
| `p4-wasm` | — | Thin `wasm-bindgen` bindings over `p4-engine` for browser Web Workers (`web/`) |
| `p4-tools` | `lyapunov`, `lyapunov_mpf`, `separatrice` | Native CLIs: unified `p4` (`study` / `convert`) plus drop-in `lyapunov`, `lyapunov_mpf`, and `separatrice` |
| `p4-export` *(planned)* | `print_bitmap`, `print_postscript`, `print_xfig` | Deferred to [`docs/next-steps-plan.md`](next-steps-plan.md); browser-side SVG & HiDPI PNG export currently lives in `web/src/lib/exportSvg.ts` |

---

## 4. Key Algorithmic Upgrades vs. Legacy P4

| Subsystem | Legacy P4 | v9.0.0 Status | Post-v9.0 Plan (`next-steps-plan.md`) |
|---|---|---|---|
| Polynomial RHS eval | Linked list + `std::pow` | Flat arrays + nested 2D Horner | Optional SIMD fused `(P, Q)` eval |
| Lyapunov constants | $2^{2k-1}$ `sumtables` disk expansion | $O(k^2)$ in-memory DP, zero disk I/O | — |
| Bivariate root solving | Symbolic `solve` + `allvalues` | Exact resultant + shear + Aberth/Newton | Krawczyk / interval subdivision & RUR |
| ODE integration | Fehlberg RK7(8), infinite NaN loop | RK7(8) with NaN/Inf exit & preserved step | DOP853 / Vern8 with FSAL & dense output |
| Limit cycles | Grid scan midpoint, no stability | Brent on $P(s)-s$ + Floquet $\mu$ + backward trace | Period $T$, return-map UI, PO/PL chart sections |
| Piecewise crossings | Step-halving to `branchhmi` | Exact Brent crossing + Filippov classification | Full sliding-mode integration & pseudo-equilibria |
| Implicit curves | Maple `plots[implicitplot]` IPC | Native quadtree + Marching Squares + Newton | Singular-point branch following at $\nabla F = 0$ |
| Newton polygon | $O(N^3)$ Maple triple loop | $O(N \log N)$ monotone chain | — |

---

## Related Docs
- [`docs/next-steps-plan.md`](next-steps-plan.md) — deferred roadmap items and proposed post-v9.0 enhancements.
- [`docs/development.md`](development.md) — current build, test, and release guide.
- [`docs/engineering-standards.md`](engineering-standards.md) — quality bar and golden ODE benchmark suite.
- [`docs/symbolic-maple.md`](symbolic-maple.md) — *(archived)* legacy Maple scope replaced in v9.0.0.
- [`docs/numerical-core.md`](numerical-core.md) — *(archived)* legacy C++ numerical routines replaced in v9.0.0.
- [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) — *(archived)* pre-9.0 Qt 6/macOS porting notes.
