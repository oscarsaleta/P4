# Build System, Packaging & macOS (Apple Silicon) / Qt 6 Porting Guide *(Archived)*

> **Historical note:** qmake, Qt 5, `mpfr/`, `mpir/`, and legacy packaging scripts were removed. Current build commands live in [`docs/development.md`](development.md).

> **Read this when:** reviewing pre-9.0 build and packaging history.

---

## 1. Current Build Systems & Layout

### Top-Level qmake (`P4.pro`, `P4.pri`, `src-gui/src-gui.pro`, `src-mpl/src-mpl.pro`)
- `TEMPLATE = subdirs`, `SUBDIRS = src-gui src-mpl`, `BUILD_DIR = $$PROJECT_ROOT/build`.
- `make install` populates `$$PROJECT_ROOT/p4/`:
  - `p4/bin/`: `p4`, `lyapunov`, `lyapunov_mpf`, `separatrice`, `p4.m`, `p4gcf.m`, `p4smallicon.png`, `portrait.png`
  - `p4/help/`: contents of `help/`
  - `p4/sumtables/`: empty dir (`chmod 777`) — **missing `sum_tables` symlink needed by `lyapunov_mpf`!**
  - **Icon bug:** `P4.pro:34` installs `p4smallicon.png`, while `main.cpp:164` loads `p4smallicon.ico`.
