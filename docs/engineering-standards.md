# Engineering Standards & Verification Suite

> **Read this when:** writing, reviewing, benchmarking, or testing any change in P4 (Rust crates, WebAssembly worker, or Svelte/TypeScript frontend).

---

## 1. Mathematical & Numerical Rigor

1. **Separate exact decisions from floating-point heuristics:** Classifying $\Delta = 0$, $\rho = 0$, $V_k = 0$, or common factors over `f64` suffers catastrophic cancellation. Use exact rationals (`dashu_ratio::RBig`) or tracked arbitrary precision (`dashu-float` `MpFloat`) whenever a branch changes topological classification; otherwise use explicit, documented, scale-aware tolerances (`atol + rtol * |x|`).
2. **Never trust raw floating-point comparisons on `NaN`/`Inf`:** Always check `is_finite()` explicitly. Remember `NaN > tol` evaluates to `false` (the bug that made legacy `separatrice` silently pass overflowed series!).
3. **Mandatory termination bounds:** Every iterative solver (bisection, regula falsi, Brent, Newton, blow-up recursion, limit-cycle search, ODE continuation) **must** have an explicit iteration/depth cap and return a typed failure/status rather than hanging indefinitely.
4. **Preserve & document sign conventions:**
   - Weak-focus normalization reverses time ($\tilde{t} = -st$), negating the sign of returned Lyapunov constants.
   - Poincaré antipodal flip applies $(-1)^{d-1}$ across $S^1_\infty$.
   - `p4-ode` encodes Poincaré vs. Poincaré–Lyapunov domains via the strongly typed `SpherePoint` enum (`Poincare`, `PlFinite`, `PlCylinder`) rather than raw `pcoord[0]` flags.
5. **Backward/forward error checks:** Verify roots by residual $|P(x,y)|, |Q(x,y)|$ and Jacobian conditioning; verify separatrices by tangency angle **and** flow orientation; verify limit cycles by return error $|P(s^\ast) - s^\ast|$.

---

## 2. High-Performance Computing Standards

- **Contiguous memory first:** No pointer-chasing linked lists in hot numerical paths. Use flat `Vec` storage or small inline buffers.
- **Horner over `pow()`:** Never call `powi`/`powf` in polynomial evaluation inner loops.
- **Zero heap allocations per RHS call:** Preallocate scratch buffers (RK stages, polynomial eval temporaries) outside inner loops.
- **Zero global mutable state:** Pass immutable problem descriptions + explicit output buffers so orbits, limit cycles, charts, and curve tiles parallelize trivially (`rayon` / worker pool).
- **Benchmark before claiming wins:** Use `criterion` on realistic degree 2–7 systems, reporting wall-clock time, RHS evaluations, and accuracy.

---

## 3. Language-Specific Hygiene

### Rust (workspace crates & `src-tauri`)
- `#![forbid(unsafe_code)]` in all pure math/IO crates (only `p4-wasm` is exempt because `#[wasm_bindgen]` emits `unsafe` glue).
- Strongly typed enums/newtypes for charts (`SpherePoint`), stability, singularity types, and region signs (preventing index/flag inversions at compile time).
- Explicit `Result<T, P4Error>` error handling — no `unwrap()`/`expect()` on user input or numerical edge cases.
- Pass `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.

### Web Frontend (Svelte 5 & TypeScript)
- Unwrap Svelte 5 `$state` proxies with `$state.snapshot(...)` before `structuredClone` or `postMessage` to the Web Worker.
- Keep `web/src/lib/types.ts` and `web/src/lib/engine.worker.ts` in lockstep with `p4-engine` JSON schemas and DTOs.
- Pass `npm --prefix web run check`, `npm --prefix web test`, and `npm --prefix web run build`.

---

## 4. Canonical Mathematical Benchmark Suite (Golden Tests)

`cargo test --workspace` executes regression and property tests across all seven canonical benchmark categories in `p4-poly`, `p4-roots`, `p4-analysis`, `p4-curves`, `p4-ode`, `p4-engine`, `p4-wasm`, and `p4-tools`. Every solver, chart, parser, or refactoring change should stay green against this suite:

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
- [`docs/next-steps-plan.md`](next-steps-plan.md) — post-v9.0 roadmap and planned `criterion` benchmarks.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — completed pure-Rust rewrite summary.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — *(archived)* legacy defects eliminated by these standards.
