# Modernization & Rust Rewrite Roadmap

> **Read this when:** planning major refactors, extracting core math libraries, replacing Maple or standalone C++ helpers, or designing the Rust architecture.

---

## 1. Vision

Transform P4 from a 1996-era Qt 5 + Maple desktop monolith into a **fast, memory-safe, Maple-free, cross-platform** (macOS Apple Silicon, Linux, Windows) scientific tool for planar polynomial and piecewise polynomial dynamical systems — with exact mathematical rigor, automated regression testing, GPU-accelerated HiDPI rendering, and zero external CAS dependency.

---

## 2. Phased Migration Strategy

```mermaid
flowchart LR
    P0["Phase 0<br/>Stabilize & Test<br/>(Consolidate + Golden Suite)"]
    P1["Phase 1<br/>CMake + Qt 6 + macOS<br/>(ARM64, Retina, CI)"]
    P2["Phase 2<br/>Rust p4-core<br/>(Replace lyapunov, separatrice,<br/>p4gcf.m, then math_*)"]
    P3["Phase 3<br/>Maple-Free Symbolic Engine<br/>+ Modern GPU UI"]
    P0 --> P1 --> P2 --> P3
```

### Phase 0 — Stabilize & Establish Ground Truth
- **[x]** Delete drifted `QtCreator/` duplicate (after keeping the fixed Windows `$$PWD/../../mpir` paths), remove committed ELF binaries, dead `tables.hpp`, and obsolete `.travis.yml`.
- **[x]** Build an initial **headless golden mathematical test suite** (`cargo test --workspace` in `crates/p4-analysis/tests/golden_math.rs` and `crates/p4-tools/tests/cli_ipc.rs`) covering exact Lyapunov composition cross-checks, Bautin quadratic weak foci ($V_1\dots V_3$) and 4 center strata, cubic $V_1\dots V_5$, subnormal multiprecision, and separatrix tangency edge cases. Expand as `p4-ode`/`p4-roots` land.
- Fix P0 silent-wrong-math and crash bugs if keeping the C++ code alive during migration (especially `lyapunov_mpf` precision overwrite/UAF, `part_lyapunov_coeff` NUL termination, `plot_sep_blow_up` `t += h`, `eval_r/U1_vec_field` `.back()`).

### Phase 1 — Native macOS (Apple Silicon), Qt 6 & CI
- Replace qmake + `compile_install_p4` with a single `CMakeLists.txt`.
- Port `src-gui/p4/` to Qt 6 + C++17 (checklist in [`docs/build-and-macos-porting.md`](build-and-macos-porting.md)).
- Ship a proper Retina-aware `P4.app` bundle (fixing GitHub `#7`, `#75`, `#76`).
- **[x]** Add **GitHub Actions** CI (`.github/workflows/ci.yml`) for the Rust workspace across Ubuntu, macOS, and Windows (`rustfmt`, `clippy -D warnings`, `cargo test`); expand with C++/Qt 6 + ASan/UBSan during Phase 1.

### Phase 2 — Extract & Rewrite Core in Rust (`p4-core`)
Deliver incremental value by replacing the worst subsystems **drop-in** first:
1. **[x] `lyapunov` + `lyapunov_mpf` → Rust (`p4-poly`, `p4-analysis`, `p4-tools`)**: Eliminated $2^{2k-1}$ `sumtables` explosion with **$O(k^2)$ dynamic programming** over generic scalar `T` (`f64`, pure-Rust `MpFloat` via `dashu-float`, exact `dashu_ratio::RBig`). Zero native C library dependencies, zero temp-file leaks, zero UAFs, zero subnormal underflow.
2. **[x] `separatrice` → Rust (`p4-analysis`, `p4-tools`)**: Clean tangency validator with Horner evaluation, explicit error codes (`0`=fail, `1`=pass, `2`=error), `NaN`/zero-magnitude guards, and bounded bracket/bisection.
3. **`p4gcf.m` + `plots[implicitplot]` → Rust (`p4-curves`)**: Native adaptive quadtree + Marching Squares + exact-gradient Newton projection for GCFs, separating curves, arbitrary curves, and isoclines. Eliminates Maple round-trips for plotting!
4. **`math_*` → Rust (`p4-ode`)**: Type-safe charts, `DOP853`/`Vern8` with dense output + event detection, Brent limit-cycle root-finding + Floquet stability, `rayon` parallelism. Bridge to Qt 6 temporarily via `cxx` or clean JSON/binary IPC.

### Phase 3 — Maple-Free Symbolic Engine & Modern UI
- Replace `p4.m` completely with `p4-poly` + `p4-roots` + `p4-analysis`.
- Evaluate final frontend architecture backed by `p4-core`:
  - **Option A — Pure Rust native GUI (`egui` / `iced` / `slint` + `wgpu`):** single binary, zero C++/Qt toolchain, buttery 120 Hz Retina/metal zoom & pan, WebAssembly potential.
  - **Option B — Tauri + Web/WebGL2/WebGPU:** rich scientific UI & LaTeX rendering (`KaTeX`) with Rust compute backend.
  - **Option C — Qt 6 frontend + Rust `p4-core` via `cxx`:** lowest UI rewrite cost if keeping existing dialog ergonomics.
- Add modern project format (JSON/TOML) alongside legacy `.inp`/`.tab` import, plus clean SVG/PDF/PNG/EPS/XFig export.

---

## 3. Target Rust Workspace Architecture (`p4-core`)

Keep `#![forbid(unsafe_code)]` across all math crates and **zero global mutable state**:

| Crate | Replaces | Key Design & Performance Choices |
|---|---|---|
| `p4-poly` | `term1/2/3`, `math_polynom`, `gcd.mpl`, `num_coeff.mpl`, Maple parser | Contiguous flat monomial/dense coefficient arrays generic over scalar `T` (`f64`, pure-Rust `dashu-float` `MpFloat`, `dashu-ratio` `RBig`); nested **2D Horner evaluation** (zero `pow()`, 10–30× faster than linked lists); SIMD fused `(P, Q)` evaluation; subresultant/modular bivariate GCD + square-free factorization; small polynomial/parameter expression parser |
| `p4-roots` | `realroot.mpl` (`solve`, `fsolve`, `allvalues`) | **Univariate:** Sturm / Vincent–Collins–Akritas real root isolation ($\mathbb{Q}[x]$) + Aberth–Ehrlich & Newton/MPFR polishing. **Bivariate:** exact resultant $\operatorname{Res}_y(P,Q)$ / RUR + back-substitution certification, and interval Newton / Krawczyk subdivision for numeric mode (vastly faster than Maple `allvalues`) |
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
