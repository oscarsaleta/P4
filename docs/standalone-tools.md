# Standalone Numerical & CLI Tools (`p4-tools` + Archived Legacy C++ Tools)

> **Status note:** Sections 1–3 archive the removed pre-9.0 C++ tools (`src-gui/lyapunov*`, `src-gui/separatrice/`, `src-mpl/mplstrip/`) for historical reference. **Section 4** documents the active pure-Rust CLIs in `crates/p4-tools/` (`p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`).

> **Read this when:** using the native `p4` / `lyapunov` / `lyapunov_mpf` / `separatrice` CLIs or comparing v9.0.0 behavior against the archived legacy tools.

---

## 1. `lyapunov` & `lyapunov_mpf`

Canonical sources: `src-gui/lyapunov/` (IEEE `double`) and `src-gui/lyapunov_mpf/` (GMP/MPFR).

### Algorithm & Modules
Both compute Poincaré–Lyapunov focal values for $\dot{z} = iz + F(z,\bar{z})$ using the complexified formal integrating factor recurrence (see [`docs/mathematics.md`](mathematics.md#6-weak-focus--poincaré–lyapunov-constants-weakfocusmpl-lyapunov)):

| File (`*_mpf` mirrors) | Responsibility |
|---|---|
| `lyapunov.cpp` | CLI parsing, outer loop $k = 1 \dots L$ (where $L =$ `weakness_level`), streams `sum<2k>.tab`, accumulates `V -= w`, writes `.OUT` |
| `lypcoeff.cpp` | `find_poly`, `diff` ($\partial_z$), `G`, `Imgz`, `Regz`, `LL`, `part_lyapunov_coeff` |
| `polynom.cpp` | Dummy-head singly linked list arithmetic over $\mathbb{C}[z,\bar{z}]$ |
| `readvf.cpp` | Parses `.INP` header & monomials into global `vec_field`; `readvf_mpf.cpp` also holds `SetMPFPrecision` |
| `checktbl.cpp` | Resolves `sum<k>.tab` path, checks existence, calls `create_sum(k)` if missing |
| `createtbl.cpp` | Recursively builds `sum<k>.tab` via prefixes of `sum<k-i>.tab` + `system("mv ...")` / `chmod` |

- **`Imgz` & `Regz` equivalence:** Both compute the exact same operator $\mathrm{Im}(G(\partial_z(fg)))$ (`Imgz` via $(h-\bar{h})/2i$, `Regz` via $`\mathrm{Re}(-ih)`$).
- **Exponential `sum<2k>.tab` cost:** Each file stores all $2^{2k-1}$ ordered integer compositions of $2k$ (e.g., `sum20.tab` has **524,288 lines**). Instead of memoizing $M_1, \dots, M_{2k-1}$ in $O(k^2)$ polynomial ops, P4 recomputes shared prefixes from scratch for every line, only skipping compositions where a homogeneous degree $F_{a_i+1} \equiv 0$.

### CLI Modes & Arguments
1. `lyapunov <inputfile> <outputfile>` — REDUCE/Linux mode.
2. `lyapunov <inputfile> <outputfile> MAPLE` — MAPLE/Linux mode.
3. `lyapunov <inputfile> <outputfile> MAPLE WINDOWS [sumtablepath]` — MAPLE/Windows mode (`argv[5]` overrides `win_sumtablepath`).

Maple calls: `<exeprefix><bindir><lyapunov|lyapunov_mpf> "<in>" "<out>" MAPLE <platform> "<sumtablepath>"`.
- **Bug:** On Linux/macOS, `USERPLATFORM` is `"LINUX"`, so `if (!strcmp(argv[4], "WINDOWS"))` is false and **`argv[5]` (`user_sumtablepath` from P4 Settings) is completely ignored**!

### Exit Codes
| Code | POSIX byte | Meaning |
|---|---|---|
| `0` | `0` | Normal completion |
| `-2` | `254` | `create_sum` failed to reopen `sum<k-i>.tab` |
| `-3` | `253` | `argc <= 1`, or `main` failed to open `sum<2k>.tab` |
| `-4` | `252` | Failed to open `<outputfile>` |
| `-5` | `251` | Failed to open or parse `<inputfile>` (`lyapunov` only) |
| `-6` | `250` | `create_sum` failed to open `sum<k>.tab` for writing |
| `1` | `1` | `lyapunov_mpf` only: `SetMPFPrecision` reached `k >= 10000` bits |

### Key Differences: `lyapunov` vs. `lyapunov_mpf`
1. **Arithmetic:** `double` vs. `mpfr_t` (MPFR + GMP/MPIR).
2. **`sumtables` vs. `sum_tables` mismatch:** `lyapunov` reads `$P4_DIR/sumtables/` (`checktbl.cpp:44`); `lyapunov_mpf` reads `$P4_DIR/sum_tables/` (`checktbl_mpf.cpp:44`). `compile_install_p4` creates a symlink, but `P4.pro` does not.
3. **`volatile` misuse:** `lyapunov` qualifies `poly volatile *` / `hom_poly volatile *` on params and `vec_field` while struct `next_*` fields are non-volatile (casts away/re-adds `volatile`, defeats optimization, adds zero thread safety). `lyapunov_mpf` removed `volatile`.
4. **Input validation:** `readvf.cpp` checks `fscanf` return values; `readvf_mpf.cpp` ignores them via `#pragma GCC diagnostic ignored "-Wunused-result"`.
5. **UAF & precision overwrite (`lyapunov_mpf` only):** `readvf_mpf.cpp:95` immediately calls `mpfr_set_default_prec(200)` **overwriting** `SetMPFPrecision(prec0)`; `lypcoeff_mpf.cpp:118-120,155-157` contain a fatal use-after-free in `diff()`/`G()`.
6. **Silent underflow (`lyapunov_mpf`):** casts `mpfr_t` `V` to `double` (`%e`, 6 digits), so nonzero $|V| < 5 \times 10^{-324}$ prints `0.000000e+00` alongside `ok = 1`, making Maple misclassify weak foci as centers.

### Critical Shared Bugs (Summary — see [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md))
- `part_lyapunov_coeff`: uninitialized, **unterminated** `char a[DIM1]` before `atoi(a)` — corrupts 1-digit tokens following 2-digit tokens (breaks whenever $2k \ge 10$, i.e. `weakness_level >= 5`!).
- `prod_poly`: frees by-value parameter `f` on zero operand, leaving dangling pointer + leak in caller.
- `create_sum`: `char s2[10]` stack overflow + unbounded `sprintf` + unquoted `system("mv ...")` shell injection.
- `malloc`/`delete` mismatch on `f` and `vec_field`; `argc == 2` segfault; `feof(fp)` skips final line lacking newline.

### Legacy Build Notes (`QtCreator/` Removed in Phase 0)
- The drifted `QtCreator/` duplicate (stale autotools files and committed Linux ELF binaries) was removed in Phase 0.
- `src-gui/lyapunov_mpf/lyapunov_mpf.pro` Windows paths were fixed to `$$PWD/../../mpir/...` and `$$PWD/../../mpfr/...`.
- `src-gui/*.pro` still set `CONFIG -= app_bundle` on macOS, hardcode Intel `/usr/local/opt/qt` + `/usr/local/lib`, and omit `QT -= core gui` (needlessly linking Qt).

---

## 2. `separatrice` (`src-gui/separatrice/separatrice.cpp`)

### What It Actually Does
**Common misconception:** `separatrice` does **not** compute Taylor/Puiseux series and does **not** integrate ODEs. Maple (`src-mpl/type.mpl:manifold` / `center_manifold`) computes the polynomial $y = S(x) = \sum_{k=2}^n c_k x^k$; `separatrice` is strictly a **numerical tangency & orientation validator**:

1. **`find_step(separatrice, 1.5 * epsilon)` (`:324-386`):** Doubles/halves and bisects to find $t^\ast$ with $\mathrm{sign}(t^\ast) = \text{direction}$ inside the $\pm 1\%$ annulus around $R = 1.5\varepsilon$: $(0.99R)^2 < (t^\ast)^2 + S(t^\ast)^2 < (1.01R)^2$.
2. **`find_slopes` (`:392-429`):** Samples $t_i = (i+1) t^\ast/ 100$ (`NUMBER = 100`), computes $\theta_{\text{vec},i} = \mathrm{atan2}(Q, P)$ and oriented $\theta_{\text{sep},i} = \mathrm{atan2}(S'(t_i), 1) + c$ ($c = \pi$ if `(stable && dir == 1) || (!stable && dir == -1)` else `0`), and takes shortest circular angle difference $\Delta\theta_i \in [0, \pi]$.
3. **`relative_error_test` (`:208-231`):** Despite the name, checks an **absolute** bound: $\Delta\theta_i \le 10^{-6}\text{ rad}$ (`MAX_ERROR`) for all 100 points.

### CLI & Exit Codes
Invocation: `separatrice <inputfile>` (no output file; exit status only).

| Exit code | Meaning | Critical Hazard |
|---|---|---|
| `1` | Valid separatrix (passed) | **Collides with `fscanf` parse errors (`exit(1)`)!** |
| `0` | Bad approximation (failed) | Only value Maple treats as failure (`if ok[1] = 0 then false else true`) |
| `-1` (`255`) | `argc <= 1` or `epsilon < 0` | Maple treats as `true` (valid)! |
| `127` / `139` | Missing binary / segfault | Maple treats as `true` (valid)! |

### Key Bugs & Drift
- Missing `fp == nullptr` check in `read_sep` (`:484-485`) → immediate segfault.
- `l == 0` underflows past EOF and calls `exit(1)` ("ok").
- Unbounded `for (;;)` loops in `find_step` hang forever on non-monotonic $r(t)$, `epsilon == 0`, `direction == 0`, $S(0)^2 \ge b$, or `Inf`/`NaN`.
- `diff_slope[i] > MAX_ERROR` is `false` for `NaN`, silently returning `1` (pass).
- `atan2(0, 0)` returns `0` without checking zero vector field magnitude.
- `#ifdef LOGACTIVITY` debug block won't compile under C++11+ (`char*` string literals).

---

## 3. `mplstrip` (`src-mpl/mplstrip/mplstrip.cpp`)

Build-time C++ utility extracting Maple code blocks from literate `.tex` files into `.mpl` files and optionally invoking Maple.
- Flags: `-e=<env>` (LaTeX env name, default `lstlisting`), `-M=<cmd>` (Maple binary, default `cmaple9`), `-head` (prepend generated header), `-x` (skip running Maple).
- Built by `src-mpl/src-mpl.pro`.

---

## 4. Pure-Rust CLIs (`crates/p4-tools/`)

Pure-Rust, `#![forbid(unsafe_code)]` binaries built with `cargo build --release -p p4-tools` (zero C/GMP/MPFR dependencies; arbitrary precision backed by `dashu-float`):

- **`p4`** (`crates/p4-tools/src/bin/p4.rs`):
  - `p4 study <file.json|.inp> [-o <result.json>]` — run a qualitative study on a JSON project or legacy P4/P5 `.inp` file and emit serialized `StudyResult` JSON (stdout if `-o` is omitted).
  - `p4 study --batch <dir|manifest.json> [-o <summary.json>]` (alias `p4 batch`) — batch-study a directory of `.json`/`.inp` files or a JSON assertion manifest (`expected_singularities`, `require_poincare_hopf_valid`).
  - `p4 render <file.json|.inp> -o <out.svg|pdf|tex|png> [options]` — render publication figures via `p4-export` (supports `--format`, `--width`, `--height`, `--scale`, `--line-scale`, `--view`, `--legend`, `--no-axes`, `--no-frame`, `--no-arrows`, `--auto-portrait`, `--study-only`, `--direction-field [density]`).
  - `p4 convert <file.inp> -o <project.json>` — convert a legacy P4/P5 `.inp` file to versioned JSON (`format_version: 1`).
  - Exit codes: `0` = ok, `2` = usage error, `3` = I/O error, `4` = parse/study/assertion/serialization error.
- **`lyapunov` / `lyapunov_mpf`:**
  - Uses an **$O(k^2)$ dynamic-programming** recurrence in `crates/p4-analysis/src/lyapunov.rs`, completely eliminating `sumtables/` / `sum_tables/` disk files and the $2^{2k-1}$ composition blow-up.
  - Accepts legacy syntax `<inputfile> <outputfile> [MAPLE [WINDOWS|LINUX [sumtablepath]]]` (plus optional `--digits <N>` on `lyapunov_mpf`).
  - `lyapunov_mpf` carries precision on every `MpFloat` value (no global state, no 200-bit overwrite) and prints full decimal scientific notation (no `f64` subnormal underflow to `0.000000e+00`).
  - Clean exit codes: `0` = ok, `2` = usage/CLI error, `3` = I/O or parse error, `4` = numerical/non-finite error.
- **`separatrice`:**
  - Uses Horner polynomial evaluation, strict bracket/bisection iteration caps, explicit finiteness checks, and zero-vector-field detection (`crates/p4-analysis/src/separatrice.rs`).
  - Preserves Maple's pass/fail codes while fixing the legacy error collision: `0` = fail, `1` = pass, `2` = error (missing args, I/O/parse error, non-convergent search, `NaN`/Inf, or zero VF).

---

## Related Docs
- [`docs/file-formats-and-ipc.md`](file-formats-and-ipc.md) — JSON project schema and `P4LYP_*.INP/.OUT` / `P4SEP_*.TMP` formats.
- [`docs/development.md`](development.md) — building and running `p4-tools` CLIs.
- [`docs/symbolic-maple.md`](symbolic-maple.md) — *(archived)* legacy Maple callers (`weakfocus.mpl`, `type.mpl`).
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — completed pure-Rust rewrite summary.
