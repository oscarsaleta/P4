# Known Bugs, Issues & Technical Debt Audit *(Historical Legacy Audit)*

> **Historical note:** All legacy C++/Qt5/Maple modules audited below were removed after their fixes were carried forward into the pure-Rust crates (`crates/*`) and Svelte 5 web app (`web/`).

> **Read this when:** reviewing which legacy bugs were fixed in the pure-Rust rewrite.

All bugs below were verified directly against `main` (`054303b8`, v8.0.1-beta).

---

## 1. P0 — Critical Bugs (Wrong Math, Crashes, UAF, Double-Free, Overflows)

### C++ Numerical Core (`src-gui/p4/`)
| File & Line | Bug & Impact | Fix |
|---|---|---|
| `math_charts.cpp:1022-1025, 1043-1044` | `eval_r_vec_field` and `eval_U1_vec_field` evaluate `vf_.back()` instead of `vf_[K_]` (while reading `gcf_` from `[K_]`). Breaks all P5 piecewise systems with $>1$ VF. | Replace `.back()` with `[gVFResults.K_]`. |
| `math_desep.cpp:483-569` | `plot_sep_blow_up` never increments loop variable `t` (`t += h` missing). All 100 Taylor points sit at $(0,0)$ and blow-up integration starts at the singularity. | Add `t += h;` and guard bounds. |
| `math_regions.cpp:428,475,521` & `P4InputVF.cpp:3801` | Inverted PL tag check: tests `if (pcoord[0])` → `R2` else `cyl`, but `0.0` is `R2` and `1.0` is `cyl`. Breaks all piecewise PL queries. | Invert condition (or replace with typed enum). |
| `math_regions.cpp:554` | `isInTheSameRegion` checks `eval_curve(*i, testpt) < 1e-8` instead of `> 1e-8` for negative regions — rejects valid same-region points. | Restore `> 1e-8`. |
| `P4InputVF.cpp:3648-3657` | `resampleGcf` deletes tail node recursively (`delete sepx;`) causing UAF on `sep->dashes = 0`, and overwrites head pointer `sep = sep->nextpt` leaking prior nodes. | Track previous node properly or store in `std::vector`. |
| `structures.hpp:322-337`, `P4VFStudy.cpp:399,410,428,1085` | Dummy symmetry copies (`notadummy == false`) alias raw `separatrice`/`blow_up` pointers, yet destructors unconditionally `delete` them → immediate double-free. | Check `notadummy` or switch to `std::shared_ptr`/indices. |
| `math_charts.cpp:1227-1228, 1285-1286` | `plsphere_to_viewcoordpair_discontinuous{x,y}` call `plsphere_annulus` with `p` twice instead of `p` then `q` → `ap - aq == 0` → `0/0 = NaN`. | Pass `q[0], q[1], q[2]` on second call. |
| `math_orbits.cpp:343, 398, 422` | `integrate_lyapunov_orbit` and `V2` branch of `integrate_poincare_orbit` overwrite `hhi = hhi0` after every step, discarding RK7(8) adaptive step size. | Preserve updated `hhi`. |
| `math_numerics.cpp:333-345` | `rk78` loops **infinitely** if `f[0]`/`f[1]` become `NaN`/`Inf`, because exit requires finite non-NaN even at `hmi`. | Abort immediately and return error status on non-finite RHS/state. |

