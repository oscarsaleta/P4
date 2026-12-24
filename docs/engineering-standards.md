# Engineering Standards & Verification Suite

> **Read this when:** writing, reviewing, benchmarking, or testing any change in P4 (C++, Maple, or Rust).

---

## 1. Mathematical & Numerical Rigor

1. **Separate exact decisions from floating-point heuristics:** Classifying $\Delta = 0$, $\rho = 0$, $V_k = 0$, or common factors over `f64` suffers catastrophic cancellation. Use exact rationals $\mathbb{Q}$ or tracked arbitrary precision (MPFR) whenever a branch changes topological classification; otherwise use explicit, documented, scale-aware tolerances (`atol + rtol * |x|`).
2. **Never trust raw floating-point comparisons on `NaN`/`Inf`:** Always check `is_finite()` / `std::isfinite(x)` explicitly. Remember `NaN > tol` evaluates to `false` (the bug that made `separatrice` silently pass overflowed series!).
3. **Mandatory termination bounds:** Every iterative solver (bisection, regula falsi, Brent, Newton, blow-up recursion, limit-cycle search, ODE continuation) **must** have an explicit iteration/depth cap and return a typed failure/status rather than hanging indefinitely.
4. **Preserve & document sign conventions:**
   - Weak-focus normalization reverses time ($\tilde{t} = -st$), negating the sign of returned Lyapunov constants.
   - Poincaré antipodal flip applies $(-1)^{d-1}$ across $S^1_\infty$.
   - Keep `pcoord[0] == 0.0` (finite $R^2$) vs. `1.0` (PL cylinder) consistent — or replace with a tagged enum.
5. **Backward/forward error checks:** Verify roots by residual $|P(x,y)|, |Q(x,y)|$ and Jacobian conditioning; verify separatrices by tangency angle **and** flow orientation; verify limit cycles by return error $|P(s^*) - s^*|$.

---

## 2. High-Performance Computing Standards

- **Contiguous memory first:** No pointer-chasing linked lists in hot numerical paths. Use flat `Vec`/`std::vector` or small inline buffers.
- **Horner over `pow()`:** Never call `std::pow(x, double(exp))` in polynomial evaluation inner loops.
- **Zero heap allocations per RHS call:** Preallocate scratch buffers (RK stages, polynomial eval temporaries) outside inner loops.
- **Zero global mutable state:** Pass immutable problem descriptions + explicit output buffers so orbits, limit cycles, charts, and curve tiles parallelize trivially (`rayon` / worker pool).
- **No `volatile` for math:** `volatile` never guarantees floating-point determinism or thread safety and destroys optimizer performance.
- **Benchmark before claiming wins:** Use `criterion` (Rust) or `google-benchmark` (C++) on realistic degree 2–7 systems, reporting wall-clock time, RHS evaluations, and accuracy.

---

## 3. Language-Specific Hygiene

### C++ (C++17+ for remaining `src-gui/`)
- Use RAII (`std::unique_ptr`, `std::vector`, `std::string`); obey Rule of Zero/Five. Never add new raw `new`/`delete` or recursive linked-list destructors.
- Never use unbounded `sprintf`, `strcpy`, or `fscanf("%s", ...)` — always bound widths or use `snprintf`/`QString::asprintf`/`std::istringstream`.
- Always check `fopen`, `fscanf`, and subprocess return values; return distinct error codes (never collide with success!).
- Compile cleanly under `-Wall -Wextra -Wpedantic` (Clang + GCC) and run **ASan + UBSan** on core tests.
- Never shell out via `system("mv ...")`; use `std::filesystem` / `QFile`.

### Rust (`p4-core` and future crates)
- `#![forbid(unsafe_code)]` in all pure math/IO crates.
- Strongly typed enums/newtypes for charts (`SpherePoint`), stability, singularity types, and region signs (preventing index/flag inversions at compile time).
- Explicit `Result<T, P4Error>` error handling — no `unwrap()`/`expect()` on user input or numerical edge cases.
- Pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.

---

## 4. Canonical Mathematical Benchmark Suite (Golden Tests)

