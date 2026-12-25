set shell := ["bash", "-euo", "pipefail", "-c"]

# Project paths and toolchain configuration
web_dir := "web"
wasm_crate := "crates/p4-wasm"
wasm_out := "../../web/src/lib/wasm/pkg"
wasm_pkg_dir := "web/src/lib/wasm/pkg"
wasm_target := "wasm32-unknown-unknown"
rustup_bin := env("RUSTUP_BIN", "/opt/homebrew/opt/rustup/bin")
tool_path := if path_exists(rustup_bin) == "true" { rustup_bin + ":" + env("PATH") } else { env("PATH") }

# Private default recipe so it stays hidden from `just --list`
[private]
default:
    @just --list --unsorted

# ---------------------------------------------------------------------------
# Setup & environment
# ---------------------------------------------------------------------------

[group('setup')]
[doc('Check required Rust, WASM, and Node.js tools')]
doctor:
    @PATH="{{ tool_path }}"; \
    for cmd in rustc cargo rustup wasm-pack node npm; do \
        if command -v "$cmd" >/dev/null 2>&1; then \
            printf 'ok      %-10s %s\n' "$cmd" "$("$cmd" --version 2>/dev/null | head -n1)"; \
        else \
            printf 'missing %-10s\n' "$cmd"; \
        fi; \
    done; \
    if command -v rustup >/dev/null 2>&1; then \
        if rustup target list --installed | grep -qx '{{ wasm_target }}'; then \
            printf 'ok      %-10s %s\n' "target" "{{ wasm_target }}"; \
        else \
            printf 'missing %-10s %s (run: just setup)\n' "target" "{{ wasm_target }}"; \
        fi; \
    fi

[group('setup')]
[doc('Install wasm32 target (via rustup) and web dependencies')]
setup:
    @PATH="{{ tool_path }}"; \
    if command -v rustup >/dev/null 2>&1; then \
        rustup target add {{ wasm_target }}; \
    else \
        echo "warning: rustup not found; ensure target '{{ wasm_target }}' is installed"; \
    fi; \
    if ! command -v wasm-pack >/dev/null 2>&1; then \
        echo "warning: wasm-pack not found (install via 'brew install wasm-pack' or 'cargo install wasm-pack')"; \
    fi
    @just install-web

[group('setup')]
[doc('Install frontend npm dependencies in web/')]
install-web:
    npm --prefix {{ web_dir }} install

[group('setup')]
[doc('Install native p4-tools CLIs (p4, lyapunov, lyapunov_mpf, separatrice)')]
install-cli:
    cargo install --path crates/p4-tools

# ---------------------------------------------------------------------------
# Running the web app & CLIs
# ---------------------------------------------------------------------------

[group('run')]
[doc('Start Vite dev server (builds WASM package first if missing)')]
dev:
    @if [ ! -f "{{ wasm_pkg_dir }}/p4_wasm.js" ]; then just build-wasm; fi
    npm --prefix {{ web_dir }} run dev

[group('run')]
[doc('Build WASM + web app and serve production preview locally')]
preview port="4173": build-wasm build-web
    npm --prefix {{ web_dir }} run preview -- --port {{ port }} --host 127.0.0.1

[group('run')]
[doc('Run the Tauri desktop app in development mode')]
dev-desktop:
    @if [ ! -f "{{ wasm_pkg_dir }}/p4_wasm.js" ]; then just build-wasm; fi
    PATH="{{ tool_path }}" cargo tauri dev

[group('run')]
[doc('Run the p4 CLI with arbitrary arguments')]
p4 *args:
    cargo run -p p4-tools --bin p4 -- {{ args }}

[group('run')]
[doc('Run a qualitative study on a JSON project or legacy .inp file')]
study file out="":
    @if [ -n "{{ out }}" ]; then \
        cargo run -p p4-tools --bin p4 -- study "{{ file }}" -o "{{ out }}"; \
    else \
        cargo run -p p4-tools --bin p4 -- study "{{ file }}"; \
    fi

