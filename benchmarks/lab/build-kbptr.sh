#!/usr/bin/env bash
# Run with a clean v0.4.1 checkout, pkg-config, Meson, Ninja and OpenCV.
set -euo pipefail
source_dir=$(realpath "${1:?wl-kbptr sources}")
build=$(realpath -m "${2:?new build directory}")
test "$(git -C "$source_dir" rev-parse HEAD)" = 6191d1725515830b8c51db25b57f9eeceb1565e5
git -C "$source_dir" diff --quiet HEAD -- src
if pkg-config --atleast-version=5 opencv4; then
    # OpenCV 5 moved the rectangle declarations to a separate header.
    export CXXFLAGS="${CXXFLAGS:-} $(pkg-config --cflags opencv4) -include opencv2/geometry/2d.hpp"
fi
meson setup --buildtype=release -Dopencv=enabled "$build" "$source_dir"
ninja -C "$build" wl-kbptr
cc -DOPENCV_ENABLED=1 -I"$source_dir/src" -c "$(dirname "$0")/areas.c" -o "$build/areas.o"
cd "$build"
# Relink the same objects into a separate measurement executable.
python3 - <<'PY'
import shlex, subprocess
commands = subprocess.check_output(["ninja", "-t", "commands", "wl-kbptr"], text=True)
link = shlex.split(commands.splitlines()[-1])
assert link[link.index("-o") + 1] == "wl-kbptr"
link[link.index("-o") + 1] = "areas"
subprocess.run(link + ["areas.o", "-Wl,--wrap=compute_target_from_img_buffer"], check=True)
PY
