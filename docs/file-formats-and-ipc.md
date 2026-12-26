# File Formats & IPC Contracts

> **Read this when:** modifying the `p4-engine` JSON project schema or WASM DTOs, updating the legacy P4/P5 `.inp` importer, working with `p4-tools` CLI IPC (`lyapunov`, `lyapunov_mpf`, `separatrice`), or referencing archived pre-9.0 `.tab`/`.conf`/Maple formats.

**Rule:** Always update `crates/p4-engine/src/project.rs`, `crates/p4-engine/src/scene.rs`, `web/src/lib/types.ts`, and `web/src/lib/engine.worker.ts` in lockstep. Every numeric write forces `C` locale (`.`, not `,`).

---

## 1. Versioned JSON Project Format (`format_version: 1`) & Web/WASM DTOs

Canonical schema defined in [`crates/p4-engine/src/project.rs`](../crates/p4-engine/src/project.rs) and mirrored in [`web/src/lib/types.ts`](../web/src/lib/types.ts):

```json
{
  "format_version": 1,
  "name": "Untitled",
  "vector_fields": [{ "xdot": "x", "ydot": "-y", "gcf": "0", "params": [] }],
  "separating_curves": [],
  "vf_regions": [],
  "curve_regions": [],
  "study": {
    "mode": "all",
    "numeric": true,
    "precision": 8,
    "precision0": 0,
    "epsilon": 0.01,
    "test_sep": false,
    "taylor_level": 10,
    "numeric_level": 10,
    "max_level": 10,
    "weakness_level": 5,
    "p": 1,
    "q": 1,
    "x0": 0.0,
    "y0": 0.0,
    "x_min": -5.0,
    "x_max": 5.0,
    "y_min": -5.0,
    "y_max": 5.0
  },
  "integration": {
    "h_min": 1e-6,
    "h_max": 0.1,
    "step_size": 0.01,
    "tolerance": 1e-8,
    "max_points": 2000,
    "branch_h_min": 1e-3,
    "use_original_vf": true
  },
  "view": {
    "kind": "disc",
    "projection": -1.0,
    "x_min": -5.0,
    "x_max": 5.0,
    "y_min": -5.0,
    "y_max": 5.0
  },
  "colors": { "background": "#ffffff", "foreground": "#111827", "...": "..." }
}
```

- `study.mode`: `"all"` | `"finite_only"` | `"infinite_only"` | `"one_point"`.
- `view.kind`: `"disc"` | `"plane"` | `"u1"` | `"u2"` | `"v1"` | `"v2"`.
- `vf_regions` / `curve_regions`: `{ "index": usize, "signs": Vec<-1 | 1> }` where `signs.len() == separating_curves.len()`.
- Scene output DTOs (`StudyResult`, `SingularityDto`, `PoincareHopfDto`, `BendixsonDulacDto`, `OrbitDto`, `PolylineDto`, `CrossingDto`, `LimitCycleDto`, `LimitCycleSearchDto`, `ReturnMapSampleDto`, `DirectionArrowDto`, `SaddleConnectionDto`, `AutoPortraitDto`) are defined in [`crates/p4-engine/src/scene.rs`](../crates/p4-engine/src/scene.rs).
  - `StudyResult` includes optional default-backed diagnostics: `poincare_hopf`, `hamiltonian`, and `bendixson_dulac`.
  - `SingularityDto` includes `poincare_index` and supports `kind: "pseudo_equilibrium" | "fold_point"` for piecewise Filippov boundaries.
  - `PolylineDto` includes optional `filippov_mode` (`"crossing" | "sliding" | "escaping" | "tangent"`) and `flow_dir` (`1 | -1`, default `1`).
  - `LimitCycleDto` includes `seed_view` and physical `period`.
  - `SceneSnapshot` includes `connections: Vec<SaddleConnectionDto>`.
  - `ColorPalette` includes default-backed Filippov styling keys: `filippov_sliding`, `filippov_escaping`, `pseudo_equilibrium`, and `fold_point`.

---

## 2. Project Input File: `<name>.inp` *(Imported by `crates/p4-engine/src/inp.rs`)*

The pure-Rust importer reads both legacy P4 and P5 `.inp` files (including P5 files written with missing spaces in region sign rows). Empty strings serialize as `(null)`.

