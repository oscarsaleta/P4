# P4 User Guide

P4 (Polynomial Planar Phase Portraits) analyzes and plots qualitative phase portraits of planar polynomial vector fields and piecewise polynomial systems on Poincaré and Poincaré–Lyapunov `(p, q)` compactifications.

Everything runs locally on your own computer — either in your browser (with offline PWA support) at [https://oscarsaleta.github.io/P4/](https://oscarsaleta.github.io/P4/) via WebAssembly inside a Web Worker, or inside the standalone Windows/macOS/Linux desktop app. No server, Maple, or Qt installation is required; see the [README](../README.md) for installation instructions.

## 1. Defining a Vector Field

In the **Equations** tab:

- Enter polynomial expressions for `dx/dt` and `dy/dt` using variables `x` and `y` and operators `+`, `-`, `*`, `/`, `^`.
- Leave `GCF` as `0` to compute and remove `gcd(P, Q)` automatically, or supply a polynomial factor.
- Add named **Parameters** (e.g. `mu = 0.2`, `a = sqrt(2)`, `k = Pi/4`). Exact rational values stay exact (`RBig`); irrational constants trigger arbitrary-precision arithmetic (`MpFloat`).
- For **piecewise** systems, add multiple vector field pieces, define **Separating Curves** (`f(x, y) = 0`) in the **Piecewise** tab, and map sign vectors (`-1, +1`) to each vector field index.

## 2. Running a Qualitative Study

In the **Study** tab:

- **Mode**: `All (Finite + Infinite)`, `Finite only`, `Infinite only`, or `One point`.
- **Weights `(p, q)`**: `(1, 1)` selects the standard Poincaré sphere compactification. Other positive integers select Poincaré–Lyapunov compactification with inner annulus radius `0.25`.
- **Zero tol. (`10⁻ⁿ`)** (JSON `precision`, legacy P4 *Accuracy*, default `8`): exponent $n$ such that values with $|v| < 10^{-n}$ are treated as zero during singularity classification, root verification, and Lyapunov constant checks. Arbitrary-precision `MpFloat` working digits (`dashu-float`) are sized automatically ($\max(2n + 20, 40)$ digits).
- **Weakness level**: maximum Lyapunov constant order `V_k` for weak foci/centers.
- **Max blow-up**: recursion limit for Newton-polygon quasi-homogeneous blow-up of non-elementary singularities.

Click **Run Study** to run the analysis in the background Web Worker. Use **Cancel** at any time to abort and reset the worker.

## 3. Reading Singularity Symbols & Diagnostics

| Symbol | Singularity Type |
|---|---|
| Filled square | Elementary saddle (green), stable node (blue), unstable node (red) |
| Filled diamond | Strong/weak focus (sky blue stable, orange unstable), undetermined weak focus (foreground), or center (green) |
| Filled upward triangle | Semi-elementary singularity: saddle-node (magenta), saddle (green), stable node (blue), unstable node (red) |
| Ringed dot | Filippov pseudo-equilibrium (piecewise systems) |
| Hollow diamond | Filippov fold / tangency point (piecewise systems) |
| `×` cross | Non-elementary (degenerate) singularity (foreground) |

Orbits use forest green on light backgrounds and yellow on dark backgrounds so they never collide with royal-blue stable separatrices or crimson unstable separatrices; center-manifold separatrices use cyan (center-stable) and amber (center-unstable). When a system has a degenerate line of singularities at infinity (`sing_inf`), the Poincaré disc boundary is stroked in solid emerald (`degenerate_inf`) and noted in the legend.

Use the **Singularities** (including each point's Poincaré index, color-coded `H`/`E`/`P` sector sequence badges for non-elementary points, and an expandable `▸`/`▾` extended-details row per singularity), **Finite Log**, and **Infinite Log** tabs below the plot for classification details and Poincaré–Bendixson indices. Toggle **Short / Extended** beside **Raw / Formatted** on the Finite and Infinite Log tabs to switch between compact summaries and extended analytical descriptions (Jacobian, eigenvalues, eigenvectors, normal forms, Taylor separatrices, step-by-step blow-up logs, ordered sectors, and counterclockwise ASCII sector diagrams). For smooth Poincaré studies, the diagnostics strip automatically reports:

- **Poincaré–Hopf index sum** on $S^2$ (`Σ ind(p) = 2` for isolated singularities).
- **Exact Hamiltonian** $H(x, y)$ when $\partial_x P + \partial_y Q \equiv 0$.
- **Bendixson–Dulac divergence check** certifying non-existence of limit cycles when $\mathrm{div}(P, Q)$ has constant nonzero sign on $\mathbb{R}^2$.
- **Candidate homoclinic/heteroclinic connections** detected between saddle separatrices.

## 4. Interactive Plot Tools

Select a click mode above the canvas or use the **Tools** tab:

- **Parameter Explorer** (**Equations** tab): drag sliders with configurable `min`/`max`/`step` or use **Play/Pause** (bounce/wrap) to scrub numeric parameters and watch studies, separatrices, orbits, and direction fields update live.
- **Auto Portrait**: one-click balanced phase portrait that plots all separatrices, flags candidate homoclinic/heteroclinic saddle connections, and seeds evenly spaced global orbits.
- **Direction Field & Flow Arrows**: toggle normalized quiver arrows (with adjustable density) and directional arrowheads along orbits, separatrices, and limit cycles in both the canvas and exported figures.
- **Orbits**: click the canvas (in Orbit `+`, `-`, or `±` mode) or enter `(x, y)` manually to integrate trajectories with adaptive RK7(8). Use **Continue** to extend the most recent orbit from its terminal point, or **Undo**/**Clear** to remove orbits.
- **Separatrices**: click **Plot All Separatrices** to compute all branches, or select a singularity with **Pick Sep.** on the canvas (or the **Sep.** button in the **Singularities** table) to open the **Separatrix Inspector**. There you can step through branches one by one with live point counts and stop reasons, highlight the active branch in gold across the main plot and Zoom Views, tune per-branch `Epsilon` and quick RK7(8) overrides (`h_max`, `max pts`, `tol`), and run **Start / Re-integrate**, **Continue**, **Select Next**, **Integrate Next**, **Remove**, or **Plot All for Point**.
- **Arbitrary Curves & Isoclines**: plot implicit curves `g(x, y) = 0` or isoclines `Q - k·P = 0` (leave slope empty for vertical nullcline `P = 0`). Use **Undo** to remove the last plotted curve or isocline without clearing the rest.
- **Limit Cycles**: click two endpoints on the canvas (or enter `[x0, y0]–[x1, y1]`) defining a transverse Poincaré section in either Cartesian `R²` or the active compactified view (including Poincaré discs and outer Poincaré–Lyapunov annuli). P4 reports both the Floquet multiplier `μ` and physical period `T`, and plots an interactive return-map sparkline of $g(s) = P(s) - s$.
- **Filippov Piecewise Visualization**: separating curves automatically style **crossing** (dashed), **sliding** (thick solid amber), and **escaping** (dotted magenta) segments distinctly, with pseudo-equilibria and fold/tangency points listed in the Singularities table.
- **Zoom Views**: click **+ Zoom View** to open secondary synchronized viewports (`Plane`, `Disc`, `U1`, `U2`, `V1`, `V2`).
- **Pan & Zoom**: drag to pan, scroll wheel to zoom, and click **Reset view** (or press `R`) to recenter.
- **Expanding panels**: double-click the **Singularities**, **Finite Log**, or **Infinite Log** tab—or click the diagonal-arrow button to the right of **Raw**—to expand the output panel vertically and hide the plot. Click the matching button beside **Reset view** at the bottom right of the plot to expand the plot area and hide the output panel. Expanded buttons switch to inward arrows to restore the default layout, and pressing `Esc` also restores both panels.
- **Singularity Hover-Linking**: hover a row in the **Singularities** table to highlight its marker across the main canvas and all Zoom Views, or hover a marker on the canvas to highlight its table row.
- **Keyboard Shortcuts**: `1`–`6` switch canvas tools, `R` resets view, `Cmd/Ctrl+Z` undoes the last plotted overlay, `A` runs Auto Portrait, `F` toggles the direction field, `?` opens Help, and `Esc` returns to Pan mode.

## 5. Saving, Sharing, Importing & Exporting

- **Share link (`#p4=...`)**: click **Share** in the top bar to encode the current project (delta-compressed with `deflate-raw`) into the URL fragment and copy the link to your clipboard. Opening a `#p4=...` link loads the exact phase portrait directly in the browser with no backend server.
- **Save JSON / Import JSON or `.inp`**: save projects in the versioned P4 JSON format or import legacy P4/P5 `.inp` files. Projects also autosave to `localStorage`.
- **Export dropdown menu**: click **Export** in the plot toolbar to download vector **SVG**, vector **PDF 1.4**, standalone **TikZ/LaTeX**, or high-DPI **PNG** (`1×`, `2×`, `3×`) generated by the shared pure-Rust `p4-export` engine, and toggle **Include legend** or select the PNG resolution.

## 6. Appearance, Updates & Build Info

- **Theme toggle & custom palettes**: click the square icon button at the right end of the top bar to cycle through **Auto** (follows system preference, shown as a half-light/half-dark icon), **Dark**, and **Light** modes. Your preference is saved to `localStorage` and automatically adapts unmodified **P4 Classic Light** / **P4 Classic Dark** plot palette colors when switching themes. In the **View** tab you can customize all 28 palette keys, save/load standalone palette `.json` files, and keep your custom palette persisted in `localStorage` across built-in examples and `.inp` imports.
- **Desktop updates** (installed desktop app only): P4 checks GitHub Releases for a newer stable version in the background at most once every 24 hours (silently when offline). You can also run a check manually via **About → Check for Updates**. When an update is available, clicking the **Update** badge opens release notes and a direct download link for your operating system (`.dmg`, `.exe`/`.msi`, or `.AppImage`/`.deb`), with an option to skip that version.
- **Version tooltip**: hover over the version badge to view the deployed commit SHA and build timestamp (when built with release metadata).