- **Phase 0 cleanup completed:** The drifted `QtCreator/` duplicate (along with its committed x86-64 Linux ELF binaries, stale autotools files, and `texput.log`), leftover `src-mpl/mplstrip/mplstrip.exe` and `src-gui/Makefile.in`, dead `src-gui/p4/tables.hpp`, and obsolete `.travis.yml` have been removed. The working Windows `$$PWD/../../mpir` and `$$PWD/../../mpfr` paths were preserved in `src-gui/lyapunov_mpf/lyapunov_mpf.pro`, and `src-gui/p4/p4.rc` was converted from `#` comments to C-style `/* ... */` comments for Windows `rc.exe`.
- **Vendored Windows deps:** `mpfr/` and `mpir/` contain full upstream trees + prebuilt MSVC x64 Release DLLs (`mpfr/dll/x64/Release/`, `mpir/dll/x64/Release/`). Unix builds link system GMP/MPFR (`-lgmp -lmpfr`). (Note: `mpfr/dll/x64/Release/mpfr.h` omits `#include <gmp.h>` because `lyapunov_mpf.h` includes `gmp.h` directly; Windows deployment bundles `mpfr.dll`, `mpir.dll`, and `windeployqt.exe` output in `p4\bin\`.)
- **Packaging scripts (`binaries/`):**
  - `binaries/Linux/tarballs/mk_p4_lnx.sh` & `mk_p4_dbg.sh`: stale hardcoded Qt 5.5.1 paths, missing `lyapunov_mpf` and `newp4icon.png`.
  - `binaries/Windows/mk_p4_win.sh`: hardcoded `D:\Oscar\git\P4`, Qt 5.11.1 MSVC 2017, Inno Setup 5 (paths updated from `QtCreator/` to `src-gui/` / `build/` in Phase 0).

---

## 2. Apple Silicon / macOS Build Blockers

All 5 `.pro` files and `compile_install_p4` assume **Intel macOS** with Homebrew at `/usr/local`:

| Location | Blocker | Fix |
|---|---|---|
| `src-gui/p4/p4.pro:39-43` | Hardcoded `-L/usr/local/opt/qt/lib`, `-I/usr/local/opt/qt/include`, `-I/usr/local/include` | Apple Silicon Homebrew is `/opt/homebrew`; use `pkg-config` or CMake `find_package` |
| `src-gui/lyapunov/lyapunov.pro:26-30` | Hardcoded `/usr/local/opt/qt/*` (and links Qt needlessly!) | Add `QT -= core gui`, remove Qt paths |
| `src-gui/lyapunov_mpf/lyapunov_mpf.pro:31-37` | Hardcoded `-L/usr/local/lib`, `/usr/local/include`, `/usr/local/opt/qt/*` (duplicate `-lgmp -lmpfr`, links Qt needlessly!) | Add `QT -= core gui`, resolve GMP/MPFR via `pkg-config` or `brew --prefix` |
| `src-gui/separatrice/separatrice.pro:26-30` | Hardcoded `/usr/local/opt/qt/*` (links Qt needlessly!) | Add `QT -= core gui`, remove Qt paths |
| `src-gui/p4/p4.pro:28` | Obsolete GCC 4.5 flag `CONFIG += fwhopr` | Remove |
| `src-gui/p4/p4.pro:27,31` | `CONFIG += c++14` / `-std=c++14` | Upgrade to **`c++17`** (mandatory for Qt 6) |
| `compile_install_p4:628` | `sysctl -a \| grep ^machdep.cpu.thread_count:` is empty on ARM64 → unbounded `make -j`! | Use `sysctl -n hw.ncpu` |
| `compile_install_p4:129` | `mpfr_test` runs `clang testmpfr.cpp` without `-I/opt/homebrew/include` (links with `clang`, not `clang++`) | Pass `pkg-config --cflags --libs mpfr` or `brew --prefix mpfr` |
| `compile_install_p4:160` & `macOS-install-tools/homebrew.sh` | Dead Ruby Homebrew installer URL | Replace with current `/bin/bash -c` Homebrew URL or remove |
| `compile_install_p4:448` | Checks `~/.config/P4` before deleting `~/Library/p4.plist` | Real macOS plist is `~/Library/Preferences/cat.uab.gsd.P4.plist` |
| `compile_install_p4:89,110` | `${SHELL:5}` breaks on `/opt/homebrew/bin/zsh`; installs to `/usr/local/p4` | Use `basename "$SHELL"`; support `/Applications/P4.app` |

---

## 3. Qt 5 → Qt 6 Migration Checklist

| Issue | Locations / Count | Qt 6 Replacement |
|---|---|---|
| `QString::sprintf()` removed | **343 calls across 19 files** (`print_postscript.cpp`: 76, `P4VFStudy.cpp`: 75, `P4Sphere.cpp`: 35, `print_xfig.cpp`: 26, `P4InputSphere.cpp`: 22, `math_findpoint.cpp`: 22, `math_polynom.cpp`: 15, `P4InputVF.cpp`: 14, dialogs, `structures.hpp:589` `DUMP` macro) | `QString::asprintf()` (mechanical) or `QString::arg()` |
| `QDesktopWidget` removed | `P4ZoomWnd.cpp:23,211,226` | `QWidget::screen()->availableGeometry()` / `QGuiApplication::primaryScreen()` |
| `QFontMetrics::width()` removed | `P4LegendWnd.cpp:249-319` (**23 calls**) | `fm.horizontalAdvance(...)` |
| `QProcess::finished(int)` cast | `P4InputVF.cpp` (**11 sites**) | Connect directly to `&QProcess::finished` (signature `(int, QProcess::ExitStatus)`) |
| `#if QT_VERSION_MINOR < 6` bug | `P4InputVF.hpp:33` (triggers legacy Qt 5.5 branch on **Qt 6.0–6.5**!) | `#if QT_VERSION < QT_VERSION_CHECK(5, 6, 0)` or remove branch |
| 8-arg `QMessageBox::information` | `P4StartDlg.cpp:643-645` | `QMessageBox` instance with `addButton()` |
| `Qt::WindowFlags f = 0` | `P4AboutDlg.hpp:35` (plus `static_cast<Qt::WindowFlags>(0)` cleanup) | `Qt::WindowFlags f = {}` |
| `Qt::ALT + Qt::Key_*` & `Qt::AltModifier + Qt::ShiftModifier` | 16 sites (`P4StartDlg`, `P4PlotWnd`, `P4ZoomWnd`) + 4 sites (`P4Sphere.cpp:175,209,219,229`) | Bitwise OR `\|` (or `QKeyCombination`) |
| `QMouseEvent::x()` / `y()` deprecated | `P4Sphere.cpp:668-669,899`, `P4InputSphere.cpp:351,533-534` | `event->position().toPoint()` |
| `QCheckBox::stateChanged` (6.7+) | `P4ViewDlg.cpp:200` | `checkStateChanged` |
| `QFileDialog::getOpenFileName(..., 0, ...)` | `P4StartDlg.cpp:489` | `nullptr` |
| `QSettings::NativeFormat` on `.conf` | `P4StartDlg.cpp:184,222`, `P4PlotWnd.cpp:239,250`, `P4ZoomWnd.cpp:97` | `QSettings::IniFormat` (avoids plist written into `.conf`) |

---

## 4. macOS Runtime, Retina HiDPI & UX Blockers

1. **Blurry Retina rendering (`P4Sphere.cpp`, `P4InputSphere.cpp`):**
   - `painterCache_` and `anchorMap_` allocate 1× logical-pixel `QPixmap`s (`devicePixelRatio == 1.0`).
   - Fix: allocate at `size() * devicePixelRatioF()`, call `setDevicePixelRatio(dpr)`, and scale `anchorMap_` source/dest rects consistently.
   - Replace `widthMM()` / `heightMM()` aspect calculations (`P4Sphere.cpp:97-98`, `P4InputSphere.cpp:55-56`) with `screen()->physicalDotsPerInch()`.
2. **No `.app` bundle / missing Dock icon (GitHub `#7`):**
   - `CONFIG -= app_bundle` emits a raw Mach-O binary without `Info.plist`, `NSHighResolutionCapable`, `.icns` icon, or code-signing/notarization support.
   - Moving to `P4.app/Contents/MacOS/p4` requires updating `file_paths.cpp:64-89` (currently assumes `.../bin/p4`) to locate helper binaries (`lyapunov`, `lyapunov_mpf`, `separatrice`), `p4.m`/`p4gcf.m`, `help/`, and writable `sumtables/` (use `~/Library/Application Support/P4/sumtables`, **not** inside a signed bundle!).
3. **Maple discovery & spaces in path:**
   - `file_paths.cpp:256-320` returns `"maple"` relying on `PATH`, which is minimal when launched from Finder/Spotlight. Scan `/Library/Frameworks/Maple.framework/Versions/*/bin/maple` and `/Applications/Maple */bin/maple`.
   - `P4SettingsDlg.cpp:292` wraps paths with spaces in literal `"` quotes via `addQuotes()`, which **breaks** `QProcess::start(program, args)` on macOS/Linux.
4. **macOS keyboard & windowing:**
   - `Qt::ControlModifier` maps to **⌘ Command** (not `Ctrl`) on macOS (`P4Sphere.cpp:873`), mismatching tooltips.
   - `Qt::ALT | Qt::Key_*` conflicts with macOS Option-key accents.
   - `Qt::Tool | Qt::WindowStaysOnTopHint` creates `NSPanel` floating palettes that auto-hide on app switch; `P4PlotWnd::hideEvent` / `P4ZoomWnd::hideEvent` close plot windows on `Cmd+H` hide app!
   - `P4VFStudy.cpp:207` skips `setlocale(LC_ALL, "C")` under `#ifndef Q_OS_DARWIN`, breaking decimal parsing in `readIsoclines` on non-English macOS locales.
   - `P4Application.hpp:28-32` sets `USERPLATFORM` to `"LINUX"` on macOS (works today, but should become `"MACOS"` if platform-specific behavior is added).
5. **Printing:** `USE_SYSTEM_PRINTER` is commented out in `custom.hpp:220`; enabling it unlocks native macOS PDF export (update `QPrinter` calls to `pageLayout().paintRectPixels(resolution)` for Qt 6).

---

## 5. Recommended CMake Migration Target

Replace qmake + `compile_install_p4` with a single `CMakeLists.txt`:
- Targets: `p4` (Qt6::Core, Widgets, PrintSupport, C++17, `MACOSX_BUNDLE` on macOS), plus pure-C++17 targets `lyapunov`, `lyapunov_mpf` (via `pkg-config` / `find_package` for GMP/MPFR on Unix, vendored on Windows), `separatrice`, and `mplstrip`.
- CI via **GitHub Actions** matrix: `macos-latest` (ARM64), `ubuntu-latest`, `windows-latest` with unit tests + ASan/UBSan on Linux/macOS.

---

## Related Docs
- [`docs/architecture.md`](architecture.md) — `file_paths.cpp`, `p4settings.cpp`, and `P4Sphere` cache design.
- [`docs/standalone-tools.md`](standalone-tools.md) — tool-specific build/drift issues.
- [`docs/known-bugs-and-debt.md`](known-bugs-and-debt.md) — open GitHub issues `#7`, `#28`, `#75`, `#76`.
- [`docs/modernization-and-rust-roadmap.md`](modernization-and-rust-roadmap.md) — Phase 1 macOS/Qt 6 milestone in context.
