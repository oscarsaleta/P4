# AGENTS.md — P4 (Polynomial Planar Phase Portraits)

P4 (**v9.1.0**, LGPLv3+) is a **Maple-free, Qt-free pure-Rust** engine (`dashu`, zero external CAS or native C math deps) paired with a static **Svelte 5 + TypeScript + WebAssembly** web application for computing and plotting qualitative planar phase portraits of polynomial ODEs and piecewise polynomial systems on Poincaré and Poincaré–Lyapunov $(p, q)$ compactifications.

---

## Repository Map

| Path | Role | Notes |
|---|---|---|
| `crates/p4-poly/` | Polynomials, expression parser, exact GCD/resultant, chart transforms, scalar (`f64`, `RBig`, `MpFloat`), complex primitives | `#![forbid(unsafe_code)]`; Horner, `HomPoly2`, `Poly3`, `PolyBundle` |
| `crates/p4-roots/` | Univariate Sturm/Aberth–Ehrlich and bivariate Sylvester resultant real root solvers | `#![forbid(unsafe_code)]` |
| `crates/p4-analysis/` | Lyapunov DP solver, `separatrice` validator, finite/infinite singularity classification, Newton-polygon blow-up, single-VF study | `#![forbid(unsafe_code)]` |
| `crates/p4-curves/` | Adaptive quadtree + Marching Squares + Newton implicit curve tracer | `#![forbid(unsafe_code)]` |
| `crates/p4-ode/` | Typed compactification charts, RK7(8) integrator, orbits, separatrices, Brent/Floquet limit cycles, Filippov crossings | `#![forbid(unsafe_code)]` |
| `crates/p4-engine/` | WASM-safe JSON project model, legacy P4/P5 `.inp` importer, example library, interactive `Session` | `#![forbid(unsafe_code)]`; zero fs/threads |
| `crates/p4-export/` | Pure-Rust immutable scene-graph exporter (`SVG`, `PDF 1.4`, `TikZ`, HiDPI `PNG`) | `#![forbid(unsafe_code)]`; zero fs/threads |
| `crates/p4-wasm/` | Thin `wasm-bindgen` bindings over `p4-engine` and `p4-export` JSON APIs for browser Web Workers | Zero hand-written `unsafe` (`#[wasm_bindgen]` macro emits glue) |
| `crates/p4-tools/` | Native Rust CLIs (`p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`) | Pure Rust (`dashu`), zero `sumtables/` |
| `web/` | Static Svelte 5 + TypeScript + Vite web app / offline PWA (Web Worker, HiDPI Canvas 2D, SVG/PNG export) | Vitest + `svelte-check`; deploys via `.github/workflows/pages.yml` |
| `src-tauri/` | Thin Tauri v2 desktop wrapper around `web/dist` (native Save dialogs) | Excluded from root Cargo workspace; releases built via `.github/workflows/release.yml` |
| `assets/` | Master vector app icon (`icon.svg`) used to generate PWA and desktop icons | Rasterized into `web/public/icons/` and `src-tauri/icons/` |
| `justfile` | Optional development task runner (`setup`, `run`, `build`, `test`, `lint`, `clean`) | Requires optional [`just`](https://github.com/casey/just); raw `cargo`/`wasm-pack`/`npm` commands also work |
| `docs/` | User guide, math theory, engineering standards, and archived historical legacy docs | See routing table below |

---

## Documentation Routing

Read **only** the docs relevant to your task before editing code:

| If you are working on... | Read |
|---|---|
| End-user web app usage, plot tools, import/export | [`docs/user-guide.md`](docs/user-guide.md) |
| Building from source, architecture, desktop dev, releasing | [`docs/development.md`](docs/development.md) |
| Equations, compactifications, singularity classification, Lyapunov theory, blow-ups, limit cycles | [`docs/mathematics.md`](docs/mathematics.md) |
| `.inp`, JSON project schema, legacy `P4LYP_*`/`P4SEP_*` IPC schemas | [`docs/file-formats-and-ipc.md`](docs/file-formats-and-ipc.md) |
| Numerical rigor, perf rules, Rust hygiene, canonical ODE benchmark suite, PR workflow | [`docs/engineering-standards.md`](docs/engineering-standards.md) |
| Roadmap & modernization record | [`docs/modernization-and-rust-roadmap.md`](docs/modernization-and-rust-roadmap.md) |
| Post-v9.0 roadmap, deferred items, and proposed enhancements | [`docs/next-steps-plan.md`](docs/next-steps-plan.md) |
| Active bugs, edge cases, and technical debt audit | [`docs/known-bugs-and-debt.md`](docs/known-bugs-and-debt.md) |
| `p4-tools` CLIs & archived legacy C++/Qt/Maple reference | [`docs/standalone-tools.md`](docs/standalone-tools.md), `docs/architecture.md`, `docs/numerical-core.md`, `docs/symbolic-maple.md`, `docs/build-and-macos-porting.md` |

---

## Working Rules for Agents

- **Respect numerical rigor:** Never compare raw `NaN`/`Inf` with `<`/`>`; enforce explicit iteration/depth caps on all root-finders, bisections, and blow-up recursions; preserve documented sign conventions (weak-focus time reversal $\tilde{t} = -st$, antipodal flip $(-1)^{d-1}$, `PL_ANNULUS_RADIUS = 0.25`).
- **Keep WASM boundary clean:** Keep `p4-engine` free of filesystem, thread, and clock dependencies so `p4-wasm` compiles cleanly to `wasm32-unknown-unknown`. In Svelte 5, always unwrap `$state` proxies with `$state.snapshot(...)` before `structuredClone` or `postMessage`.
- **Safety & hygiene:** Maintain `#![forbid(unsafe_code)]` in all pure Rust crates (only `p4-wasm` is exempt because `#[wasm_bindgen]` emits `unsafe` glue). Zero global mutable state.
- **Verify both sides of IPC/DTOs:** Changes to `p4-engine` JSON schemas must update `web/src/lib/types.ts` and `web/src/lib/engine.worker.ts` in lockstep.
- **Keep PRs focused:** Use Angular commit messages (`<type>(<scope>): <summary>`), verify with `cargo fmt`/`clippy`/`test` and `npm --prefix web run check`/`test`/`build` (or `just ci` if the optional `just` CLI is installed), and update relevant `docs/*.md` when contracts change.
