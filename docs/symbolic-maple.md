# Symbolic / Maple Subsystem (`src-mpl/`) *(Archived)*

> **Historical note:** `src-mpl/` and all Maple dependencies were removed and replaced by pure-Rust crates (`p4-poly`, `p4-roots`, `p4-analysis`, `p4-curves`). Retained for mathematical reference only.

> **Read this when:** checking legacy Maple algorithms or bug history.

---

## 1. Literate Programming & Build Pipeline

P4's symbolic engine uses a custom literate programming pipeline:

```text
src-mpl/<module>.tex  ──(mplstrip -M=maple -head)──▶  <module>.mpl  ──(maple)──▶  <module>.m
                                                                                     │
                                                       main.mpl reads 10 modules ────┴──▶ p4.m (monolithic)
                                                       p4gcf.mpl is standalone   ───────▶ p4gcf.m
```

- **Sources:** 12 `.tex` files (`blowup`, `gcd`, `infinity`, `main`, `num_coeff`, `p4gcf`, `realroot`, `separatingcurves`, `tools`, `type`, `weakfocus`, `writelog`) + `mapledef.tex`. All 12 `.tex` files and checked-in `.mpl` files are currently in sync.
- **`mplstrip` (`src-mpl/mplstrip/mplstrip.cpp`):** Extracts lines inside `\begin{lstlisting}` ... `\end{lstlisting}` (overridable via `-e=name`), prepends a header (`-head`), writes `<file>.mpl`, and executes `system("<MapleCommand> <file.mpl>")` (default `cmaple9`, overridden via `-M=maple`, skipped via `-x`).
- **`src-mpl/MakeTexMaple`:** Uses suffix rule `.tex.m: $(MPLSTRIP) -M=$(MAPLE) -head $<`. `main.mpl` reads all 10 runtime modules and executes both `save(..., "main.m")` and `save(..., "p4.m")`. Only `p4.m` and `p4gcf.m` are installed to `p4/bin/`.
- **Build defects:**
  - `src-mpl/src-mpl.pro` **omits `separatingcurves.tex`** from `SOURCES`, so qmake won't rebuild when it changes.
  - `MakeTexMaple` declares `$(TARGET)` (`p4.m`) with no explicit recipe (relies on `main.m`'s side effect).
  - `src-mpl/cmaple.bat` hardcodes `"c:\program files\maple 18\bin.win\cmaple.exe"`.

### Why `.m` Binaries Break Across Maple Versions
Checked-in `src-mpl/p4.m` begins with magic bytes **`M7R0\n`** — Maple's **raw serialized internal kernel DAG bytecode**, not portable source. Whenever Maplesoft adds or renumbers DAG node types across releases, `read("p4.m")` aborts with errors like:

```text
Error, at offset 17729 in '/usr/local/p4/bin/p4.m', unexpected DAG type: 0,122,(z)
```

Workaround on any Maple version other than Maple 2015:
```bash
cd src-mpl && make -f MakeTexMaple clean && make -f MakeTexMaple all
```

---

## 2. Module Reference (12 Modules)

| Module | Saved As | Dependencies | Key Procedures & Responsibilities |
|---|---|---|---|
| `tools.mpl` | `tools.m` | none | Global state (`rounded`, `user_precision`, `Hardware_precision`), multiplexed file I/O (`openfile`, `closefile`, `closeallfiles`, `writef`, `write_number`), tolerance comparisons (`reduce_llt/gt/gteq/eeq/nneq` at `10^(-user_precision)`), polynomial normalization & pruning (`norpoly*`, `optimizepolynomial*`, `optimizevf`), degree/quasihomogeneous helpers, complex helpers |
| `num_coeff.mpl` | `num_coeff.m` | `tools.m` | `num_coeff(_f, x, y)` — checks if all coefficients are rational |
| `gcd.mpl` | `gcd.m` | `tools.m`, `num_coeff.m` | `my_gcd(_f, _g)` — bivariate GCD over $\mathbb{Q}[x,y]$ (or floats in rounded mode); returns `[reduced_vf, c, gc]` |
| `realroot.mpl` | `realroot.m` | `tools.m` | `real_roots_numeric`, `find_real_roots1`, `find_real_roots11`, `find_real_roots_numeric`, `find_real_roots` — partitions exact vs. `RootOf`/numeric roots |
| `writelog.mpl` | `writelog.m` | `tools.m` | Serialization to `.tab` files: `coeff_degree1/2/3`, `write_vec_field`, `write_vec_field_cylinder`, `write_{saddle,node,weak_focus,strong_focus,semi_elementary,degenerate,separatrice,gcf,curve,isoclines}` |
| `type.mpl` | `type.m` | `tools.m`, `writelog.m` | `jacobian`, `eigenvector`, `translation`, `transformation`, `normalization`, `sing_type`, `saddle`, `node`, `strong_focus`, `semi_elementary`, `degenerate`, `manifold`, `center_manifold`, `separatrice_test` |
| `weakfocus.mpl` | `weakfocus.m` | `tools.m`, `writelog.m` | `weak_focus`, C++ dispatch (`lyapunov`, `preparelyapunovfile`, `readlyapunovresult`), pure-Maple fallback (`lyapunovsym`, `preparelyapunovsym`, `sumtable`, `part_lyapunov_coeff`, `lyp_*`) |
| `blowup.mpl` | `blowup.m` | `tools.m`, `writelog.m`, `realroot.m` | Newton polygon (`assoc_points`, `newton_diagram`, `GAMMA_1`, `quasi_degree`), directional pullbacks (`blowing_up`, `blow_upx`, `blow_upy`, `sing_eigenv`, `blowing_up2`, `blowing_upy2`), blow-up manifolds, sector/index assembly (`put_separatrice`, `make_transformation`, `split_trajectors`, `write_trajectors`) |
| `infinity.mpl` | `infinity.m` | `realroot`, `tools`, `weakfocus`, `writelog`, `type` | Poincaré (`vec_field_diff_chart`, `find_inf_roots`, `find_inf_roots_sing`), PL (`pl_chart`), classification (`type_inf`, `saddle_inf`, `se_inf`, `de_inf`, `change_stab`), disabled `behaviour_inf` |
| `separatingcurves.mpl` | `separatingcurves.m` | implicit (`tools`, `writelog`, `main`) | `findAllSeparatingCurves`, `findSeparatingCurve`, `findSeparatingCurveInChart` — transforms & samples piecewise separating curves across 5 charts |
| `p4gcf.mpl` | `p4gcf.m` (standalone) | none | `FindSingularities()` — factors polynomial and invokes `plots[implicitplot]` for GCF, arbitrary curves, and isoclines |
| `main.mpl` | `main.m` & **`p4.m`** | All except `p4gcf.m` | Entry points called by GUI: `p4main`, `chooseParameterSet`, `ishamiltonian`, `CheckIfGoodPolynomial`, `prepareArbitraryCurve`, `prepareIsoclines`, global defaults |

---

## 3. Notable Implementation Details & Legacy Quirks

- **REDUCE port heritage:** P4 was originally written in **REDUCE** (see `reduce_*` function prefixes, `openfile`/`closefile` emulating `out`/`shut`, `Original file: "find_real_roots.red"`, and untranslated `integrate(f[1], y)` in `weakfocus.mpl:18`).
- **"Numeric" bivariate solver is still symbolic:** `find_real_roots_numeric` (`realroot.mpl`) still calls `map(allvalues, [solve({P, Q}, {x, y})])` and merely wraps the output in `evalf(...)` — it does **not** use homotopy continuation or numerical subdivision, so moderate-degree ($\ge 4$) systems can blow up in Gröbner basis computation.
- **Univariate numeric solver:** `real_roots_numeric` calls `fsolve(f, x, complex, fulldigits)`, keeps $|\operatorname{Im}(z)| \le 10^{-\text{prec}}$, deduplicates via `reduce_eeq`, and sorts ascending.
- **`radsimp` workaround:** `custom.hpp:242-244` defines `MAPLE_SIMPLIFY_EXPRESSIONS` as `try radsimp(simplify(expr), ratdenom) catch: simplify(expr) end try` to avoid a Maple divide-by-zero bug in `radsimp`.
- **Brittle `plots[implicitplot]` AST scraping:** Both `p4gcf.mpl` and `separatingcurves.mpl` factor the polynomial with `factors(...)`, call `plots[implicitplot]` on `grid=[m, m]` where $m = \operatorname{round}(\sqrt{\text{user\_numpoints}}) + 1$, convert Maple `Array` objects via `CURVES_ARRAY_TO_LISTLIST`, and emit space-separated `x y` polylines separated by `,`.
- **Broken `quit(1)` backtick syntax:** `P4InputVF.cpp` wraps generated scripts with ``if normalexit=0 then `quit`(0); else `quit(1)` end if:``. Backticks around `quit(1)` form a **Maple symbol name**, not a call, so nonzero exit status is never returned.
- **Global mutable state everywhere:** No Maple `module` encapsulation; `rounded`, `Digits`, `user_precision`, `ManXPos/Neg`, `ManYPos/Neg`, `currentopenfile`, `user_f`, `user_p`, `user_q` are all mutated globally.
- **Lyapunov MPFR bit-conversion bug:** `weakfocus.mpl` passes `user_precision0 * 2 + 2` as precision bits, claiming decimal-to-binary conversion ($\log_2 10 \approx 3.32$, not `2`).
- **Temp-file leak:** `ssystem(user_removecmd ...)` cleanup for `P4LYP_<rnd>.INP`/`.OUT` is commented out in `weakfocus.mpl:150-153`, with only 1,000 possible random IDs (`irem(rand(), 1000)`).
- **Piecewise loop (`main.mpl:p4main`):** Calls `chooseParameterSet(i)` (`unassign` + `assign` from `*_pieces[i]`) sequentially for `i = 1..numpieces`, appending each piece's study into shared `_vec.tab`, `_fin.tab`, `_inf.tab`, `_fin.res`, `_inf.res` files.
- **Legacy Maple syntax:** Mixes pre-Maple-6 `fi`/`od` with `end if`/`end do`; uses deprecated `combinat[partition]`/`permute` (superseded by `Iterator`), `_EnvExplicit`/`_EnvAllSolutions`/`_EnvTryHard`, `readdata`, and `ssystem`.
- **No blow-up recursion limit:** Can loop indefinitely if a non-isolated factor survives numeric GCD.

---

## 4. Symbolic Primitives Needed to Replace Maple

P4 does **not** need a general-purpose CAS — replacing `p4.m` and `p4gcf.m` requires only this bounded set of algebraic primitives:

1. Exact rationals $\mathbb{Q}$, IEEE `f64`, and MPFR floats (for zero-testing without catastrophic cancellation; note `.tab` outputs are all floats `%g`).
2. Univariate/bivariate/trivariate polynomials + bivariate GCD over $\mathbb{Q}[x,y]$ + square-free factorization.
3. Univariate real root isolation (Sturm / Vincent–Collins–Akritas + Aberth–Ehrlich/Newton) and bivariate real root solving (resultant $\operatorname{Res}_y(P,Q)$ / RUR / interval Newton).
4. $2 \times 2$ eigen-decomposition, affine normal forms, formal power series jets, and polynomial integration (Hamiltonian check).
5. Direct generic port of the complexified integrating factor Lyapunov recurrence (eliminating `lyapunovsym` + disk sumtables).
6. 2D lower-left convex hull (Newton polygon) + quasihomogeneous blow-up pullback & tree traversal.
7. Polynomial substitutions for Poincaré & PL $(p,q)$ compactification charts.
8. Native implicit curve tracer (adaptive quadtree + Marching Squares + exact-gradient Newton projection) replacing `p4gcf.m`.
9. Small polynomial/parameter expression parser.

---

## Related Docs
- [`docs/file-formats-and-ipc.md`](file-formats-and-ipc.md) — exact `.tab` schemas written by `writelog.mpl` and script globals injected by C++.
- [`docs/standalone-tools.md`](standalone-tools.md) — `lyapunov`, `lyapunov_mpf`, `separatrice`, and `mplstrip` invoked from Maple.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — confirmed Maple bugs (`se_inf`, `blowing_up2`, `weak_focus`, `p4gcf`, `separatingcurves`, etc.).
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — Rust crate mapping for eliminating Maple.
