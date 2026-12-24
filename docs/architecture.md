# P4 Architecture Overview *(Archived — Legacy C++/Qt5 + Maple)*

> **Historical note:** The legacy C++/Qt5 + Maple sources described below were removed after P4 was rewritten in pure Rust + Svelte 5/WebAssembly (`crates/*`, `web/`). This file is retained as historical context.

> **Read this when:** working on historical context from the pre-9.0 desktop application.

---

## 1. High-Level Hybrid Architecture

P4 splits its work across a **Qt5 GUI & numerical ODE host (`p4`)**, a **Maple symbolic engine (`p4.m`, `p4gcf.m`)**, and **three standalone C++ CLI helpers (`lyapunov`, `lyapunov_mpf`, `separatrice`)**, communicating exclusively via **temporary files and subprocess exit codes**.

```mermaid
flowchart LR
    GUI["p4 (Qt5 GUI + RK7/8 Core)<br/>src-gui/p4/"]
    Maple["Maple CLI (p4.m / p4gcf.m)<br/>src-mpl/"]
    Lyp["lyapunov (double)<br/>src-gui/lyapunov/"]
    LypMpf["lyapunov_mpf (GMP/MPFR)<br/>src-gui/lyapunov_mpf/"]
    Sep["separatrice (tangency check)<br/>src-gui/separatrice/"]
    Disk[("Filesystem<br/>.inp, .conf, .txt, _vec.tab,<br/>_fin.tab, _inf.tab, _sepcurves.tab,<br/>_gcf.tab, _curve.tab, _isoclines.tab,<br/>sumtables/sum_tables")]

    GUI -- "writes .txt scripts<br/>spawns QProcess" --> Maple
    Maple -- "writes .tab & .res" --> Disk
    Disk -- "fscanf / readTables / readPoints" --> GUI
    Maple -- "P4LYP_*.INP → .OUT" --> Lyp
    Maple -- "P4LYP_*.INP → .OUT" --> LypMpf
    Maple -- "P4SEP_*.TMP → exit code" --> Sep
    Lyp <--> Disk
    LypMpf <--> Disk
```

**Key implication:** Every symbolic computation, GCF plot, separating curve plot, arbitrary curve plot, and isocline plot currently spawns an external `maple` process via `QProcess` and parses text files written to disk.

---

## 2. Startup Lifecycle & Event Hub

Entry point: `src-gui/p4/main.cpp:128-235`.

1. **CLI parsing** (`handleCommandLineOption`, `handleCommandLineArgument`, `main.cpp:80-123`): accepts one optional `.inp` filename plus:
   - `-e` (`gCmdLineAutoEvaluate`): evaluate immediately on launch.
   - `-p` (`gCmdLineAutoPlot`): plot immediately after evaluation.
   - `-x` (`gCmdLineAutoExit`): auto-evaluate and exit when done.
2. **Qt metadata** (`main.cpp:153-155`): `org = "P4"`, `domain = "gsd.uab.cat"`, `app = "P4"`.
3. **Settings & globals**: calls `readP4Settings()`, allocates `gP4printer` (`QPrinter`), loads `gP4smallIcon` from `getP4BinPath() + "/p4smallicon.ico"` (`main.cpp:164` — fails on Unix because `P4.pro` installs `.png`), creates `gThisVF` (`P4InputVF`), and shows `gP4startDlg` (`P4StartDlg`).
4. **First-run settings gate** (`main.cpp:194-207`): if `readP4Settings()` returns `false` (missing keys or `/Version != gP4version`), forces a modal `P4SettingsDlg`.
5. **Event loop**: runs `gP4app->exec()` and calls `saveP4Settings()` on exit.

### Global Singletons (`src-gui/p4/main.hpp:47-66`, `main.cpp:54-75`)