`cargo test --workspace` now executes the initial golden benchmarks for the Rust core (`crates/p4-analysis/tests/golden_math.rs` and `crates/p4-tools/tests/cli_ipc.rs`), covering categories 2–3 (Bautin quadratic orders 1–3 & all 4 center strata, cubic $V_1\dots V_5$, subnormal multiprecision) and separatrix tangency validation. Every solver, chart, parser, or rewrite change should be validated against this benchmark suite:

| # | Category | Canonical System(s) | What to Assert |
|---|---|---|---|
| 1 | Elementary + Poincaré $\infty$ | Saddle $\dot{x}=x, \dot{y}=-y$; Lotka–Volterra; linear node & strong focus | Exact singularities, eigenvalue ratios, 4 saddle separatrices, infinite nodes/saddles & antipodal symmetry |
| 2 | Quadratic weak focus & Bautin centers | Classic Bautin quadratic family: order 1 ($V_1 \neq 0$), order 2 ($V_1=0, V_2 \neq 0$), order 3 ($V_1=V_2=0, V_3 \neq 0$), Hamiltonian / reversible / LV centers | Correct signs & ratios of $V_1, V_2, V_3$ (matching time-reversal convention!), center classification |
| 3 | Linear + cubic weak focus | Kukles / homogeneous-cubic perturbed center ($V_1 \dots V_5$) | Correct $V_1 \dots V_5$ — specifically catches `lyapunov` `char a[DIM1]` bug at $2k \ge 10$! |
| 4 | Semi-hyperbolic & degenerate blow-ups | Saddle-node $\dot{x}=x^2, \dot{y}=y$; cusp $\dot{x}=y, \dot{y}=x^2$; nilpotent Takens–Bogdanov; dicritical star $\dot{x}=x^2, \dot{y}=xy$ | Correct `stype`, blow-up sectors (`HYP`/`ELL`/`PAR`), Poincaré–Bendixson index $1+(e-h)/2$, non-zero Taylor seeding |
| 5 | GCF & line of singularities at $\infty$ | $(x^2+y^2-1)(y, -x)$; homogeneous $\dot{x}=x^2, \dot{y}=xy$ (`singinf = 1`) | Reduced VF & GCF curve extracted, direction flip when `INTCONFIG_ORIGINAL` and $G < 0$, antipodal jump across $z_2 = 0$ |
| 6 | Limit cycles & PL $(p,q)$ compactification | Van der Pol $\dot{x}=y, \dot{y}=\mu(1-x^2)y - x$ (forward & time-reversed for **repelling** cycle!); Liénard system with $(p,q)=(1,2)$ | Cycle located accurately (amplitude $\approx 2$ for small $\mu$), stability classified (stable vs. unstable), repelling cycle stays on cycle, PL annulus maps cleanly |
| 7 | P5 piecewise polynomial systems | Two-region crossing/coinciding systems split by $x=0$ and circle $x^2+y^2-1=0$ | Round-trip `.inp` save/load, exact region sign lookup (`R2` + `cyl`), virtual vs. real vs. coinciding singularity tags, continuous crossing without `.back()` bug |

---

## 5. AI Agent & Pull Request Workflow

1. **Read routed docs first:** Check `AGENTS.md` and read the relevant `docs/*.md` files before editing.
2. **Respect IPC contracts:** Update both sides of any file format/IPC change in lockstep.
3. **Keep PRs focused:** Branch from `main`; separate bug fixes, refactors, and formatting churn.
4. **Verify and report evidence:** List exact build/test commands run and numerical results observed (never claim tests passed without running them).
5. **Maintain documentation:** Update the affected `docs/*.md` in the same PR whenever architecture, schemas, or bugs change. Keep `AGENTS.md` short and strictly a router.
6. **CI workflows:** PRs and pushes to `main` run [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) on `ubuntu-latest` (`rustfmt`, `clippy -D warnings`, `cargo test --workspace`, `wasm-pack`, and the Svelte/Vitest web suite). Cross-platform Rust tests on `macos-latest` and `windows-latest` live in [`.github/workflows/cross-platform.yml`](../.github/workflows/cross-platform.yml) and run via manual `workflow_dispatch`.

---

## Related Docs
- [`AGENTS.md`](../AGENTS.md) — entry-point map and routing table.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — existing defects these standards eliminate.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — Rust rewrite plan.
