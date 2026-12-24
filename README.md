# P4 — Polynomial Planar Phase Portraits

P4 (**v9.0.0**, LGPLv3+) computes and plots qualitative planar phase portraits of polynomial ODEs and piecewise polynomial systems on Poincaré and Poincaré–Lyapunov $(p, q)$ compactifications.

Everything runs **Maple-free and Qt-free** in pure Rust (`dashu` arbitrary-precision arithmetic, `#![forbid(unsafe_code)]` across all math/IO crates), compiled both to native CLIs and to **WebAssembly** powering a static Svelte 5 + TypeScript web interface.

---

## Architecture

| Path | Description |
|---|---|
| `crates/p4-poly/` | Polynomials, expression parser, exact GCD/resultant, chart transforms, `f64`/`RBig`/`MpFloat` |
| `crates/p4-roots/` | Univariate Sturm/Aberth–Ehrlich and bivariate Sylvester resultant real root solvers |
| `crates/p4-analysis/` | Lyapunov constants, separatrix validation, finite/infinite singularity classification, Newton-polygon blow-up |
| `crates/p4-curves/` | Adaptive quadtree + Marching Squares + Newton implicit curve tracer |
| `crates/p4-ode/` | Typed compactification charts, RK7(8) integrator, orbits, separatrices, Brent/Floquet limit cycles, Filippov crossings |
| `crates/p4-engine/` | WASM-safe JSON project model, legacy P4/P5 `.inp` importer, built-in examples, interactive `Session` |
| `crates/p4-wasm/` | Thin `wasm-bindgen` bindings over `p4-engine` for Web Workers |
| `crates/p4-tools/` | Native CLIs: `p4`, `lyapunov`, `lyapunov_mpf`, `separatrice` |
| `web/` | Static Svelte 5 + TypeScript + Vite web app (HiDPI Canvas 2D, SVG/PNG export) |
| `docs/` | User guide, mathematics, standards, and archived historical design docs |

See [`docs/user-guide.md`](docs/user-guide.md) for interactive usage and [`docs/mathematics.md`](docs/mathematics.md) for theory and sign conventions.

---

## Development & Building

### Prerequisites
- Rust stable toolchain (1.80+) with `wasm32-unknown-unknown` target (for web builds)
- `wasm-pack`
- Node.js 22+ and `npm`
- **Optional (development):** [`just`](https://github.com/casey/just) task runner for using [`justfile`](justfile) (install via `brew install just` or `cargo install just`). Not required — all underlying `cargo`, `wasm-pack`, and `npm` commands below work directly without `just`.

### Quick Start with `just` *(optional)*

If you have the optional `just` CLI installed, you can run development tasks via [`justfile`](justfile):

```bash
just          # list available grouped recipes
just doctor   # check installed Rust, WASM, and Node.js tools
just setup    # add wasm32-unknown-unknown target and install web deps
just dev      # build WASM (if missing) and start Vite dev server
just ci       # run full fmt, clippy, test, WASM, and web build gate
```

### Test the Rust Core & CLIs

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Build & Run the Web App

If `rustup` is installed keg-only via Homebrew on macOS:

```bash
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
```

Build the WebAssembly module, install frontend dependencies, test, and start the dev server:

```bash
wasm-pack build crates/p4-wasm --target web --out-dir ../../web/src/lib/wasm/pkg
npm --prefix web install
npm --prefix web run check
npm --prefix web test
npm --prefix web run dev
```

To build the static production bundle (output in `web/dist/`):

```bash
npm --prefix web run build
npm --prefix web run preview
```

### CLI Usage

```bash
# Run a study from a JSON project or legacy .inp file
cargo run -p p4-tools --bin p4 -- study system.inp -o result.json

# Convert a legacy P4/P5 .inp file to JSON
cargo run -p p4-tools --bin p4 -- convert system.inp -o project.json
```

Legacy compatibility CLIs (`lyapunov`, `lyapunov_mpf`, `separatrice`) are also provided in `p4-tools` with zero external `sumtables/` or GMP/MPFR dependencies.

---

## Historical Notes

Prior to the pure-Rust & WebAssembly rewrite, P4 was a hybrid C++/Qt5 + Maple desktop application (1996–2018, last pre-release `v8.0.1-beta`). Those legacy sources were removed after feature parity was reached in Rust and the web app; they remain accessible in git history.

---

## Authors & License

J.C. Artés, P. De Maesschalck, F. Dumortier, C. Herssens, J. Llibre, O. Saleta, J. Torregrosa (1996–2026).

Licensed under **LGPL-3.0-or-later**. See [`LICENSE`](LICENSE) and [`COPYING.LESSER`](COPYING.LESSER).