| Symbol | Type | Role |
|---|---|---|
| `gP4app` | `P4Application*` | `QApplication` subclass owning 6 shared `QFont*` objects (destructor commented out, `P4Application.cpp:61-75`) and acting as the async signal→event hub |
| `gP4startDlg` | `P4StartDlg*` | Top-level window receiving custom `P4Event` messages (`customEvent`, `P4StartDlg.cpp:665-693`) |
| `gThisVF` | `P4InputVF*` | Input model, P5 piecewise config, and Maple `QProcess` orchestrator |
| `gVFResults` | `P4ParentStudy` | Computed math results, plotting state, and 19 `MATHFUNC` function pointers |
| `gLCWindowIsUp` | `bool` | Redirects left mouse clicks on `P4Sphere` to limit-cycle section picking instead of orbits |
| `gActionOnlyPrepareFile` | `bool` | Generate Maple script without running Maple |
| `gActionSaveAll` | `bool` | Include extra algebraic detail in `.res` output |
| `gP4smallIcon`, `gP4printer` | `QPixmap*`, `QPrinter*` | Shared icon and printer instance |

**Async event flow (`P4Event.{hpp,cpp}`, `P4Application.{hpp,cpp}`):** `P4Application` slots (`signalEvaluated`, `signalGcfEvaluated`, `signalCurveEvaluated`, `signalSeparatingCurvesEvaluated`, `signalChanged`, `signalLoaded`, `signalSaved`, `catchProcessError`) wrap raw `void*` payloads inside `P4Event` and call `QCoreApplication::postEvent()` targeting `gP4startDlg`.

---

## 3. Data Model: Input vs. Parent Study vs. Per-Piece Study

Version `8.0.1-beta` is an in-progress **P5** extension supporting **piecewise polynomial vector fields** partitioned by algebraic separating curves $h_k(x,y) = 0$.

### 3.1 `P4InputVF` (`src-gui/p4/P4InputVF.{hpp,cpp}`)
- Owns user inputs for `numVF_` pieces stored as **parallel `std::vector`s**: `xdot_`, `ydot_`, `gcf_`, `numeric_`, `precision_`, `epsilon_`, `testsep_`, `taylorlevel_`, `numericlevel_`, `maxlevel_`, `weakness_`, `parvalue_[vfIdx][paramIdx]`.
- Shared study parameters: `typeofstudy_`, `p_`, `q_`, `x0_`, `y0_`, `precision0_`, `parlabel_[MAXNUMPARAMS]`.
- Piecewise config: `separatingCurves_`, `numPointsSeparatingCurve_`, `vfRegions_` (`{vfIndex, signs}`), `curveRegions_` (`{curveIndex, signs}`), where `signs` is a vector in $\{-1, 0, +1\}^M$.
- Multi-selection helpers (`hasCommon*`, `common*`, `setCommon*`) for batch-editing multiple VFs.
- **Also owns Maple subprocess orchestration** (`evaluate()`, `evaluateGcf()`, `evaluateArbitraryCurve*()`, `evaluateIsoclines*()`, `evaluateSeparatingCurves()`) and region lookup helpers (`getVFIndex_*`).

### 3.2 `P4ParentStudy` (`src-gui/p4/P4ParentStudy.{hpp,cpp}`)
- Owns `std::vector<std::unique_ptr<P4VFStudy>> vf_` and active piece index `K_`.
- Owns study-wide settings: `typeofstudy_`, `typeofview_`, `p_`, `q_`, `plweights_`, `xmin_/xmax_/ymin_/ymax_`, `plotVirtualSingularities_`, `separatingCurves_`, `arbitraryCurves_`, linked lists `firstOrbit_` and `firstLimCycle_`, RK7(8) configs (`config_hma_`, `config_hmi_`, `config_branchhmi_`, `config_step_`, `config_tolerance_`, `config_intpoints_`, `config_dashes_`, `config_kindvf_`), and limit-cycle params (`config_lc_*`).
- Holds **19 raw C function pointers** (`viewcoord_to_sphere`, `sphere_to_viewcoordpair`, `integrate_sphere_orbit`, `integrate_sphere_sep`, `eval_lc`, etc.), dynamically rebound by `setupCoordinateTransformations()` (`P4ParentStudy.cpp:494-614`) and invoked everywhere via `#define MATHFUNC(fn) (*(gVFResults.fn))`.
- Runs `examinePositionsOfSingularities()` (`P4ParentStudy.cpp:625-654`) calling `markSingularity()` to tag each singularity as virtual, standalone, or coinciding across pieces.