[group('run')]
[doc('Convert a legacy P4/P5 .inp file into P4 JSON format')]
convert inp out:
    cargo run -p p4-tools --bin p4 -- convert "{{ inp }}" -o "{{ out }}"

[group('run')]
[doc('Render a JSON project or legacy .inp file to SVG, PDF, TikZ, or PNG')]
render file out *args:
    cargo run -p p4-tools --bin p4 -- render "{{ file }}" -o "{{ out }}" {{ args }}

# ---------------------------------------------------------------------------
# Building
# ---------------------------------------------------------------------------

[group('build')]
[doc('Build release Rust workspace, WebAssembly package, and static web bundle')]
build: build-rust build-wasm build-web

[group('build')]
[doc('Build the Rust workspace in release mode')]
build-rust:
    cargo build --workspace --release

[group('build')]
[doc('Compile p4-wasm into web/src/lib/wasm/pkg using wasm-pack')]
build-wasm:
    PATH="{{ tool_path }}" wasm-pack build {{ wasm_crate }} --target web --out-dir {{ wasm_out }}

[group('build')]
[doc('Build the static Svelte 5 web bundle into web/dist')]
build-web:
    npm --prefix {{ web_dir }} run build

[group('build')]
[doc('Build native desktop installers via Tauri v2')]
build-desktop *args:
    PATH="{{ tool_path }}" cargo tauri build {{ args }}

# ---------------------------------------------------------------------------
# Testing
# ---------------------------------------------------------------------------

[group('test')]
[doc('Run all Rust and web unit/integration tests')]
test: test-rust test-web

[group('test')]
[doc('Run Rust workspace tests (pass optional cargo test args)')]
test-rust *args:
    cargo test --workspace {{ args }}

[group('test')]
[doc('Run frontend Vitest suite (pass optional vitest args)')]
test-web *args:
    npm --prefix {{ web_dir }} test -- {{ args }}

[group('test')]
[doc('Run Criterion benchmark suite across p4-poly, p4-ode, p4-roots, and p4-curves')]
bench *args:
    cargo bench -p p4-poly --bench poly_eval -- {{ args }}
    cargo bench -p p4-ode --bench ode_suite --features parallel -- {{ args }}
    cargo bench -p p4-roots --bench roots_suite -- {{ args }}
    cargo bench -p p4-curves --bench curves_suite --features parallel -- {{ args }}

[group('test')]
[doc('Run Playwright browser E2E tests against built web/dist')]
test-e2e *args:
    npm --prefix {{ web_dir }} run test:e2e -- {{ args }}

# ---------------------------------------------------------------------------
# Formatting, linting & CI
# ---------------------------------------------------------------------------

[group('lint')]
[doc('Format all Rust crates with rustfmt')]
fmt:
    cargo fmt --all

[group('lint')]
[doc('Verify Rust formatting without modifying files')]
fmt-check:
    cargo fmt --all -- --check

[group('lint')]
[doc('Run Clippy across all workspace targets with warnings denied')]
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

[group('lint')]
[doc('Type-check Svelte and TypeScript files in web/')]
check-web:
    npm --prefix {{ web_dir }} run check

[group('lint')]
[doc('Run full CI gate (fmt, clippy, Rust tests, WASM, web check/test/build)')]
ci: fmt-check clippy test-rust build-wasm check-web test-web build-web

# ---------------------------------------------------------------------------
# Cleanup
# ---------------------------------------------------------------------------

[group('clean')]
[doc('Remove Rust, WebAssembly, and web build artifacts')]
clean: clean-rust clean-web

[group('clean')]
[doc('Remove Cargo target/ directory')]
clean-rust:
    cargo clean

[group('clean')]
[doc('Remove generated WASM package and web/dist bundle')]
clean-web:
    rm -rf {{ wasm_pkg_dir }} {{ web_dir }}/dist
