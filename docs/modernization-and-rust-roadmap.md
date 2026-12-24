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
5. **UI decision deferred until `p4-core` is functional:** Final frontend options remain a pure-Rust native GUI (`egui` / `iced` / `slint` + `wgpu`), Tauri + Web/WebGPU, or a Qt 6 bridge consuming `.tab`/`.res` via `p4-io` or `cxx`.

---

## 2. Phased Migration Strategy

```mermaid
flowchart LR
    P0["Phase 0 [done]<br/>Repo Hygiene & CI<br/>(Remove QtCreator + Rust CI)"]
    P1["Phase 1 [done]<br/>Rust p4-core Bootstrap<br/>(p4-poly, lyapunov, separatrice)"]
    P2["Phase 2 [next]<br/>Maple-Free Symbolic & Curves<br/>(GCD, p4-roots, blow-up, p4-curves)"]
    P3["Phase 3<br/>ODE Core & Modern UI<br/>(p4-ode, p4-export, GUI)"]
    P0 --> P1 --> P2 --> P3
```

### Phase 0 — Repo Hygiene & CI *(Done)*
- **[x]** Delete drifted `QtCreator/` duplicate (after keeping the fixed Windows `$$PWD/../../mpir` paths in `src-gui/lyapunov_mpf/lyapunov_mpf.pro`), remove committed ELF binaries, dead `tables.hpp`, and obsolete `.travis.yml`.
- **[x]** Add **GitHub Actions** CI (`.github/workflows/ci.yml`) on `ubuntu-latest` for the Rust workspace (`rustfmt`, `clippy -D warnings`, `cargo test`) and WebAssembly/Svelte web app, plus manual-dispatch cross-platform Rust tests (`.github/workflows/cross-platform.yml`) on `macos-latest` and `windows-latest`.

### Phase 1 — Bootstrap Pure-Rust `p4-core` & Drop-In CLIs *(Done)*
- **[x] `p4-poly` + `lyapunov` / `lyapunov_mpf` (`p4-analysis`, `p4-tools`)**: Eliminated $2^{2k-1}$ `sumtables` explosion with **$O(k^2)$ dynamic programming** over generic scalar `T` (`f64`, pure-Rust `MpFloat` via `dashu-float`, exact `dashu_ratio::RBig`). Zero native C library dependencies, zero temp-file leaks, zero UAFs, zero subnormal underflow.
- **[x] `separatrice` (`p4-analysis`, `p4-tools`)**: Clean tangency validator with Horner evaluation, explicit error codes (`0`=fail, `1`=pass, `2`=error), `NaN`/zero-magnitude guards, and bounded bracket/bisection.
- **[x]** Build an initial **headless golden mathematical test suite** (`cargo test --workspace` in `crates/p4-analysis/tests/golden_math.rs` and `crates/p4-tools/tests/cli_ipc.rs`) covering exact Lyapunov composition cross-checks, Bautin quadratic weak foci ($V_1\dots V_3$) and 4 center strata, cubic $V_1\dots V_5$, subnormal multiprecision, and separatrix tangency edge cases.

### Phase 2 — Maple-Free Symbolic & Curve Engine *(Next Priority)*
Ordered backlog to replace `p4.m` and `p4gcf.m` completely in pure Rust:
1. **[x] Extend `p4-poly`:** Equation/parameter expression parser, bivariate $\gcd(P,Q)$ over $\mathbb{Q}[x,y]$ & square-free factorization (`gcd.mpl`), Sylvester resultant, Hamiltonian divergence check, and Poincaré / PL $(p,q)$ chart substitutions & `PolyBundle`.
2. **[x] Build `p4-roots`:** Univariate Sturm real root isolation + Aberth–Ehrlich / Newton / `MpFloat` polishing; bivariate Sylvester resultant $\operatorname{Res}_y(P,Q)$ with generic shear and 2D Newton polish (`realroot.mpl`).
3. **[x] Extend `p4-analysis`:** Elementary & semi-elementary classification, invariant/center manifold Taylor jets (`type.mpl`), $O(N \log N)$ monotone-chain Newton polygon + quasi-homogeneous directional blow-up tree & Poincaré–Bendixson index (`blowup.mpl`), infinite singularities (`infinity.mpl`), and single-VF study orchestration.
4. **[x] Build `p4-curves`:** Native adaptive quadtree + Marching Squares + exact-gradient Newton projection for GCFs, separating curves, arbitrary curves, and isoclines (`p4gcf.m`, `separatingcurves.mpl`, eliminating `plots[implicitplot]`).
5. **[x] Build `p4-engine`:** Versioned JSON project format, legacy P4/P5 `.inp` importer (handling missing-space region lines), built-in examples, WASM-safe `Session`, and unified `p4` CLI (`study` / `convert`).

### Phase 3 — ODE Core & Modern UI
- **[x] Build `p4-ode`:** Type-safe compactification charts (`SpherePoint`), Fehlberg RK7(8) with NaN/Inf exit & preserved adaptive steps, separatrices (fixing `math_desep.cpp`), Brent/Floquet limit-cycle root-finding (backward integration for repelling cycles), and exact Filippov crossing/sliding detection.
- Build **`p4-export`**: Crisp vector SVG/PDF/EPS and HiDPI PNG export from immutable scene graphs.
- Select and build the final frontend backed by `p4-core`:
  - **Option A — Pure Rust native GUI (`egui` / `iced` / `slint` + `wgpu`):** single binary, zero C++/Qt toolchain, buttery 120 Hz Retina/metal zoom & pan, WebAssembly potential.
  - **Option B — Tauri + Web/WebGL2/WebGPU:** rich scientific UI & LaTeX rendering (`KaTeX`) with Rust compute backend.
  - **Option C — Qt 6 frontend + Rust `p4-core` via `cxx` (or `.tab`/`.res` IPC):** lowest UI rewrite cost if keeping existing dialog ergonomics.