### 3.3 `P4VFStudy` (`src-gui/p4/P4VFStudy.{hpp,cpp}`)
- Represents **one** polynomial vector field piece:
  - Raw linked-list polynomials (`P4Polynom::term2*`, `term3*`) for `f_vec_field_[2]`, `vec_field_{U1,U2,V1,V2}_[2]`, `vec_field_C_[2]`, GCF polynomials `gcf_`, `gcf_{U1..V2}_`, `gcf_C_`, and `gcf_points_`.
  - Six raw linked lists of singularities: `firstSaddlePoint_`, `firstSePoint_`, `firstNodePoint_`, `firstSfPoint_`, `firstWfPoint_`, `firstDePoint_`.
  - `std::vector<P4Curves::isoclines> isocline_vector_`, `singinf_` (line of singularities at infinity), and `dir_vec_field_` (antipodal flip flag).

---

## 4. Complete Dialog & Window Inventory (24 Classes)

| Class | Base | Files | Owner | Responsibility |
|---|---|---|---|---|
| `P4StartDlg` | `QWidget` | `P4StartDlg.{hpp,cpp}` | Global `gP4startDlg` | Main window: filename/browse, View (`_fin.res`/`_inf.res`), Plot, Help (`QTextBrowser`), About; hosts `P4FindDlg` & owns `P4PlotWnd`; persists `.conf` |
| `P4FindDlg` | `QWidget` | `P4FindDlg.{hpp,cpp}` | Embedded in `P4StartDlg` | Study controls (Run/Prepare, Study Type, Save All, Load/Save/Evaluate); embeds `P4ParamsDlg`, `P4VectorFieldDlg`, `P4VFSelectDlg` |
| `P4VectorFieldDlg` | `QWidget` | `P4VectorFieldDlg.{hpp,cpp}` | Embedded in `P4FindDlg` | Edits `x'`, `y'`, `Gcf`, `# Params`; hosts `P4VFParams` *(bug: hardcodes index `0`)* |
| `P4VFParams` | `QWidget` | `P4VFParams.{hpp,cpp}` | Embedded in `P4VectorFieldDlg` | Paginated (`MAXNUMPARAMSSHOWN = 4`) `label = value` editor with scrollbar |
| `P4ParamsDlg` | `QWidget` | `P4ParamsDlg.{hpp,cpp}` | Embedded in `P4FindDlg` | Numeric/Algebraic, Test Sep, Accuracy, Precision0, Epsilon, Taylor/Numeric/Max/Weakness levels, `(p,q)` or `(x0,y0)`; `"##"` mixed-value sentinel |
| `P4VFSelectDlg` | `QWidget` | `P4VFSelectDlg.{hpp,cpp}` | Embedded in `P4FindDlg` | P5 multi-VF selector (`1..N`, `"Select All"`), Add/Del, launches `P4SeparatingCurvesDlg` |
| `P4SeparatingCurvesDlg` | `QMainWindow` | `P4SeparatingCurvesDlg.{hpp,cpp}` | `P4VFSelectDlg` | P5 piecewise config: separating curves, VF list, `P4InputSphere` region/curve marking, Eval, Zoom, `P4ViewDlg` |
| `P4InputSphere` | `QWidget` | `P4InputSphere.{hpp,cpp}` | `P4SeparatingCurvesDlg` | Interactive sphere/chart canvas for clicking regions to assign VFs/curve visibility |
| `P4ProcessWnd` | `QWidget` | `P4ProcessWnd.{hpp,cpp}` | `P4InputVF::outputWindow_` | Live Maple stdout viewer (`QPlainTextEdit`) with `Terminate`, `Clear`, `Close` |
| `P4PlotWnd` | `QMainWindow` | `P4PlotWnd.{hpp,cpp}` | `P4StartDlg::plotWindow_` | Main phase portrait window: 2 toolbars, status bar, central `P4Sphere`, owns tool subwindows & `zoomWindows_` |
| `P4Sphere` | `QWidget` | `P4Sphere.{hpp,cpp}` | `P4PlotWnd` & `P4ZoomWnd` | Cached `QPixmap` phase portrait renderer, synced across all views via `sM_sphereList`; shortcuts, mouse orbit/zoom/LC/singularity picking |
| `P4ZoomWnd` | `QMainWindow` | `P4ZoomWnd.{hpp,cpp}` | `P4PlotWnd` | Zoomed region window (`iszoom_ = true`); forwards custom events to `P4PlotWnd` |
| `P4LegendWnd` | `QWidget` (`Tool`) | `P4LegendWnd.{hpp,cpp}` | `P4PlotWnd` | Custom-painted legend of singularity symbols & curve color swatches |
| `P4OrbitsDlg` | `QWidget` (`Tool`) | `P4OrbitsDlg.{hpp,cpp}` | `P4PlotWnd` | Orbit integration: `(x0,y0)`, Forwards/Continue/Backwards, Delete Last/All |
| `P4SepDlg` | `QWidget` (`Tool`) | `P4SepDlg.{hpp,cpp}` | `P4PlotWnd` | Selected singularity info, editable `Epsilon`, Start/Continue/Next/Select Sep |
| `P4IntParamsDlg` | `QWidget` (`Tool`) | `P4IntParamsDlg.{hpp,cpp}` | `P4PlotWnd` | RK7(8) params: Original/Reduced VF, Dots/Dashes, Step, live step label, HMA/HMI/BranchHMI, Tolerance, `# Points` |
| `P4ViewDlg` | `QWidget` (`Tool`) | `P4ViewDlg.{hpp,cpp}` | `P4PlotWnd` & `P4SeparatingCurvesDlg` | View mode (Sphere/Plane/U1/U2/V1/V2), projection point, bounds + Square, unused virtual checkbox |
| `P4LimitCyclesDlg` | `QWidget` (`Tool`) | `P4LimitCyclesDlg.{hpp,cpp}` | `P4PlotWnd` | Transverse section `(x0,y0)-(x1,y1)`, Grid, `# Points`, progress dialog |
| `P4GcfDlg` | `QWidget` (`Tool`) | `P4GcfDlg.{hpp,cpp}` | `P4PlotWnd` | GCF curve plot settings (`# Points`, Precision, Max Memory) via `math_gcf.cpp` |
| `P4ArbitraryCurveDlg` | `QWidget` | `P4ArbitraryCurveDlg.{hpp,cpp}` | Lazy in `P4PlotWnd` | Two-stage arbitrary curve eval (`p4.m`) + per-chart plot (`p4gcf.m`) |
| `P4IsoclinesDlg` | `QWidget` (`Tool`) | `P4IsoclinesDlg.{hpp,cpp}` | `P4PlotWnd` | Per-VF isoclines (`ydot - val*xdot`, incl. `0`/`"inf"`) via 2-stage Maple eval |
| `P4PrintDlg` | `QDialog` | `P4PrintDlg.{hpp,cpp}` | Modal on demand | Export EPS, XFIG, JPEG (optional Printer behind disabled `USE_SYSTEM_PRINTER`), B&W, bg, DPI, linewidth, symbol size |
| `P4AboutDlg` | `QDialog` | `P4AboutDlg.{hpp,cpp}` | Modal on demand | Version, credits, `portrait.png`, button launching `P4SettingsDlg` |
| `P4SettingsDlg` | `QDialog` | `P4SettingsDlg.{hpp,cpp}` | Modal (`main`/`P4AboutDlg`) | Base path, sumtable path, temp path, Maple executable, screen background color |

