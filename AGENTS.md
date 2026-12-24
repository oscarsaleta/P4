# AGENTS.md — P4 (Polynomial Planar Phase Portraits)

P4 (**v8.0.1-beta**, LGPLv3+) is a legacy (1996–2018) hybrid **C++/Qt5 + Maple** desktop application for computing and plotting qualitative planar phase portraits of polynomial ODEs (and in-progress P5 piecewise polynomial systems) on Poincaré and Poincaré–Lyapunov $(p,q)$ compactifications.

**Mission:** Transform P4 into a **Maple-free, pure-Rust** cross-platform application (`p4-core`) with zero external CAS or native C math dependencies (pure-Rust `dashu`, `#![forbid(unsafe_code)]`, automated golden mathematical tests). Build the Maple-free pure-Rust core first; defer porting the legacy C++/Qt 5 GUI (`src-gui/p4/`) unless explicitly requested. See [`docs/modernization-and-rust-roadmap.md`](docs/modernization-and-rust-roadmap.md) for confirmed decisions and ordered milestones.

---

## Repository Map

| Path | Role | Status / Notes |
|---|---|---|
| `crates/p4-poly/` | Pure-Rust polynomial, expression parser, exact GCD/resultant, chart transforms, scalar (`f64`, `RBig`, `MpFloat`), and complex primitives | `#![forbid(unsafe_code)]`; Horner, `HomPoly2`, `Poly3`, `PolyBundle` |
| `crates/p4-roots/` | Pure-Rust univariate Sturm/Aberth–Ehrlich and bivariate Sylvester resultant real root solvers | `#![forbid(unsafe_code)]`; replaces `realroot.mpl` |
| `crates/p4-analysis/` | Pure-Rust Lyapunov DP solver, `separatrice` validator, finite/infinite singularity classification, Newton-polygon blow-up, and single-VF study | `#![forbid(unsafe_code)]`; replaces `type`/`weakfocus`/`blowup`/`infinity` |
| `crates/p4-curves/` | Pure-Rust adaptive quadtree + Marching Squares + Newton implicit curve tracer | `#![forbid(unsafe_code)]`; replaces `p4gcf.m` & `plots[implicitplot]` |
| `crates/p4-ode/` | Pure-Rust typed compactification charts, RK7(8) integrator, orbits, separatrices, Brent/Floquet limit cycles, and Filippov crossings | `#![forbid(unsafe_code)]`; replaces `math_*.cpp` |
| `crates/p4-engine/` | WASM-safe JSON project model, legacy P4/P5 `.inp` importer, example library, and interactive `Session` | `#![forbid(unsafe_code)]`; zero filesystem/thread deps |
| `crates/p4-wasm/` | Thin `wasm-bindgen` bindings over `p4-engine` JSON API for browser Web Workers | Zero hand-written `unsafe` (`#[wasm_bindgen]` macro emits glue) |
| `crates/p4-tools/` | Drop-in Rust CLIs (`p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`) | Pure Rust (`dashu`), zero `sumtables/` |
| `src-gui/p4/` | Main Qt5 GUI, rendering, export, and C++ numerical/chart core | **Canonical** source built by `P4.pro` |
| `src-gui/lyapunov/` | Double-precision weak-focus Lyapunov constant CLI | **Canonical**; reads `sumtables/` |
| `src-gui/lyapunov_mpf/` | GMP/MPFR multiprecision Lyapunov constant CLI | **Canonical**; reads `sum_tables/` |
| `src-gui/separatrice/` | Numerical separatrix tangency/orientation validator CLI | **Canonical**; called by Maple |
| `src-mpl/` | Literate Maple engine (`*.tex` → `mplstrip` → `*.mpl` → `*.m`) | Produces `p4.m` & `p4gcf.m` |
| `help/` | HTML help pages and screenshot/icon assets | Installed to `p4/help/` |
| `binaries/` | Linux tarball & Windows Inno Setup packaging scripts | Contains stale hardcoded paths |
| `macOS-install-tools/` | Legacy Homebrew/Qt/MPFR install scripts | Dead Ruby Homebrew URL |
| `mpfr/`, `mpir/` | Vendored upstream multiprecision libs + MSVC x64 DLLs | **Windows only** |
| `P4.pro`, `P4.pri`, `compile_install_p4` | Top-level qmake build & Unix install script | Hardcodes Intel macOS paths |

---

## Documentation Routing

Read **only** the docs relevant to your task before editing code:

| If you are working on... | Read |
|---|---|
| App lifecycle, global state, dialogs, `P4Sphere` rendering, printing, `QSettings` | [`docs/architecture.md`](docs/architecture.md) |
| Equations, compactifications, singularity classification, Lyapunov theory, blow-ups, limit cycles | [`docs/mathematics.md`](docs/mathematics.md) |
| `structures.hpp`, `math_*.cpp`, RK7(8), orbits, separatrices, piecewise regions, curve wrappers | [`docs/numerical-core.md`](docs/numerical-core.md) |
| `src-mpl/` literate `.tex`/`.mpl`/`.m` pipeline, Maple procedures, `mplstrip`, Maple quirks | [`docs/symbolic-maple.md`](docs/symbolic-maple.md) |
| `lyapunov`, `lyapunov_mpf`, `separatrice`, `mplstrip` internals & CLI contracts | [`docs/standalone-tools.md`](docs/standalone-tools.md) |
| `.inp`, `.conf`, `.tab`, `.res`, generated Maple scripts, `P4LYP_*`/`P4SEP_*` IPC schemas | [`docs/file-formats-and-ipc.md`](docs/file-formats-and-ipc.md) |
| Building, packaging, Qt 5 → Qt 6 migration, macOS / Apple Silicon / Retina / `.app` port | [`docs/build-and-macos-porting.md`](docs/build-and-macos-porting.md) |
| Bug hunting, audit of P0/P1/P2 defects, GitHub issues `#7/#28/#40/#47/#75/#76`, tech debt | [`docs/known-bugs-and-debt.md`](docs/known-bugs-and-debt.md) |
| Confirmed project direction, Rust-first roadmap, `p4-core` crate design, replacing Maple & `plots[implicitplot]` | [`docs/modernization-and-rust-roadmap.md`](docs/modernization-and-rust-roadmap.md) |
| Numerical rigor, perf rules, C++/Rust hygiene, canonical ODE benchmark suite, PR workflow | [`docs/engineering-standards.md`](docs/engineering-standards.md) |

---

## Critical Codebase Landmines

1. **Maple `.m` fragility:** `src-mpl/*.tex` are the real sources; `p4.m` and `p4gcf.m` are raw Maple 2015 kernel DAG binaries (`M7R0`) that fail across Maple versions. Always keep `.tex`, `.mpl`, and `.m` consistent (note `src-mpl.pro` omits `separatingcurves.tex`).
2. **Global state & unsafe ownership:** Integration/rendering loops depend on `gVFResults`, `gThisVF`, `gP4app`, `gP4startDlg`, `gVFResults.K_`, and 19 `MATHFUNC` function pointers. Linked lists use recursive destructors and shared dummy pointers (`notadummy`) with live double-free bugs.
3. **`sumtables` vs `sum_tables` mismatch:** `lyapunov` reads `$P4_DIR/sumtables/`, while `lyapunov_mpf` reads `$P4_DIR/sum_tables/`. `P4.pro` only creates `sumtables/`, so `lyapunov_mpf` fails unless symlinked.
4. **Legacy C++/Qt5 lacks automated tests:** `cargo test --workspace` now covers the Rust core (`p4-poly`, `p4-analysis`, `p4-tools`) with golden mathematical benchmarks and CLI IPC tests; C++/Maple changes still require manual validation against [`docs/engineering-standards.md`](docs/engineering-standards.md).

---

## Working Rules for Agents

- **Respect numerical rigor:** Never compare raw `NaN`/`Inf` with `<`/`>`; enforce explicit iteration caps on all root-finders, bisections, and blow-up recursions; preserve documented sign conventions (weak-focus time reversal $\tilde{t} = -st$, antipodal flip $(-1)^{d-1}$).
- **Verify both sides of IPC:** Changes to `.inp`, `.tab`, `P4LYP_*`, `P4SEP_*`, or Maple globals must update both writer and reader in lockstep (see [`docs/file-formats-and-ipc.md`](docs/file-formats-and-ipc.md)).
- **Prioritize safety & performance:** Prefer contiguous storage, Horner evaluation, RAII, bounded I/O, and zero global mutable state in new code (see [`docs/engineering-standards.md`](docs/engineering-standards.md)).
- **Don't bloat `AGENTS.md`:** Put deep technical details, equations, and issue logs in `docs/*.md`, updating the relevant doc in the same PR when architecture or contracts change.
- **Check before assuming:** Many legacy comments and function names are misleading (e.g., `separatrice` only validates tangency; `find_real_roots_numeric` still calls symbolic `solve`; `plweights_ == true` uses `pcoord[0] == 0` for finite $R^2$). Trust source + `docs/`.
- **Keep PRs focused:** Work on feature branches against `main`, document what you verified, and clearly separate bug fixes from refactors or formatting churn.
