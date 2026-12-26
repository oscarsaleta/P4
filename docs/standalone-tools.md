# Standalone CLI Tools (`p4-tools`)

> **Read this when:** building, invoking, or scripting the pure-Rust native CLIs (`p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`) in `crates/p4-tools/`.

All four binaries are pure-Rust, `#![forbid(unsafe_code)]` executables with zero external C, GMP/MPFR, Maple, Qt, or `sumtables/` dependencies (arbitrary-precision arithmetic uses `dashu-float`). Build them with:

```bash
cargo build --release -p p4-tools
```

---

## 1. `p4` (`crates/p4-tools/src/bin/p4.rs`)

Unified CLI for qualitative phase-portrait studies, batch verification, legacy `.inp` conversion, and headless figure export:

- **`p4 study <file.json|.inp> [-o <result.json>]`**
  Run a qualitative study on a JSON project or legacy P4/P5 `.inp` file and emit serialized `StudyResult` JSON (prints to stdout when `-o` is omitted).
- **`p4 study --batch <dir|manifest.json> [-o <summary.json>]`** (alias: **`p4 batch`**)
  Batch-study a directory of `.json`/`.inp` files or a JSON assertion manifest (`expected_singularities`, `require_poincare_hopf_valid`).
- **`p4 render <file.json|.inp> -o <out.svg|pdf|tex|png> [options]`**
  Render publication figures via `p4-export`:
  - `--format <svg|pdf|tex|png>` — override output format inferred from `-o`
  - `--width <u32>` — plot width in px/pt (default: `800`)
  - `--height <u32>` — plot height in px/pt (default: `600`)
  - `--scale <1..4>` — PNG HiDPI scale factor (default: `2`)
  - `--line-scale <f64>` — stroke width multiplier (default: `1.0`)
  - `--view <disc|plane|u1|u2|v1|v2>` — view chart override
  - `--legend` — include symbol legend footer
  - `--no-axes` — hide coordinate axes
  - `--no-frame` — hide outer viewport frame
  - `--no-arrows` — hide trajectory flow arrows
  - `--auto-portrait` — generate balanced global orbits and separatrices
  - `--study-only` — skip plotting separatrices
  - `--direction-field [density]` — overlay normalized direction field (default: `16`)
- **`p4 convert <file.inp> -o <project.json>`**
  Convert a legacy P4/P5 `.inp` file to versioned JSON (`format_version: 1`).

**Exit codes:** `0` = ok, `2` = usage error, `3` = I/O error, `4` = parse/study/assertion/serialization error.

---

## 2. `lyapunov` & `lyapunov_mpf` (`crates/p4-tools/src/bin/lyapunov.rs`, `lyapunov_mpf.rs`)

Compute Poincaré–Lyapunov focal values for weak foci using the $O(k^2)$ dynamic-programming recurrence in `crates/p4-analysis/src/lyapunov.rs` (backed by IEEE `f64` in `lyapunov` and `dashu-float` `MpFloat` in `lyapunov_mpf`, with zero `sumtables/` disk files).

```text
lyapunov <inputfile> <outputfile> [MAPLE [WINDOWS|LINUX [sumtablepath]]]
lyapunov_mpf [--digits <N>] <inputfile> <outputfile> [MAPLE [WINDOWS|LINUX [sumtablepath]]]
```

- Preserves the `P4LYP_*.INP` / `P4LYP_*.OUT` IPC contract (defaulting to `REDUCE` formatting unless `MAPLE` is passed). The optional trailing platform and `sumtablepath` arguments are accepted for CLI compatibility.
- `lyapunov_mpf` carries precision per `MpFloat` value (configurable via `--digits <N>`) and outputs full decimal scientific notation so sub-`f64` focal values never underflow to `0.000000e+00`.

**Exit codes:** `0` = ok, `2` = usage error, `3` = I/O or parse error, `4` = numerical/non-finite error.

---

## 3. `separatrice` (`crates/p4-tools/src/bin/separatrice.rs`)

Numerical tangency and flow-orientation validator for candidate separatrix power series (`crates/p4-analysis/src/separatrice.rs`), using Horner evaluation, bounded bracket/bisection iterations, explicit finiteness checks, and zero-vector-field guards.

```text
separatrice <inputfile>
```

Reads the `P4SEP_*.TMP` schema and communicates the verdict via exit status:

**Exit codes:** `0` = fail, `1` = pass, `2` = error (missing/invalid args, I/O or parse error, non-convergent search, `NaN`/`Inf`, or zero vector field).

---

## Related Docs

- [`docs/file-formats-and-ipc.md`](file-formats-and-ipc.md) — JSON project schema, `.inp` import format, and `P4LYP_*.INP/.OUT` / `P4SEP_*.TMP` IPC schemas.
- [`docs/development.md`](development.md) — workspace architecture, build commands, and release workflow.
- [`docs/mathematics.md`](mathematics.md) — mathematical definitions for Lyapunov constants, separatrices, and compactifications.