---

## 5. Rendering & Export Pipeline

### Color Palette (`src-gui/p4/color.{hpp,cpp}`)
- 32-entry **XFig 3.1** RGB table `gXFigToRGB[32]` (`darkgray = 32` is an off-by-one bug if ever indexed).
- Mutable settings: `colour_foreground` (`white`), `colour_background` (`black`), `colour_orbit` (`yellow`), `print_white_bg` (`true`).
- Semantic assignments: saddles (`green2`), stable/unstable nodes & foci (`blue`/`red`), weak foci (`blue2`/`red2`), saddle-node (`magenta`), center (`green2`), selected sep (`gold`), limit cycles (`magenta2`), GCF (`green`), arbitrary curves (`cyan`), isoclines (`pink1`), separating/shaded curves (`brown3`/`brown1`).

### Screen Rendering (`P4Sphere.{hpp,cpp}`, `P4InputSphere.{hpp,cpp}`, `plot_points.*`, `plot_tools.*`)
- Both canvases draw into an offscreen `QPixmap *painterCache_` sized to `size()` (logical pixels — causes blurriness on Retina displays).
- `P4Sphere` keeps `static QVector<P4Sphere*> sM_sphereList` + `next_` chain; global pointers `plot_l` / `plot_p` (`plot_tools.cpp:29-30`) fan out every newly integrated segment to both the main window and all open `P4ZoomWnd` instances.
- Dirty bounding boxes (`paintedXMin_..paintedYMax_`) drive incremental repaints; `anchorMap_` caches rectangular patches for Ctrl-drag zoom boxes and Alt-drag LC sections.
- Resize throttling draws boundary circles + singularities + `"Resizing ..."` overlay and waits 500 ms (`refreshTimeout_`) before full redraw.
- **Paint order (`P4Sphere.cpp:585-626`):** background → sphere/PL circles or equator → separating curves → separatrices → GCF → arbitrary curves → isoclines → orbits → limit cycles → singularity symbols (`6×6` px; hollow outline for virtual, double-cross for coinciding).
- **Line clipping (`plot_tools.cpp:113-210`):** Cohen–Sutherland-style analytical clipping with NaN/Inf guards.