### Standalone Tools (`src-gui/lyapunov*`, `src-gui/separatrice/`)
| File & Line | Bug & Impact | Fix |
|---|---|---|
| `lyapunov_mpf/readvf_mpf.cpp:94-95` | Calls `mpfr_set_default_prec(200)` **immediately after** `SetMPFPrecision(prec0)`, discarding user precision! Also `prec0 <= 0` loops to 10,000 bits and exits `1`. | Compute `ceil(digits * log2(10))` directly; remove line 95. |
| `lyapunov_mpf/lypcoeff_mpf.cpp:118-120, 155-157` | `diff()` and `G()` call `delete_coeff(f)` then `f = w; w = w->next_poly;` where `w` was just freed → severe UAF & list corruption. | Advance `w = w->next_poly;` before `delete_coeff(f)` (matching `lypcoeff.cpp`). |
| `lyapunov*/lypcoeff*.cpp:205-227, 230-250` | Uninitialized, **unterminated** `char a[DIM1]` passed to `atoi(a)`: 1-digit token after 2-digit token parses as `20` instead of `2`! Silently corrupts `weakness_level >= 5`. | NUL-terminate `a[j] = '\0'`, bounds-check, or parse with `strtol`. |
| `lyapunov*/polynom*.cpp:259-269, 308-314` | `prod_poly` frees by-value pointer `f` on zero operand and reassigns local `f = new poly` → dangling pointer + double-free + leak in caller. | Return result or pass `poly**` / use `std::vector`. |
| `lyapunov*/createtbl*.cpp:37-86` | `char s2[10]` overflows on paths (or `"sum100.tab"`); unbounded `sprintf` into `s1[220]`; unquoted `system("mv ...")` shell injection. | Use `std::filesystem` + `std::string`, no `system()`. |
| `lyapunov_mpf/lyapunov_mpf.cpp:226-252` | Prints `mpfr_t` `V` via `mpfr_get_d(..., MPFR_RNDN)` (`%e`, 6 digits). Nonzero $\lvert V\rvert < 5 \times 10^{-324}$ outputs `0.000000e+00` with `ok = 1` → Maple misclassifies weak focus as center. | Format with `mpfr_fprintf(..., "%.Re", V)`. |
| `separatrice/separatrice.cpp:484-485` | No `fp == nullptr` check after `fopen` → segfault. | Check `fp` and return distinct error code. |
| `separatrice/separatrice.cpp:439..496` & `type.mpl:546` | Parse errors call `exit(1)` (same as "valid"!) and Maple treats **every** nonzero exit code (`1`, `127`, `139`, `255`) as valid separatrix! | Use `0`=fail, `1`=pass, `>=2`=error and check all explicitly. |
| `separatrice/separatrice.cpp:324-386` | Unbounded `for (;;)` loops in `find_step` hang forever on non-monotonic $r(t)$, `epsilon == 0`, `direction == 0`, $S(0)^2 \ge b$, or `Inf`/`NaN`. | Add iteration cap, finiteness checks, and input validation. |
| `separatrice/separatrice.cpp:224` | `if (diff_slope[i] > a)` is `false` for `NaN` → silently returns `1` (pass). | Guard with `!std::isfinite(diff_slope[i])`. |

### Maple Symbolic Engine (`src-mpl/`)
| File & Line | Bug & Impact | Fix |
|---|---|---|
| `infinity.mpl:487` | `se_inf` hardcodes `subs({z1=x+1, z2=0}, f[1])` instead of `x + x0` — misclassifies semi-hyperbolic infinite singularities when $x_0 \neq 1, L_1 = 0$. | Use `x + x0`. |
| `blowup.mpl:1070, 1078` | Missing `trf :=` in `else` (`xpos != 1`) branch of `blowing_up2`, reusing previous `+x` transform and corrupting blow-down history. | Add `trf :=`. |
| `weakfocus.mpl:18` | Calls REDUCE `integrate(f[1], y)` instead of Maple `int(f[1], y)` — Hamiltonian function prints unevaluated. | Replace with `int`. |
| `p4gcf.mpl:40` | `fp = fopen(...)` uses `=` instead of `:=` — `fclose(fp)` errors on constant GCF/curves. | Use `:=`. |
| `separatingcurves.mpl:34, 51` | References undefined `gcff` (copy-paste from `write_gcf`) and closes wrong file handle `user_file` on error. | Fix variable names. |
| `infinity.mpl:418` | `and coeff(...,y,1) then` missing `= 0` → Maple boolean error. | Add `= 0`. |
| `type.mpl:377,412,454,461,487,494,502` | `manifold`/`center_manifold` retry loop passes `dir = 1` instead of `-1` on $x < 0$ branch, and evaluates `subs(y=sep, vf2)` instead of `subs(y=0, vf2)`. | Pass `dir` and substitute `y=0`. |

