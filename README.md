# P4 — Polynomial Planar Phase Portraits

P4 (**v9.2.0**, LGPLv3+) computes and plots qualitative planar phase portraits of polynomial ODEs and piecewise polynomial systems on Poincaré and Poincaré–Lyapunov $(p, q)$ compactifications.

Unlike older versions, P4 requires **no Maple, no Qt, and no compiler setup**. Everything runs **100% locally on your own computer** — whether you open it in your browser or install the desktop app.

---

## Option 1: Use P4 in Your Browser *(Easiest — No Installation)*

Open P4 directly in any modern browser (Chrome, Edge, Safari, or Firefox):

**[https://oscarsaleta.github.io/P4/](https://oscarsaleta.github.io/P4/)**

- **Private & local:** When you open the page, your browser downloads P4 once and runs all mathematical computations on your own CPU using WebAssembly. Your equations, parameters, `.inp` files, and plots **never leave your computer**.
- **Works everywhere:** Windows, macOS, Linux, and tablets — with **no installer and no operating-system security warnings**.

### Use Offline *(Optional — Install as an App)*

After opening P4 once while online, it caches itself for offline use. You can also add it to your desktop, taskbar, or dock like a regular app:

- **Google Chrome / Microsoft Edge:** Click the **Install** icon (computer with a downward arrow) at the right end of the address bar and confirm **Install**.
- **Safari on macOS:** Open **File → Add to Dock…** and click **Add**.
- **Safari on iPad / iPhone:** Tap **Share → Add to Home Screen**.

---

## Option 2: Download the Desktop App *(Offline Installer)*

Prefer a traditional standalone app with its own window and native **Save** dialogs? Download the latest release for your system from:

**[https://github.com/oscarsaleta/P4/releases/latest](https://github.com/oscarsaleta/P4/releases/latest)**

> **Note about security warnings:** P4 is currently distributed as an **unsigned** open-source build (without paid Apple/Microsoft code-signing certificates). On first launch, macOS and Windows may warn that the developer is unknown. This is normal for unsigned academic software; you only need to allow it once using the steps below. *(If your institution restricts running unsigned apps, use **Option 1** in your browser — it is identical and triggers no warnings.)*

### Windows *(Windows 10 / 11, 64-bit)*

1. Download **`P4_9.2.0_x64-setup.exe`** (recommended) or **`P4_9.2.0_x64_en-US.msi`**.
2. Double-click the downloaded file to run the installer.
3. If **Windows protected your PC** (SmartScreen) appears:
   - Click **More info**.
   - Click **Run anyway**.
4. Launch **P4** from the Start Menu or desktop shortcut.

### macOS *(Apple Silicon & Intel — Universal App)*

1. Download **`P4_9.2.0_universal.dmg`**. *(This single file works on both Apple Silicon M1–M4 and Intel Macs.)*
2. Double-click the `.dmg` file and drag **P4** into your **Applications** folder.
3. Open **P4** from **Applications**. If macOS says it cannot verify P4:
   - Click **Done** (or **Cancel**).
   - Open **System Settings → Privacy & Security**.
   - Scroll down to the message about **P4** and click **Open Anyway**.
   - Confirm by clicking **Open** (enter your password if prompted).
4. *(Alternative if "Open Anyway" does not appear:)* open **Terminal** and run:
   ```sh
   xattr -cr /Applications/P4.app
   ```
   Then launch **P4** normally.

### Linux *(64-bit)*

- **Portable (any distribution):**
  1. Download **`P4_9.2.0_amd64.AppImage`**.
  2. Right-click the file → **Properties → Permissions** and enable **Allow executing file as program** (or run `chmod +x P4_9.2.0_amd64.AppImage`).
  3. Double-click it to launch P4.
- **Ubuntu / Debian:**
  1. Download **`P4_9.2.0_amd64.deb`**.
  2. Double-click it to install with your Software Center, or run:
     ```sh
     sudo apt install ./P4_9.2.0_amd64.deb
     ```

---

## Quick Start

1. **Choose or enter a system:** Open the **Examples…** dropdown in the top bar to try a classic phase portrait, or enter `dx/dt` and `dy/dt` (plus optional parameters and piecewise curves) in the **Equations** tab.
2. **Run a study:** Pick a compactification (`(1, 1)` for the Poincaré sphere, or positive integers `(p, q)` for Poincaré–Lyapunov) and click **Run Study**. You can click **Cancel** at any time to stop a long computation.
3. **Explore the portrait:** Click the canvas to trace orbits or separatrices, plot isoclines or implicit curves, search for limit cycles, drag to pan, scroll to zoom, and open synchronized **Zoom Views**.
4. **Save or export:** Use **Import** to load saved JSON projects or legacy P4/P5 `.inp` files, **Save JSON** to save your work, and **Export** (SVG, PDF, TikZ, PNG) to create publication-ready figures.

For full documentation of all tools and singularity symbols, see the **[User Guide](docs/user-guide.md)**. For mathematical definitions and sign conventions, see **[Mathematics](docs/mathematics.md)**.

---

## Command-Line Tools *(Optional)*

For scripting, batch studies, or legacy workflows, prebuilt command-line archives (`p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`) are attached to each release on the [Releases page](https://github.com/oscarsaleta/P4/releases/latest) (`p4-cli-windows-x86_64.zip`, `p4-cli-macos-universal.tar.gz`, `p4-cli-linux-x86_64.tar.gz`). They require no external `sumtables/` or GMP/MPFR libraries.

---

## Mathematical Background & Formal Reference

For mathematics researchers who want to verify the exact theory, theorems, algorithms, and soundness guarantees implemented in P4, see **[`docs/mathematics.md`](docs/mathematics.md)**. It serves as the formal justification and technical reference for the entire application, complete with equations, sign and tolerance conventions, source-file mappings, and primary literature citations covering:

- Poincaré and Poincaré–Lyapunov $(p, q)$ compactifications (including chart ODEs and annulus projections)
- Exact polynomial GCD, Yun square-free factorization, Sturm root isolation, Aberth–Ehrlich, and Sylvester resultant solvers
- Local singularity classification (Hartman–Grobman, Andronov–Leontovich), invariant/center manifolds, and tangency validation
- Weak-focus Poincaré–Lyapunov focal values ($O(k^2)$ DP), Bautin/Sibirskii center bounds, and quasi-homogeneous directional blow-up desingularization
- Global topological verification via the Poincaré–Hopf index sum on $S^2$
- Exact Hamiltonian detection & potential construction and sound Bendixson–Dulac divergence sign checks
- Piecewise-smooth (P5) Filippov systems: Lie-derivative switching-manifold decomposition, folds/two-folds, and pseudo-equilibria
- Compactified transverse Poincaré sections, return-map inspection, physical period recovery, and Floquet multipliers
- Differential-pushforward direction fields, Jobard–Lefer evenly-spaced Auto Portrait seeding, candidate saddle-connection detection, and interactive bifurcation exploration

---

## For Developers

Want to inspect the architecture, build from source, run tests, or cut a release? See **[`docs/development.md`](docs/development.md)**.

---

## Historical Notes

Prior to the pure-Rust & WebAssembly rewrite, P4 was a hybrid C++/Qt5 + Maple desktop application (1996–2018, last pre-release `v8.0.1-beta`). Those legacy sources were removed after feature parity was reached in Rust and the web app; they remain accessible in git history.

---

## Authors & License

J.C. Artés, P. De Maesschalck, F. Dumortier, C. Herssens, J. Llibre, O. Saleta, J. Torregrosa (1996–2026).

Licensed under **LGPL-3.0-or-later**. See [`LICENSE`](LICENSE) and [`COPYING.LESSER`](COPYING.LESSER).