### Printing & Vector Export (`print_points.*`, `print_bitmap.*`, `print_postscript.*`, `print_xfig.*`)
- `print_points` exposes **35 global function pointers** (`print_saddle`, `print_elips`, `print_line`, etc.).
- `P4Sphere::preparePrinting()` scales dimensions to a 15 cm-wide figure at the requested DPI (max height 20 cm), swaps `w_/h_`, rebinds `plot_l`/`plot_p` to `spherePrintLine`/`spherePrintPoint`, runs `print()`, and restores pointers.
- **Backends:**
  - **JPEG / System Printer (`print_bitmap.cpp`):** draws with `QPainter` onto `sP4pixmap` (saved at quality 100) or `gP4printer` (disabled unless `USE_SYSTEM_PRINTER` is defined in `custom.hpp:220`).
  - **EPS (`print_postscript.cpp`):** PS-Adobe-3.0 EPSF-3.0, `reverseYAxis_ = true`, A4 centered (`8.2" × 11.6"`), macros `box`, `vbox`, `dot`, `diamond`, `triangle`, `cross`, `doublecross`, `col0..col31`.
  - **XFig 3.1 (`print_xfig.cpp`):** scales to 1200 DPI coords and 80 DPI stroke width; batches polylines up to `XFIG_LINE_MAXPOINTS = 2000`.

---

## 6. Settings & Path Resolution

- **App settings (`src-gui/p4/p4settings.{hpp,cpp}`):** default `QSettings{}` writes to `~/.config/P4/P4.conf` (Linux), `~/Library/Preferences/cat.uab.gsd.P4.plist` (macOS), or `HKCU\Software\P4\P4` (Windows). Invalidates **all** settings whenever `/Version != gP4version`. Keys: `/Version`, `/BuildDate`, `/InstallPath`, `/SumtablePath`, `/TempPath`, `/MapleExe`, and `/Math` (non-Windows).
- **Path discovery (`src-gui/p4/file_paths.{hpp,cpp}`):**
  1. Checks `getenv("P4_DIR")` (non-Windows).
  2. Falls back to inspecting `QApplication::applicationFilePath()`; if parent dir is `"bin"`, uses grandparent.
  3. Hard fallback: `"/usr/local/p4"` (Unix) or `"C:\Program Files\P4"` (Windows).
- **Maple default (`file_paths.cpp:256-320`):** Windows queries `HKLM\Software\Waterloo Maple\CURRENT_MAPLE`; Linux & macOS simply return `"maple"` (relying solely on `PATH`).

---

## Related Docs
- [`docs/numerical-core.md`](numerical-core.md) — C++ data structures, RK7(8), charts, separatrices, limit cycles.
- [`docs/file-formats-and-ipc.md`](file-formats-and-ipc.md) — exact `.inp`, `.tab`, `.conf`, and `QProcess` script schemas.
- [`docs/build-and-macos-porting.md`](build-and-macos-porting.md) — Qt 6, Apple Silicon, Retina HiDPI, and `.app` bundle blockers.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — verified bugs across GUI, rendering, and export.
