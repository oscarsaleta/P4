# Changelog

## 9.0.0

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
  - Native `<dialog>` Help & About views and [`docs/user-guide.md`](docs/user-guide.md).
  - GitHub Actions CI (Rust across Ubuntu/macOS/Windows, `wasm-pack`, Svelte/Vitest) and GitHub Pages deployment workflow.
- **Optional developer workflow (`justfile`)**: grouped, documented recipes for setup, running, building, testing, linting/CI, and cleanup (requires optional `just` CLI; all raw `cargo`, `wasm-pack`, and `npm` commands work without it).
- **Expanded automated tests**: property tests (`proptest`), golden mathematical benchmarks (Bautin foci/centers, cusp, Lotka–Volterra, Van der Pol, Filippov crossings), CLI/IPC error tests, native WASM shim tests, and Vitest renderer/SVG tests.

### Fixed (from legacy engine)
- `realroot.mpl`: duplicate `f[1]` output.
- `type.mpl`: `dir=-1`/`y=0` sign bugs and mislabeled `stype=5` stability.
- `weakfocus.mpl`: disk `sumtables/` dependency and `mpfr_get_d` underflow.
- `blowup.mpl`: missing `trf :=` assignments, wrap-around elliptic sector omission, and missing recursion cap.
- `infinity.mpl`: hardcoded `x+1` translation instead of `x+x0`.
- `math_charts.cpp`, `math_regions.cpp`, `math_orbits.cpp`, `math_numerics.cpp`, `math_desep.cpp`, `math_limitcycles.cpp`, and `P4InputVF.cpp` bugs documented in `docs/known-bugs-and-debt.md`.

### Removed
- Legacy C++/Qt5 GUI (`src-gui/`), Maple engine (`src-mpl/`), vendored `mpfr/`/`mpir/`, qmake build files, legacy packaging scripts, and `help/` (all preserved in git history).
- Legacy EPS, XFig, and JPEG exports (replaced by SVG and PNG).

## 8.0.1-beta (2018-07-20)
*Pre-release (`v8.0.1-beta`)*
- Merged P4 and P5 into a single program with piecewise planar differential equations, per-vector-field isoclines, and arbitrary curves plotted on top of the study.
- Major C++/Qt modernization and memory-management overhaul.
- Fixed a bug from `v8.0.0-beta` that prevented computing arbitrary curves.
- Dropped the Boost library dependency.
- Minimum Qt version required: Qt 5.5.0.

## 7.0.1 (2017-11-15)
*Release (`v7.0.1`)*
- Expanded Save/Load into a `name.conf` file persisting window state/geometry, zoom windows, cached output, and finite/infinite results panels alongside parameters.
- Added plot background color selection (black default or white) and printed image color scheme selection (black or white).
- Removed the redundant *Parameters*, *Vector field*, and collapse buttons.
- Made the plot window adapt to toolbar size so buttons stay visible across OS themes.
- Fixed a Qt > 5.5 API compilation error introduced in `v7.0.0-beta`.
- Added the Boost library dependency to manage zoom-window persistence.

## 6.0.0 (2017-10-04)
*Release (`v6.0.0`)*
- Added macOS platform support.
- Low-level code cleanup and memory-management improvements.

## 5.0.0 (2017-05-26)
*Release (`v5.0.0`)*
- Added isocline plotting in the Plot window for any double-precision slope and `inf`, supporting multiple curves with individual or bulk deletion.
- Changed arbitrary curves to a linked-list structure so multiple curves can be plotted and deleted individually or all at once.
- Repositioned *Terminate* and *Clear* buttons in the Output window so they no longer cover Maple output.
- Updated and compressed Help documentation and images.

## 4.0.0 (2017-05-09)
*Release (`v4.0.0`)*
- Added arbitrary curve plotting overlaid on phase portraits without interfering with separatrices or other structures.
- Removed legacy Reduce code paths from executables (commented out in source), reducing binary size.

## 3.6.2 (2017-04-26)
*Release (`v3.6.2`)*
- Updated the authors list.
- Improved eigenvalue ratio approximation for nodes and saddles in numeric mode.

## 3.6.1 (2017-04-07)
*Release (`v3.6.1`)*
- Fixed a Maple algebraic-mode bug affecting real root computation when algebraic roots could not be simplified cleanly into the real plane.

## 3.6.0 (2017-04-04)
*Release (`v3.6.0`)*
- Removed non-functional Reduce UI options from Linux builds.

## 3.5.0 (2017-04-03)
*Release (`v3.5.0`)*
- Printed eigenvalue ratios for saddles and nodes at infinity.
- Displayed the Hamiltonian function in Maple output for Hamiltonian systems.
- Fixed orbit integration buttons not resetting when coordinates were entered manually instead of clicking the plot.
- Hidden the background console window in Windows builds.

## 3.4.1-1 (2017-03-27)
*Release (`v3.4.1-1`)*
- Updated README documentation with `lyapunov_mpf` details and Qt Creator compilation instructions.

## 3.4.0 (2017-03-27)
*Release (`v3.4.0`)*
- Added the multiprecision Lyapunov constants executable `lyapunov_mpf`, invoked when `precision > 0`.

## 3.3.7 (2017-03-17)
*Release (`v3.3.7`)*
- Added eigenvalue ratio output for finite saddles and nodes (rational approximation in numeric mode).

## 3.3.6 (2017-03-16)
*Release (`v3.3.6`)*
- Fixed a European `LC_NUMERIC` locale bug that caused P4 to crash when clicking *Plot*.

## 3.3.5 (2017-02-28)
*Release (`v3.3.5`)*
- Updated symbolic Maple code to compute true symbolic Lyapunov constants.

## 3.3.4 (2017-02-22)
*Release (`v3.3.4`)*
- Improved `compile_install_linux` shell config reporting and avoided false *"C++ compiler not found"* errors caused by `ldconfig` permissions.
- Lowered required C++ standard in `.pro` files from C++14 to C++11.
- Partially fixed symbolic Lyapunov constants being computed numerically.

## 3.3.3-1 (2016-12-23)
*Release (`v3.3.3-1`)*
- Packaging and installation release (64-bit Linux and Windows builds).

## 3.3.2 (2016-12-14)
*Release (`v3.3.2`)*
- Linux tarball/install scripts and Windows installer release (64-bit, Qt 5.5.1/5.7.0, Maple required).

## 3.3.1-1 (2016-11-24)
*Release (`v3.3.1-1`)*
- Automated Linux install/uninstall scripts (`installP4.sh` / `uninstallP4.sh`) and Windows installer release.

## 3.3 (2016-11-15)
*Release (`v3.3`)*
- Initial 64-bit GitHub binary release (Linux Qt 5.7.0 / Windows mingw-qt5).
