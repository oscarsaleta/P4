# Development & Building

This guide is for developers and contributors building P4 from source or cutting a release. If you only want to use P4, see the [README](../README.md) and [User Guide](user-guide.md).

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
| `crates/p4-export/` | Pure-Rust immutable scene-graph exporter (`SVG`, `PDF 1.4`, `TikZ`, HiDPI `PNG`) |
| `crates/p4-wasm/` | Thin `wasm-bindgen` bindings over `p4-engine` and `p4-export` for Web Workers |
| `crates/p4-tools/` | Native CLIs: `p4`, `lyapunov`, `lyapunov_mpf`, `separatrice` |
| `web/` | Static Svelte 5 + TypeScript + Vite web app / offline PWA (HiDPI Canvas 2D, SVG/PDF/TikZ/PNG export via `p4-export`) |
| `src-tauri/` | Thin Tauri v2 desktop wrapper around `web/dist` (excluded from root Cargo workspace) |
| `assets/` | Master vector app icon (`assets/icon.svg`) used to generate PWA and desktop icons |
| `docs/` | User guide, mathematics, file formats, CLI tools, engineering standards, and technical debt |

See [`docs/mathematics.md`](mathematics.md) for theory and sign conventions and [`docs/engineering-standards.md`](engineering-standards.md) for numerical rigor and PR standards.

---

## Prerequisites

- Rust stable toolchain (1.80+) with `wasm32-unknown-unknown` target (for web builds)
- `wasm-pack`
- Node.js 22+ and `npm`
- **Optional (desktop builds):** Tauri CLI (`cargo install tauri-cli --version "^2"` or `npx @tauri-apps/cli@2`). On Linux (Ubuntu/Debian), also install:
  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf xdg-utils
  ```
- **Optional (development):** [`just`](https://github.com/casey/just) task runner for using [`justfile`](../justfile) (install via `brew install just` or `cargo install just`). Not required — all underlying `cargo`, `wasm-pack`, and `npm` commands work directly without `just`.

---

## Quick Start with `just` *(optional)*

If you have the optional `just` CLI installed, you can run development tasks via [`justfile`](../justfile):

```bash
just               # list available grouped recipes
just doctor        # check installed Rust, WASM, and Node.js tools
just setup         # add wasm32-unknown-unknown target and install web deps
just dev           # build WASM (if missing) and start Vite dev server
just dev-desktop   # run the Tauri desktop app in dev mode
just build-desktop # build desktop installers via Tauri
just ci            # run full fmt, clippy, test, WASM, and web build gate
```

---

## Test the Rust Core & CLIs

`src-tauri/` is intentionally excluded from the root Cargo workspace so pure-Rust builds and CI do not require WebKitGTK system headers.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Build & Run the Web App (and PWA)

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

To build the static production bundle (output in `web/dist/`, including generated `sw.js` for offline PWA support) and run Playwright E2E tests:

```bash
npm --prefix web run build
npm --prefix web run test:e2e
npm --prefix web run preview
```

Note: The service worker is generated only during `vite build` and is registered in production browser builds (never in `vite dev` or inside Tauri).

---

## Build & Run the Desktop App (Tauri v2)

The desktop app wraps the exact same `web/dist` + WebAssembly Web Worker bundle and adds a native Save File dialog (`save_file` command in `src-tauri/src/lib.rs`) for JSON, SVG, PDF, TikZ, and PNG exports.

Check the `src-tauri` crate:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Run in development mode:

```bash
# Ensure WASM package exists first if you have not built it yet
npm --prefix web run build:wasm
cargo tauri dev
```

Build release installers for the current OS (output in `src-tauri/target/release/bundle/`):

```bash
cargo tauri build
```

On macOS, to build a Universal binary supporting both Apple Silicon and Intel:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo tauri build --target universal-apple-darwin
```

---

## CLI Usage

```bash
# Run a study from a JSON project or legacy .inp file
cargo run -p p4-tools --bin p4 -- study system.inp -o result.json

# Render a publication figure (SVG, PDF, TikZ, or PNG)
cargo run -p p4-tools --bin p4 -- render system.inp -o portrait.svg --auto-portrait --legend

# Convert a legacy P4/P5 .inp file to JSON
cargo run -p p4-tools --bin p4 -- convert system.inp -o project.json
```