### GUI & Persistence (`src-gui/p4/`)
| File & Line | Bug & Impact | Fix |
|---|---|---|
| `P4InputVF.cpp:740-753` | `save()` writes `vfIndex` and `signs[k]` with **no space separator**, breaking reload whenever `numSeparatingCurves_ > 0`. | Add `' '` delimiters. |
| `P4ParentStudy.cpp:307` | `separatingCurves_.clear()` is called **inside** the `for` loop, discarding every curve except the last. | Move `.clear()` before the loop. |
| `P4VectorFieldDlg.cpp:208-216` | `updateDlgData()` hardcodes index `[0]` — switching VFs in `P4VFSelectDlg` shows VF 0's equations. | Restore multi-VF common-value helpers. |
| `P4InputVF.cpp:3509-3517` | `unmarkCurveRegion()` calls `signs.reserve(sizeof(int)*N)` and writes `signs[i]` without `resize()` → UB. | Use `signs.resize(N)`. |
| `P4InputVF.cpp:2459-2462` | `prepareGcf_LyapunovR2` emits stray `0`/`1`/`0` digits before `user_x2`/`y1`/`y2` → invalid Maple syntax. | Remove extra stream insertions. |
| `P4InputVF.cpp:2872-2873` | `prepareIsoclines` swaps `user_x1 := 1.0` and `user_x2 := -1.0`. | Swap back to `-1.0` / `1.0`. |

---

## 2. P1 / P2 — High & Medium Bugs

- **Uninitialized reads (UB):** `dashes`/`dir` omitted in `U2`/`V2` branches (`math_orbits.cpp:306,341`, `math_separatrice.cpp:292`); `p1[3]` passed uninitialized to `new orbits` (`math_limitcycles.cpp:396-409`); missing `case chart_U2:` in `plot_sep_blow_up` (`math_desep.cpp:374-387`); `pcoord[3]` uninitialized on iter 0 if `dashes != 0` (`math_separatrice.cpp:915,935`, `math_gcf.cpp:240`).
- **Limit cycles (`math_limitcycles.cpp`):** Infinite loop when `eval_orbit(p3)` returns `true` with `pf2 >= p2` (`:314-323, 362-371`); midpoint-only accuracy ($`O(\text{grid})`$); no stability classification; `storeLimitCycle` integrates repelling cycles **forward** (`:412`), spiraling away.
- **Root-finding (`math_numerics.cpp:81`):** `regula_falsi` checks `f(y) < sPrecision2` without `fabs()`, exiting immediately on negative `f(y)`; no iteration caps in `bisection`/`regula_falsi`/`newton`.
- **Chart/GCF typos:** `chart_V2` evaluates `gcf_U2_` instead of `gcf_V2_` (`math_separatrice.cpp:689`, `P4VFStudy.cpp:723`); `integrate_blow_up` ignores refined `h_min`/`h_max` (`math_desep.cpp:147-148`); `vfResultsK` cached before `prepareVfForIntegration` (`math_separatrice.cpp:630`, `math_desep.cpp:97,372`).
- **Data/memory bugs:** `blow_up_points` ctor ignores non-null `ve` & dtor leaks `sep` (`structures.hpp:273-300`); `deleteLastOrbit` leaks `orbits` struct (`math_orbits.cpp:184`); `markSingularity` mutates by-value copy (`math_regions.cpp:702-710`); `readSemiElementaryPoint` case 1 skips reading `N` (`P4VFStudy.cpp:505`); `P4ParentStudy.cpp:252` over-reserves `vf_` by `8×`; `readArbitraryCurve` never closes `fp` (`P4ParentStudy.cpp:364`); `P4InputVF::deleteSeparatingCurve` leaves stale sign columns (`:3310-3311`); `readTerm2/3` vector overloads skip `p.clear()`; `dumpPoly1` forgets `s += t;` (`math_polynom.cpp:191`); `lyapunov*` `malloc`/`delete` mismatch, `argc == 2` crash, `feof` off-by-one, ignored `argv[5]` on Unix, `sumtables` vs `sum_tables` mismatch; `P4InputVF` ignores stderr and leaks `QMetaObject::Connection`; `separatrice` `l == 0` EOF bug and `atan2(0,0)`.
- **Rendering & export bugs:** `P4Sphere::plotPoint` sets `paintedXMax_ = x - SYMBOLWIDTH/2` (`:1049`); `printPoint(semi_elementary*)` prints twice (`:2112-2201`); `print_postscript.cpp` drops degenerate points in B&W mode (`:560-605`), emits invalid `[DS ) 0 setdash` (`:670`), and `doublecross` has `11.5` instead of `1.5` (`:1030`); `print_xfig.cpp:1007-1021` omits final `xfig_line_finish()`; `color.hpp:64` `darkgray = 32` off-by-one; `P4.pro:34` installs `.png` while `main.cpp:164` loads `.ico`; `P4PlotWnd.cpp:255` & `P4ZoomWnd.cpp:100` append raw `QChar(zoomid_)`.
- **Maple minor bugs:** `blowup.mpl:367` wrap-around elliptic set omits `{13..16}`; `infinity.mpl:102,109` dead `behaviour_inf` bugs; `type.mpl:212` leaked globals in `node`; `type.mpl:303` mislabeled `"stable"` for `stype = 5`; `realroot.mpl:169,181` prints `f[1]` twice; `tools.mpl:212` `evalf(norpoly(_f), x)` parens bug; `P4InputVF.cpp` backtick `` `quit(1)` `` symbol bug; `src-mpl.pro` omits `separatingcurves.tex`.

