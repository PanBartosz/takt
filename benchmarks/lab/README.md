# Reproducing the Hyprland study

Start with `python3 benchmarks/replay.py` from the repository root. This re-scores the published rectangles and click log offline with Python 3.10+ and no external packages. [The study](../../BENCHMARK.md) describes the sampling rules and limitations.

## Collect fresh data

The following steps launch applications in disposable sessions. They target the Arch Linux environment in the report. They are optional for users of Takt. Run **only `run.sh`** to start a collection. The other scripts expect private input devices, a temporary home and a nested compositor.

The launcher uses bubblewrap, a DRM render node, a headless Sway output and Hyprland. It creates private Wayland and D-Bus sockets and leaves the host’s input devices and home directory outside the session. It mounts the host’s `/usr`, `/etc`, `/sys` and named inputs read-only. Only the web workload shares networking. The browser visits the [ten public URLs](web.cjs). Use a dedicated test machine or VM if you need stronger isolation. The output folder contains screenshots and logs. Review any data before sharing it.

### Dependencies

- Bash, GNU coreutils, bubblewrap with user namespaces, D-Bus, GLib tools, AT-SPI, GCC, libxkbcommon, libwayland, GTK 3, PyGObject, Python, Pillow, jq, grim, Sway 1.12 with wlroots and Hyprland 0.57.2 with Lua config support. Check the [compositor fixtures](../../tests/wayland/) if using a different distribution.
- Takt and Neru x86-64 binaries from the [specified releases](../../BENCHMARK.md#versions-and-collection). Extract them into separate directories. Verify the upstream checksums. Install the runtime libraries and English Tesseract data for Neru Vision.
- For Hints, use its unmodified source tree and system Python dependencies including the GTK and AT-SPI typelibs, NumPy, OpenCV, Pillow, pyscreenshot, evdev, dbus-python and Rich. The harness imports the collection function directly. It does not need the desktop service or device rules.
- For wl-kbptr, use Git, Meson, Ninja, pkg-config, Wayland protocols, Cairo, Pixman, libxkbcommon and OpenCV with an `opencv4.pc` file. [The build script](build-kbptr.sh) checks the source revision, builds the executable and relinks the same objects into a separate `areas` binary using [a measurement hook](areas.c).
- For sites, install the Arch Brave binary at `/opt/brave-bin` and Node.js. The test used the Playwright package version below with the installed Brave executable.
- For apps, install the ten applications from the report plus bsdtar and the Graphviz PDF manuals. Check the executable and sample paths in [apps.sh](apps.sh). VS Code uses `/usr/share/code/code`. The sample documents come from test fixtures and system packages.

### Prepare binaries

Run these commands from the repository root in one shell. Replace the first two paths with your extracted binaries.

```sh
export TAKT_BIN=/absolute/path/to/takt
export NERU_BIN=/absolute/path/to/neru
work=$(mktemp -d)
git clone --depth 1 --branch 0.1.1 https://github.com/AlfredoSequeida/hints.git "$work/hints"
git clone --depth 1 --branch v0.4.1 https://github.com/moverest/wl-kbptr.git "$work/kbptr"
benchmarks/lab/build-kbptr.sh "$work/kbptr" "$work/build"
npm install --prefix "$work" --ignore-scripts playwright@1.66.0-alpha-2026-12-10
export HINTS_SRC="$work/hints" AREA_BIN="$work/build/areas"
export NODE_MODULES="$work/node_modules"
```

`RENDER_NODE` defaults to `/dev/dri/renderD128`. `SWAY_PREFIX` and `BRAVE_PREFIX` override the Sway installation prefix and Brave application directory. For local OpenCV libraries, use `CV_PREFIX` with `lib` and Python site-packages beneath it and set the build environment for pkg-config and the linker. `EXTRA_PY` accepts an extra import directory for Hints dependencies.

### Run and review

```sh
export RESULTS="$work/main"
benchmarks/lab/run.sh web
for app in dolphin nautilus okular code archiver inkscape writer firefox gimp transmission
do
  benchmarks/lab/run.sh apps "$app" || break
done
benchmarks/lab/run.sh mixed
RESULTS="$work/control" LAB_SCALE=1 benchmarks/lab/run.sh web
```

Each case creates a new output directory. Use a fresh `RESULTS` for a retry. The default screen is 3840 × 2160 at 5/3 scale. The control run uses 2304 × 1296 at scale 1. For the optional GNOME Files gallery, run `RESULTS="$work/gallery" benchmarks/lab/run.sh apps nautilus gallery`.

1. Inspect `monitor.json`, the active windows and the screenshots. Each app must be in the intended state. Version, font or toolkit changes can move controls. **Before scoring**, verify or re-annotate the twelve rectangles per app in a working copy of [controls.json](controls.json). Each row is a control name followed by x, y, width and height in window-local logical pixels.
2. Check that the two web sets loaded the intended public content. The collector rejects empty or changing reference sets. The page can still change between runs. Check each scale independently.
3. Export just the geometry, timings and test outcomes. The first directory holds the apps and mixed test, the second the main browser run and the third the 100% control. The first two may be the same directory.

```sh
python3 benchmarks/lab/export.py "$work/main" "$work/main" "$work/control" "$work/run.json"
python3 benchmarks/replay.py "$work/run.json"
```

A fresh run need not match the recorded numbers. Report the date, tool revisions, app versions, screen size, scale and changes to the references. Keep the two scales separate. A failed view or wrong active window invalidates a run. Replaying a saved JSON file is the deterministic part of the procedure.

## File format

Each row holds a window size, viewport origin, viewport dimensions, reference groups and per-mode observations. Reference groups contain one or more viewport-relative rectangles for one control. The per-mode boxes are window-relative, with five elapsed times and candidate counts for each comparable CLI. The third timed query provides the boxes. The split fixture stores the buttons in screen coordinates, source-tagged points per mode and the button events observed for each typed label.

After reviewing a new dataset, maintainers can replace `benchmarks/measurements.json` and run `python3 benchmarks/site.py` to regenerate both Pages data files. Update the published tables, explanatory text and regression expectations together.
