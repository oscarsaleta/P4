# File Formats & IPC Contracts

> **Read this when:** modifying the `p4-engine` JSON project schema or WASM DTOs, updating the legacy P4/P5 `.inp` importer, or working with `p4-tools` CLI IPC (`lyapunov`, `lyapunov_mpf`, `separatrice`).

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
  "colors": { "background": "#ffffff", "foreground": "#0f172a", "...": "..." }
}
```

- `study.mode`: `"all"` | `"finite_only"` | `"infinite_only"` | `"one_point"`.
- `study.precision` / `study.precision0`: `study.precision` is the zero-test tolerance exponent $10^{-n}$ (legacy P4 *Accuracy*, default `8`). `study.precision0` is retained for schema compatibility, while the engine always uses automatic arbitrary-precision `MpFloat` working digits (`precision0 = 0`, i.e., `max(2 * precision + 20, 40)`).
- `view.kind`: `"disc"` | `"plane"` | `"u1"` | `"u2"` | `"v1"` | `"v2"`.
- `vf_regions` / `curve_regions`: `{ "index": usize, "signs": Vec<-1 | 1> }` where `signs.len() == separating_curves.len()`.
- Scene output DTOs (`StudyResult`, `SingularityDto`, `PoincareHopfDto`, `BendixsonDulacDto`, `OrbitDto`, `PolylineDto`, `CrossingDto`, `LimitCycleDto`, `LimitCycleSearchDto`, `ReturnMapSampleDto`, `DirectionArrowDto`, `SaddleConnectionDto`, `AutoPortraitDto`, `SeparatrixBranchInfo`, `SeparatrixUpdateDto`) are defined in [`crates/p4-engine/src/scene.rs`](../crates/p4-engine/src/scene.rs).
  - `StudyResult` includes `fin_log_extended` and `inf_log_extended` (default-backed) alongside `fin_log` and `inf_log`, plus optional default-backed diagnostics: `poincare_hopf`, `hamiltonian`, and `bendixson_dulac`.
  - `SingularityDto` includes `poincare_index`, optional `sectors` (counterclockwise `"hyperbolic" | "elliptic" | "parabolic"` labels for non-elementary points), optional `extended_details` (per-singularity extended analytical description), and supports `kind: "pseudo_equilibrium" | "fold_point"` for piecewise Filippov boundaries.
  - `OrbitDto` includes optional default-backed `sing_index` and `branch_index` identifiers linking separatrix traces back to their owning singularity and branch.
  - `SeparatrixBranchInfo` reports per-branch metadata and live status (`sing_index`, `branch_index`, `kind`, `source`, `chart`, `default_epsilon`, `active_epsilon`, `plotted`, `stop_reason`, `point_count`); `SeparatrixUpdateDto` bundles updated `separatrices`, `connections`, and `branches` after per-branch plot, continue, or remove operations.
  - `PolylineDto` includes optional `filippov_mode` (`"crossing" | "sliding" | "escaping" | "tangent"`), `sep_kind` (`"stable" | "unstable" | "center_stable" | "center_unstable"`), and `flow_dir` (`1 | -1`, default `1`).
  - `LimitCycleDto` includes `seed_view` and physical `period`.
  - `SceneSnapshot` includes `connections: Vec<SaddleConnectionDto>`.
  - `ColorPalette` uses the 28-key High-Contrast P4 Classic Light defaults (`foreground: "#0f172a"`), adds default-backed keys `selected_sep`, `weak_focus_unknown`, `degenerate_inf`, and Filippov keys `filippov_sliding`, `filippov_escaping`, `pseudo_equilibrium`, `fold_point`, and accepts `#[serde(alias = "saddle_node")]` for `semi_elementary`.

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

### P5 Format (line 1 == `"P5"`)
```text
P5
<typeofstudy>
<x0> <y0>               # if typeofstudy == 3; else <p> <q>
<numVF> <numSeparatingCurves>
<curve_expr_r> <numPoints_r>          # repeated numSeparatingCurves times
<numParams>
<parlabel_0> ... <parlabel_{numParams-1}>
<numVFRegions>
<vfIndex> <s_0> ... <s_{M-1}>         # Note: legacy files may omit spaces between sign tokens; inp.rs handles both
<numCurveRegions>
<curveIndex> <s_0> ... <s_{M-1}>      # Note: legacy files may omit spaces between sign tokens; inp.rs handles both
# repeated numVF times:
  <numeric> <precision> <epsilon> <testsep>
  <taylorlevel> <numericlevel> <maxlevel> <weakness>
  <xdot> <ydot> <gcf>
  <parvalue_0> ... <parvalue_{numParams-1}>
[<precision0>]                        # written if != 0
```

---

## 3. Helper CLI IPC (`P4LYP_*`, `P4SEP_*` — Supported by `p4-tools`)

The pure-Rust CLIs in `crates/p4-tools/` implement the formats below.

### 3.1 Lyapunov (`P4LYP_<rnd>.INP` → `P4LYP_<rnd>.OUT`, `rnd ∈ [0, 999]`)
**`.INP`:**
```text
<prec0>                               # precision hint for lyapunov_mpf
<weakness_level>                      # 3 (quad), 5 (lin+cubic), or user value
<tolerance = 10^(-user_precision)>
<num_terms>
<deg_z> <deg_w> <Re(coeff)> <Im(coeff)>   # repeated num_terms times
```

**`.OUT` (`MAPLE` mode):**
- Pairs of lines: `<2k+1>\n<V_k as %e>\n`.
- If $|V_k| \ge \text{tolerance}$: `-1\n`, then `1\n<k>\n<V_k as %e>\n`.
- Else: `0\n0\n0\n` (no `-1` sentinel).

*(`REDUCE` mode writes `off echo$ ... write "V(2k+1)=..." ... out 't$ w:=...$ lyp:=...$`.)*

### 3.2 Separatrix Tangency Check (`P4SEP_<rnd>.TMP`)
```text
<epsilon>
<direction: 1|-1>
<stable: 0|1>
<num_terms_p>
<exp_x> <exp_y> <coeff>               # repeated num_terms_p times (vf_p)
<num_terms_q>
<exp_x> <exp_y> <coeff>               # repeated num_terms_q times (vf_q)
<num_terms_s>
<exp> <coeff>                         # repeated num_terms_s times (univariate series)
```
Parsed strictly by `crates/p4-analysis/src/separatrice.rs` (accepts `0`-term polynomials, rejects negative exponents, invalid flags, and trailing tokens). Result is exit code only (`0`=fail, `1`=pass, `2`=error — see [`docs/standalone-tools.md`](standalone-tools.md)).

---

## Related Docs
- [`docs/development.md`](development.md) — pure-Rust crate map and CLI usage.
- [`docs/standalone-tools.md`](standalone-tools.md) — pure-Rust `p4-tools` CLIs.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — current `.inp`/JSON/export bugs and technical debt audit.
