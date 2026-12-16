#!/usr/bin/env bash
# Each run has private Wayland, D-Bus, input devices, profiles and runtime
# sockets. Only the web set needs network access. No real desktop shortcuts.
set -euo pipefail
cd "$(dirname "$0")"/../..
case "$*" in
    web | mixed | "apps nautilus gallery") ;;
    "apps dolphin" | "apps nautilus" | "apps okular" | "apps code" | "apps archiver" | \
        "apps inkscape" | "apps writer" | "apps firefox" | "apps gimp" | "apps transmission") ;;
    *)
        echo "Usage: $0 web | apps APP | mixed" >&2
        exit 2
        ;;
esac
umask 077
out=$(realpath -m "${RESULTS:?set RESULTS to a fresh output directory}/${2:-$1}")
mkdir -p "$(dirname "$out")"
mkdir "$out" || {
    echo "Choose a fresh RESULTS directory." >&2
    exit 1
}
options=()
if [[ $1 == web ]]; then
    options+=(--share-net --ro-bind "${BRAVE_PREFIX:-/opt/brave-bin}" /opt/brave-bin
        --ro-bind "${NODE_MODULES:?Playwright package directory}" /node_modules)
fi
if [[ -n ${CV_PREFIX:-} ]]; then options+=(--ro-bind "$CV_PREFIX" /cv); fi
if [[ -n ${EXTRA_PY:-} ]]; then options+=(--ro-bind "$EXTRA_PY" /python); fi
render=${RENDER_NODE:-/dev/dri/renderD128}
[[ -c $render && $render =~ ^/dev/dri/renderD[0-9]+$ ]]
exec timeout -k 2 480s bwrap --unshare-all --die-with-parent --clearenv \
    "${options[@]}" --ro-bind /usr /usr --ro-bind /etc /etc \
    --ro-bind "${SWAY_PREFIX:-/usr}" /sw --ro-bind "$PWD/tests/wayland" /test \
    --ro-bind "$PWD/benchmarks/lab" /lab --bind "$out" /out \
    --ro-bind "${TAKT_BIN:?Takt binary}" /tools/takt \
    --ro-bind "${NERU_BIN:?Neru release binary}" /tools/neru \
    --ro-bind "${AREA_BIN:?wl-kbptr measurement binary}" /tools/areas \
    --ro-bind "${HINTS_SRC:?Hints source checkout}" /hints \
    --symlink usr/bin /bin --symlink usr/lib /lib --ro-bind-try /lib64 /lib64 \
    --dev /dev --dir /dev/dri --dev-bind "$render" /dev/dri/renderD128 \
    --proc /proc --ro-bind /sys /sys --tmpfs /run --tmpfs /tmp \
    --setenv LAB_SCALE "${LAB_SCALE:-fractional}" --setenv XDG_RUNTIME_DIR /tmp/rt --setenv HOME /tmp/home \
    --setenv PATH /tools:/sw/bin:/usr/bin --setenv LANG C.UTF-8 \
    --setenv USER "$USER" --setenv LOGNAME "$USER" --setenv XDG_SESSION_TYPE wayland \
    --setenv HYPRLAND_NO_SD_VARS 1 --setenv HYPRLAND_NO_SD_NOTIFY 1 \
    --setenv HYPRLAND_NO_SD_TARGET 1 --setenv HYPRLAND_NO_CRASHREPORTER 1 \
    --chdir /tmp bash -c 'mkdir -m 700 rt parent home logs && exec dbus-run-session -- bash /lab/session.sh "$@"' lab "$@"