See [`docs/standalone-tools.md`](standalone-tools.md) for full `p4`, `lyapunov`, `lyapunov_mpf`, and `separatrice` CLI documentation.

---

## Rendering Performance, Bundle Sizes & GPU Evaluation

- **Batched HiDPI Canvas 2D (`web/src/lib/renderer.ts`, `PlotCanvas.svelte`, `App.svelte`, `ZoomWindow.svelte`):** Immutable worker DTOs (`studyResult`, `orbits`, `separatrices`, `connections`, `arbitraryCurves`, `isoclines`, `limitCycles`, `lastLcSearch`, `directionField`, `localScene`) and `cam` use `$state.raw` to eliminate deep Svelte 5 proxy overhead across tens of thousands of polyline vertices. Polylines are grouped by style into single `stroke()` batches (with flow arrows batched into a single `fill()` per style group), screen-space projection is inlined with sub-pixel (`0.75 px`) vertex decimation preserving sub-path endpoints, and direction-field quivers batch all shafts into one `stroke()` and arrowheads into one `fill()`. `PlotCanvas.svelte` also uses `{ alpha: false }` and preserves its HiDPI backing buffer across pan/zoom frames, reallocating `canvas.width`/`canvas.height` only when viewport dimensions or DPR change.
- **Playwright Chromium frame-time benchmark (60 pan/zoom frames, dense Auto Portrait + direction field):**
  - Blank-page `requestAnimationFrame` baseline (headless Chromium): `16.68 ms` (60 Hz)
  - Dense P4 scene (software rasterization): `mean = 16.67 ms`, `p95 = 16.80 ms` (hits the 60 Hz vsync floor with no dropped frames; improved from `mean = 25.05 ms`, `p95 = 26.60 ms` before `$state.raw`, style batching, and sub-pixel decimation).
- **Production bundle & offline PWA precache (`web/dist`):**
  - `p4_wasm_bg.wasm`: `1,709.14 kB` (`636.80 kB` gzip)
  - `index.js`: `439.59 kB` (`135.23 kB` gzip)
  - `index.css`: `53.72 kB` (`13.09 kB` gzip)
  - `engine.worker.js`: `16.63 kB`
  - KaTeX fonts: 19 `.woff2` (`250.2 kB`), 20 `.woff` (`296.0 kB`), 20 `.ttf` (`501.6 kB`) — `sw.js` precaches all 19 `.woff2` fonts and the `.wasm` binary (`0` missing).
- **WebGL2 / WebGPU go/no-go decision:** **Stay on batched HiDPI Canvas 2D.** Canvas 2D hits the 60 Hz vsync floor on dense phase portraits with crisp vector text/ticks, zero shader compilation lag, universal browser/Tauri WebView compatibility, and exact visual parity with `p4-export`'s SVG/PDF/TikZ output. Revisit WebGL2 only if future features require 100k+ simultaneous live particles or real-time raster heatmap fields.

---

## Releasing a New Version

Pushing a `v*` tag triggers both [`.github/workflows/release.yml`](../.github/workflows/release.yml) (which builds a **Draft GitHub Release** so you can review the artifacts before publishing) and [`.github/workflows/pages.yml`](../.github/workflows/pages.yml) (which deploys the web app to GitHub Pages).

1. Bump the version consistently across all four files:
   - `Cargo.toml` (`[workspace.package] version`)
   - `web/package.json` (`version`)
   - `src-tauri/Cargo.toml` (`[package] version`)
   - `src-tauri/tauri.conf.json` (`version`)
2. Verify CI passes locally (`just ci` or the commands above, plus `cargo check --manifest-path src-tauri/Cargo.toml`).
3. Commit and push to `main`, then create and push a version tag (e.g. `v9.0.0`):
   ```bash
   git tag v9.0.0
   git push origin v9.0.0
   ```
   *(Or run the **Release** and **Deploy GitHub Pages** workflows manually from the GitHub Actions tab. Note: the repository's **Settings → Environments → `github-pages` → Deployment branches and tags** rule must allow `v*` tags for tag-triggered Pages deployments to succeed.)*
4. Once GitHub Actions finishes building macOS Universal `.dmg`, Windows `.exe`/`.msi`, Linux `.AppImage`/`.deb`, CLI archives, and `SHA256SUMS.txt`, open **Releases** on GitHub, review the draft release, edit the notes if needed, and click **Publish release**.
