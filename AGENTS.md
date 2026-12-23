# AGENTS.md — P4 (Polynomial Planar Phase Portraits)

P4 (**v8.0.1-beta**, LGPLv3+) is a legacy (1996–2018) hybrid **C++/Qt5 + Maple** desktop application for computing and plotting qualitative planar phase portraits of polynomial ODEs (and in-progress P5 piecewise polynomial systems) on Poincaré and Poincaré–Lyapunov $(p,q)$ compactifications.

**Mission:** Modernize P4 — port cleanly to macOS (Apple Silicon) and Qt 6, eliminate critical math/memory bugs, establish automated mathematical regression tests, and evaluate/build a Maple-free **Rust** core.

---

## Repository Map

| Path | Role | Status / Notes |
|---|---|---|
| `src-gui/p4/` | Main Qt5 GUI, rendering, export, and C++ numerical/chart core | **Canonical** source built by `P4.pro` |
| `src-gui/lyapunov/` | Double-precision weak-focus Lyapunov constant CLI | **Canonical**; reads `sumtables/` |
| `src-gui/lyapunov_mpf/` | GMP/MPFR multiprecision Lyapunov constant CLI | **Canonical**; reads `sum_tables/` |
| `src-gui/separatrice/` | Numerical separatrix tangency/orientation validator CLI | **Canonical**; called by Maple |
| `src-mpl/` | Literate Maple engine (`*.tex` → `mplstrip` → `*.mpl` → `*.m`) | Produces `p4.m` & `p4gcf.m` |
| `QtCreator/` | Manual duplicate of `src-gui/` + `mplstrip/` | **Drifted copy** — contains stale autotools files & committed Linux ELF binaries |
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
| Phased rewrite strategy, Rust `p4-core` crate design, replacing Maple & `plots[implicitplot]` | [`docs/modernization-and-rust-roadmap.md`](docs/modernization-and-rust-roadmap.md) |
| Numerical rigor, perf rules, C++/Rust hygiene, canonical ODE benchmark suite, PR workflow | [`docs/engineering-standards.md`](docs/engineering-standards.md) |

---

## Critical Codebase Landmines

1. **`src-gui/` vs `QtCreator/` drift:** `P4.pro` builds `src-gui/`. `QtCreator/` is a diverged manual copy with committed x86-64 Linux ELF binaries (`QtCreator/lyapunov/lyapunov`, `QtCreator/separatrice/separatrice`). Never silently fix only one copy without noting or consolidating it.
2. **Maple `.m` fragility:** `src-mpl/*.tex` are the real sources; `p4.m` and `p4gcf.m` are raw Maple 2015 kernel DAG binaries (`M7R0`) that fail across Maple versions. Always keep `.tex`, `.mpl`, and `.m` consistent (note `src-mpl.pro` omits `separatingcurves.tex`).
3. **Dead file:** `src-gui/p4/tables.hpp` is an unused, abandoned `std::vector` rewrite. Live code uses `src-gui/p4/structures.hpp`.
4. **Global state & unsafe ownership:** Integration/rendering loops depend on `gVFResults`, `gThisVF`, `gP4app`, `gP4startDlg`, `gVFResults.K_`, and 19 `MATHFUNC` function pointers. Linked lists use recursive destructors and shared dummy pointers (`notadummy`) with live double-free bugs.
5. **`sumtables` vs `sum_tables` mismatch:** `lyapunov` reads `$P4_DIR/sumtables/`, while `lyapunov_mpf` reads `$P4_DIR/sum_tables/`. `P4.pro` only creates `sumtables/`, so `lyapunov_mpf` fails unless symlinked.
6. **No automated test suite exists yet:** Any mathematical, solver, chart, or parser change must be validated against the canonical ODE benchmarks in [`docs/engineering-standards.md`](docs/engineering-standards.md).

---

## Working Rules for Agents

- **Respect numerical rigor:** Never compare raw `NaN`/`Inf` with `<`/`>`; enforce explicit iteration caps on all root-finders, bisections, and blow-up recursions; preserve documented sign conventions (weak-focus time reversal $\tilde{t} = -st$, antipodal flip $(-1)^{d-1}$).
- **Verify both sides of IPC:** Changes to `.inp`, `.tab`, `P4LYP_*`, `P4SEP_*`, or Maple globals must update both writer and reader in lockstep (see [`docs/file-formats-and-ipc.md`](docs/file-formats-and-ipc.md)).
- **Prioritize safety & performance:** Prefer contiguous storage, Horner evaluation, RAII, bounded I/O, and zero global mutable state in new code (see [`docs/engineering-standards.md`](docs/engineering-standards.md)).
- **Don't bloat `AGENTS.md`:** Put deep technical details, equations, and issue logs in `docs/*.md`, updating the relevant doc in the same PR when architecture or contracts change.
- **Check before assuming:** Many legacy comments and function names are misleading (e.g., `separatrice` only validates tangency; `find_real_roots_numeric` still calls symbolic `solve`; `plweights_ == true` uses `pcoord[0] == 0` for finite $R^2$). Trust source + `docs/`.
- **Keep PRs focused:** Work on feature branches against `master`, document what you verified, and clearly separate bug fixes from refactors or formatting churn.