### Legacy P4 Format (line 1 ≠ `"P5"`)
```text
<typeofstudy>           # 0=all, 1=fin, 2=inf, 3=one
<numeric>               # 0 or 1
<precision>
<epsilon>
<testsep>               # 0 or 1
<taylorlevel> <numericlevel> <maxlevel> <weakness>
<x0> <y0>               # if typeofstudy == 3; else <p> <q>
<xdot> <ydot> <gcf>
<numParams>
<label_i> <value_i>     # repeated numParams times
[<precision0>]          # optional trailing int
```

### P5 Format (always written by `P4InputVF::save()`, `P4InputVF.cpp:685-790`)
```text
P5
<typeofstudy>
<x0> <y0>               # if typeofstudy == 3; else <p> <q>
<numVF> <numSeparatingCurves>
<curve_expr_r> <numPoints_r>          # repeated numSeparatingCurves times
<numParams>
<parlabel_0> ... <parlabel_{numParams-1}>
<numVFRegions>
<vfIndex> <s_0> ... <s_{M-1}>         # BUG: save() omits spaces! (lines 742-745)
<numCurveRegions>
<curveIndex> <s_0> ... <s_{M-1}>      # BUG: save() omits spaces! (lines 750-753)
# repeated numVF times:
  <numeric> <precision> <epsilon> <testsep>
  <taylorlevel> <numericlevel> <maxlevel> <weakness>
  <xdot> <ydot> <gcf>
  <parvalue_0> ... <parvalue_{numParams-1}>
[<precision0>]                        # written if != 0
```

**Staleness check (`checkevaluated()`):** compares `lastModified()` of `<name>.inp` against `_vec.tab`, `_fin.tab`, `_inf.tab`.

---

## 3. Window State File: `<name>.conf` *(Archived Pre-9.0 Reference)*

Saved via `QSettings(barename + ".conf", QSettings::NativeFormat)` (`P4StartDlg`, `P4PlotWnd`, `P4ZoomWnd`).
- Stores window positions, sizes, open tool windows, zoom bounds, `allSeps`, and `outputWindow` text.
- **macOS quirk:** `NativeFormat` writes XML/binary plist into `<name>.conf` instead of INI text (should use `QSettings::IniFormat`).
- **Bug:** `QString("P4ZoomWnd").append(zoomid_)` appends raw `QChar(zoomid_)` instead of decimal digits (`P4PlotWnd.cpp:255`, `P4ZoomWnd.cpp:100`).

---

## 4. Maple Scripts Generated by Legacy C++ *(Archived Pre-9.0 Reference)*

Launched via `QProcess::start(getMapleExe(), QStringList(script))` in `QDir::currentPath()` (**stderr is ignored**).

| Operation | Temp Script | Loaded `.m` | Entry Proc | Output Files |
|---|---|---|---|---|
| Full VF study | `<base>.txt` | `p4.m` | `p4main()` | `_vec.tab`, `_fin.tab`, `_fin.res`, `_inf.tab`, `_inf.res` |
| Separating curves | `<base>.txt` | `p4.m` | `findAllSeparatingCurves()` | `_sepcurves.tab` |
| Arbitrary curve prep | `<base>_curve_prep.txt` | `p4.m` | `prepareArbitraryCurve()` | `_veccurve.tab` |
| Isocline prep | `<base>_isoclines_prep.txt` | `p4.m` | `prepareIsoclines()` | `_vecisoclines.tab` |
| GCF plot (per chart) | `<base>.txt` | `p4gcf.m` | `FindSingularities()` | `_gcf.tab` |
| Arbitrary curve plot (per chart) | `<base>.txt` | `p4gcf.m` | `FindSingularities()` | `_curve.tab` |
| Isocline plot (per chart) | `<base>.txt` | `p4gcf.m` | `FindSingularities()` | `_isoclines.tab` |