---

## 3. Open GitHub Issues Cross-Reference (`oscarsaleta/P4`)

| Issue | Title | Root Cause / Context |
|---|---|---|
| `#7` | `[Mac] No P4 icon in macOS dock` | `CONFIG -= app_bundle` + no `.icns`/`Info.plist` + `.png`/`.ico` mismatch (`docs/build-and-macos-porting.md`) |
| `#28` | `compile_install_p4` unexpected behavior when installed in both root and home | Branch logic in `compile_install_p4:682-691` (`if installed_root ... elif installed_home ...`) |
| `#40` | Simplify `P4InputVF` evaluate code | 6 copy-pasted `evaluate*` `QProcess` methods + leaked `QMetaObject::Connection` (`docs/architecture.md`) |
| `#47` | Improve integration near separating curves | Crude `branchhmi` step-halving without exact root-finding or Filippov analysis (`docs/numerical-core.md`) |
| `#75` | `iOS Monterey y P4` (macOS Monterey) | Intel `/usr/local` paths, dead Ruby Homebrew script, missing Apple Silicon / Qt 6 support |
| `#76` | `[Error] Multiprecision mpfr library was not found` | `mpfr_test` in `compile_install_p4:129` omits `/opt/homebrew/include` (and links via `clang`) |

---

## 4. Structural Technical Debt

1. **Pervasive global mutable state:** `gVFResults`, `gThisVF`, `gP4app`, `gP4startDlg`, `gVFResults.K_`, `MATHFUNC` pointers, static `sU/sA/sB`/`sVecField` — blocks unit testing and parallelism.
2. **Manual linked lists & recursive destructors:** Cache-hostile pointer chasing, stack overflow on long orbits, pervasive leaks & double-frees.
3. **UI coupled into numerical inner loops:** `math_orbits`, `math_separatrice`, `math_desep`, `math_limitcycles` call Qt widget callbacks directly.
4. **Repository duplication (resolved in Phase 0):** Drifted `QtCreator/` copy, committed ELF binaries, dead `tables.hpp`, and obsolete `.travis.yml` were removed.
5. **External Maple dependency:** Fragile `M7R0` `.m` binaries, slow `solve`/`allvalues` in "numeric" mode, brittle `plots[implicitplot]` scraping.

---

## Related Docs
- [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) — full Qt 6 & Apple Silicon fix list.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — structural elimination of these bug classes.
- [`docs/engineering-standards.md`](engineering-standards.md) — regression suite to prevent regressions.