- *Optional compatibility track:* Porting the legacy C++/Qt 5 GUI (`src-gui/p4/`) to CMake + Qt 6 + Apple Silicon `.app` bundle (and fixing its P0 C++ bugs) is documented in [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) and [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md), but is **deferred** unless explicitly requested.

---

## 3. Target Rust Workspace Architecture (`p4-core`)

Keep `#![forbid(unsafe_code)]` across all math crates and **zero global mutable state**:

| Crate | Replaces | Key Design & Performance Choices |
|---|---|---|
| `p4-poly` | `term1/2/3`, `math_polynom`, `gcd.mpl`, `num_coeff.mpl`, Maple parser | Contiguous flat monomial/dense coefficient arrays generic over scalar `T` (`f64`, pure-Rust `dashu-float` `MpFloat`, `dashu-ratio` `RBig`); nested **2D Horner evaluation** (zero `pow()`, 10–30× faster than linked lists); SIMD fused `(P, Q)` evaluation; subresultant/modular bivariate GCD + square-free factorization; small polynomial/parameter expression parser |
| `p4-roots` | `realroot.mpl` (`solve`, `fsolve`, `allvalues`) | **Univariate:** Sturm / Vincent–Collins–Akritas real root isolation ($\mathbb{Q}[x]$) + Aberth–Ehrlich & Newton/`MpFloat` polishing. **Bivariate:** exact resultant $\operatorname{Res}_y(P,Q)$ / RUR + back-substitution certification, and interval Newton / Krawczyk subdivision for numeric mode (vastly faster than Maple `allvalues`) |
| `p4-analysis` | `type.mpl`, `weakfocus.mpl`, `blowup.mpl`, `infinity.mpl`, `lyapunov*`, `separatrice` | $2\times 2$ exact/high-precision eigen-decomposition & normal forms; formal power series jets for hyperbolic/center manifolds; integrated tangency validator; **$O(k^2)$ DP** integrating-factor Lyapunov solver; $O(N \log N)$ monotone-chain Newton polygon + quasihomogeneous blow-up tree; Poincaré & PL $(p,q)$ chart transformations |
| `p4-ode` | `math_charts`, `math_numerics`, `math_orbits`, `math_separatrice`, `math_desep`, `math_limitcycles`, `math_regions` | Type-safe `enum SpherePoint { Poincare(Vec3), PlFinite(Vec2), PlCylinder { r: f64, theta: f64 } }` + `trait Compactification`; `const`-tableau **DOP853 / Vern8** with FSAL, dense output, and NaN/Inf exit; **exact event detection** via Brent root-finding (switching manifolds + **Filippov sliding/crossing classification** via $\nabla h_k \cdot f_i$); Brent fixed-point limit-cycle finder on $g(s)=P(s)-s$ + Floquet multiplier $\mu = P'(s^*)$ stability + backward integration for repelling cycles; `rayon` parallelism |
| `p4-curves` | `p4gcf.mpl`, `separatingcurves.mpl`, `math_gcf`, `math_isoclines`, `math_arbitrarycurve` | Adaptive quadtree subdivision + Marching Squares / Dual Contouring + exact-gradient Newton projection onto $F(x,y) = 0$; square-free decomposition so even-multiplicity factors don't lose sign changes; branch-following at singular points ($\nabla F = 0$) |
| `p4-io` | `P4InputVF` I/O, `P4ParentStudy`/`P4VFStudy` loaders, `writelog.mpl` | Versioned JSON/TOML project format + tested legacy `.inp` / `.tab` import/export |
| `p4-export` | `print_bitmap`, `print_postscript`, `print_xfig` | Crisp vector **SVG, PDF, EPS**, HiDPI **PNG**, and optional XFig export from immutable scene graphs |

---

## 4. Key Algorithmic Upgrades vs. Legacy P4

| Subsystem | Legacy P4 | Target Design | Expected Gain |
|---|---|---|---|
| Polynomial RHS eval | Linked list + `std::pow` | Flat array + 2D Horner + SIMD | **10–30× faster** |
| Lyapunov constants | $2^{2k-1}$ `sumtables` disk expansion | $O(k^2)$ in-memory DP | **Exponential speedup**, zero disk I/O |
| Bivariate root solving | Symbolic `solve` + `allvalues` | Resultant/RUR + Krawczyk/subdivision | Reliable on degree $\ge 4$, no CAS |
| ODE integration | Fehlberg RK7(8), no dense output | DOP853/Vern8 + FSAL + dense output | Fewer RHS evals + exact events |
| Limit cycles | Grid scan midpoint, no stability | Brent on $P(s)-s$ + Floquet $\mu$ | Machine precision + stability |
| Piecewise crossings | Step-halving to `branchhmi` | Exact root + Filippov analysis | Fixes `#47`, true piecewise dynamics |
| Implicit curves | Maple `plots[implicitplot]` IPC | Native quadtree + Marching Squares + Newton | Instant interactive plots, no Maple |
| Newton polygon | $O(N^3)$ Maple triple loop | $O(N \log N)$ monotone chain | Clean & instant |

---

## Related Docs
- [`docs/symbolic-maple.md`](symbolic-maple.md) — exact scope of Maple functionality to replace.
- [`docs/numerical-core.md`](numerical-core.md) — current numerical algorithms being superseded.
- [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) — Phase 1 build/Qt 6/macOS steps.
- [`docs/engineering-standards.md`](engineering-standards.md) — quality bar and golden ODE benchmark suite.