### Key Globals Injected into Maple
- Paths & tools: `user_bindir`, `user_tmpdir`, `user_lypexe`, `user_lypexe_mpf`, `user_sepexe`, `user_exeprefix`, `user_platform` (`"WINDOWS"` or `"LINUX"` — macOS sends `"LINUX"`), `user_sumtablepath`, `user_removecmd`, `user_simplify`, `user_simplifycmd`.
- Study config: `all_crit_points` (`0..3`), `save_all`, `user_p`, `user_q`, `user_precision0`, `x0`, `y0`, `x_min`, `x_max`, `y_min`, `y_max`.
- Per-piece lists (`*_pieces`): `user_f_pieces`, `user_gcf_pieces`, `user_numeric_pieces`, `epsilon_pieces`, `test_sep_pieces`, `user_precision_pieces`, `taylor_level_pieces`, `numeric_level_pieces`, `max_level_pieces`, `weakness_level_pieces`.
- Parameters: `user_parameters` (appends `_` suffix to avoid Maple keyword collisions) + `<lbl>_pieces` (or `<lbl>` for curves/isoclines).
- Piecewise: `user_curves`, `user_numpointscurves`, `vfregions`, `curveregions`.
- Output paths: `vec_table`, `finite_table`, `finite_res`, `infinite_table`, `infinite_res`, `user_curvesfile`, `curve_table`, `isoclines_table`, `user_file`.

---

## 5. Legacy Primitive Polynomial Encodings *(Archived Pre-9.0 Reference)*

- **`Poly1(t)`:** `N  e_1 c_1  e_2 c_2 ... e_N c_N` (`N >= 1`; zero poly = `1 0 0`).
- **`Poly2_inline(x,y)`:** `N  i_1 j_1 c_1 ... i_N j_N c_N\n`.
- **`Poly2_multi(x,y)`:** `N\n`, then `N` lines of `i j c`.
- **`VF2`:** `Poly2_multi(P)` followed by `Poly2_multi(Q)`.
- **`Poly3_multi(r,co,si)`:** `N\n`, then `N` lines of `e_r e_co e_si c`.
- **`VF3`:** `Poly3_multi(r')` followed by `Poly3_multi(theta')`.
- **`PolyBundle` (`write_gcf`/`write_curve`/`write_isoclines`):**
  - If degree `d == 0`: single line `0\n`.
  - Else: `d  Poly2_inline(R2)`, then `Poly2_inline(U1)`, `U2`, `V1`, `V2`, and (only if `p != 1 || q != 1`) `Poly3_inline(Cylinder)`.

---

## 6. Legacy `.tab` Result File Schemas *(Archived Pre-9.0 Reference)*

### 5.1 `<base>_vec.tab` (`P4ParentStudy::readTables` + `P4VFStudy::readTables`)
```text
P5
<numpieces> <numcurves>
<all_crit_points>
<user_p>
<user_q>
[if all_crit_points == 3: <x_min> <x_max> <y_min> <y_max>]
[for r = 1..numcurves: PolyBundle(user_curves[r])]
[if numcurves > 0:
    <num_vfregions>
    <vfIndex> <s_1> ... <s_numcurves>          (× num_vfregions)
    <num_curveregions>
    <curveIndex> <s_1> ... <s_numcurves>       (× num_curveregions)
]
[for i = 1..numpieces:
    PolyBundle(user_gcf[i])
    VF2(R2)  VF2(U1)  VF2(V1)  VF2(U2)  VF2(V2)
    [if p == 1 && q == 1:
        <singinf: 0|1>
        <dir_vec_field: 1|-1>                  # 1 if d-1 even, -1 if d-1 odd
    else:
        VF3(Cylinder)
    ]
]
```

### 5.2 `<base>_fin.tab` & `<base>_inf.tab` (`P4VFStudy::readPoints`)
- `_fin.tab`: 1 block per piece.
- `_inf.tab`: per piece, **2 blocks** when `(p,q) == (1,1)` ($U_1+V_1$, then $U_2+V_2$; or $U_1, U_2$ if `singinf == 1`), or **4 blocks** when `(p,q) != (1,1)` ($U_1, V_1, U_2, V_2$).
- Each block starts with `<N>`, followed by `N` records discriminated by `typ`:

| `typ` | Kind | Schema |
|---|---|---|
| `1` | Saddle | `1 <x0> <y0>` · `<a> <b> <c> <d>` · `VF2(local)` · `<chart: 0..4>` · `<stype: -1\|1> <Poly1>` (×2 if `chart==0` or `singinf`, else ×1) · `<epsilon>` |
| `2` | Node | `2 <x0> <y0>` · `<stab: -1\|1> <chart>` |
| `3` | Weak focus / Center | `3 <x0> <y0>` · `<stype: -1\|0\|1\|4> <chart>` |
| `4` | Strong focus | `4 <stab: -1\|1> <x0> <y0>` · `<chart>` *(note: `stab` precedes `x0 y0`!)* |
| `5` | Semi-elementary | `5 <x0> <y0>` · `<a> <b> <c> <d>` · `VF2(local)` · `<stype1: 1..8> <stype2: 0\|1> <chart>` · `[1 or 2 Poly1 lines]` · `<epsilon>` |
| `6` | Non-elementary | `6 <x0> <y0>` · `<epsilon>` · `<num_traj>` · for each: `<num_steps>` · `<x0 y0 c1 c2 d1 d2 d3 d4 d>` (reversed) · `<pt_x pt_y>` · `<a11 a12 a21 a22>` · `VF2(local)` · `<Poly1(sep)>` · `<stype: 1..16>` · finally `<chart>` |

### 5.3 `<base>_sepcurves.tab` (`separatingcurves.mpl`)
```text
p5                                  # NOTE: lowercase 'p5' (unlike uppercase 'P5' in _vec.tab)
<user_p> <user_q> <user_precision> <numcurves>
[for each curve:
    <degree>
    Poly2_inline(R2)  Poly2_inline(U1)  Poly2_inline(U2)  Poly2_inline(V1)  Poly2_inline(V2)
    [if p != 1 || q != 1: Poly3_inline(Cylinder)]
    [for each of 5 charts:
        <total_point_count>
        <x1> <y1> <x2> <y2> ... ,   # comma-separated branches; no trailing comma on last
    ]
]
```

### 5.4 Auxiliary Curve & Log Files
- **`<base>_veccurve.tab`, `<base>_vecisoclines.tab`:** single `PolyBundle`.
- **`<base>_gcf.tab`, `<base>_curve.tab`, `<base>_isoclines.tab`:** comma-separated polylines of `<x> <y> ` pairs (**no** leading point count, unlike `_sepcurves.tab`). Empty if degree $\le 0$.
- **`<base>_fin.res`, `<base>_inf.res`:** human-readable plaintext study logs shown in `P4StartDlg`.

---

## 7. Legacy Helper IPC (`P4LYP_*`, `P4SEP_*` — Supported by `p4-tools`)

The pure-Rust CLIs in `crates/p4-tools/` preserve drop-in compatibility with the formats below (minus the legacy bugs noted inline).

### 7.1 Lyapunov (`P4LYP_<rnd>.INP` → `P4LYP_<rnd>.OUT`, `rnd ∈ [0, 999]`)
**`.INP`:**
```text
<prec0 = user_precision0 * 2 + 2>     # BUG: factor 2 instead of ceil(log2(10))
<weakness_level>                      # 3 (quad), 5 (lin+cubic), or user value
<tolerance = 10^(-user_precision)>
<num_terms>
<deg_z> <deg_w> <Re(coeff)> <Im(coeff)>   # repeated num_terms times
```

**`.OUT` (MAPLE mode):**
- Pairs of lines: `<2k+1>\n<V_k as %e>\n`.
- If $|V_k| \ge \text{tolerance}$: `-1\n`, then `1\n<k>\n<V_k as %e>\n`.
- Else: `0\n0\n0\n` (no `-1` sentinel).

*(REDUCE mode writes `off echo$ ... write "V(2k+1)=..." ... out 't$ w:=...$ lyp:=...$`.)*

### 7.2 Separatrix Tangency Check (`P4SEP_<rnd>.TMP`)
```text
<epsilon>
<direction: 1|-1>
<stable: 0|1>
VF2(vf)
<n - 1>
2 <c_2> 3 <c_3> ... <n> <c_n>
```
Deleted immediately by Maple after running `separatrice "<sepfile>"`. Result is exit code only (`0`=fail, `1`=pass — see hazard in [`docs/standalone-tools.md`](standalone-tools.md#2-separatrice-src-guiseparatriceseparatricecpp)).

---

## Related Docs
- [`docs/development.md`](development.md) — pure-Rust crate map and CLI usage.
- [`docs/standalone-tools.md`](standalone-tools.md) — pure-Rust `p4-tools` CLIs and archived legacy tool notes.
- [`docs/architecture.md`](architecture.md) — *(archived)* legacy `P4InputVF` script generation & `QProcess` lifecycle.
- [`docs/symbolic-maple.md`](symbolic-maple.md) — *(archived)* legacy `writelog.mpl` & `p4gcf.mpl`.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — current `.inp`/JSON/export bugs and technical debt audit.
