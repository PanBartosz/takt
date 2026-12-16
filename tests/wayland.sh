#!/usr/bin/env bash
# Real keyboard events are sent ONLY to a nested compositor in a private namespace.
set -euo pipefail
cd "$(dirname "$0")"/..
cargo build --release --locked
render=${RENDER_NODE:-/dev/dri/renderD128}
sway=${SWAY_PREFIX:-/usr}
[[ -x $sway/bin/sway && -c $render && $render =~ ^/dev/dri/renderD[0-9]+$ ]]
herdr=()
if [[ ${1:-} == --brave* ]]; then
    herdr=(--ro-bind /opt/brave-bin /opt/brave-bin --setenv BROWSER_TEST "$1")
    if [[ -d integration/brave ]]; then
        herdr+=(--ro-bind "$PWD/integration/brave" /web)
    fi
fi
if [[ ${1:-} == --herdr ]]; then
    src="$HOME/.config/herdr-app"
    herdr=(--ro-bind "$HOME/.local/share/herdr-app/herdr-app" /herdr/bin/herdr-app
           --ro-bind "$HOME/.local/bin/herdr-core" /herdr/bin/herdr-core
           --symlink herdr-core /herdr/bin/hc
           --ro-bind "$src/layouts/personal.json" /herdr/personal.json
           --setenv HERDR_APP_NO_UPDATE 1 --setenv SHELL /bin/bash)
    # Only mod source and icons. Never expose the host profile, terminals,
    # app socket, user data or accounts to the nested desktop.
    for mod in "$src"/mods/{personal-*,plumbing*}; do
        for f in "$mod"/{mod.json,*.js,*.svg,*.py,defaults.json}; do
            [[ -f $f ]] && herdr+=(--ro-bind "$f" "/herdr/mods/${mod##*/}/${f##*/}")
        done
    done
fi
exec timeout -k 2 36s bwrap --unshare-all --die-with-parent --clearenv \
    "${herdr[@]}" \
    --ro-bind /usr /usr --ro-bind /etc /etc --ro-bind "$sway" /sw \
    --ro-bind "$PWD/tests/wayland" /test --ro-bind "$PWD/target/release/takt" /bin-takt \
    --symlink usr/bin /bin --symlink usr/lib /lib --ro-bind-try /lib64 /lib64 \
    --dev /dev --dir /dev/dri --dev-bind "$render" /dev/dri/renderD128 \
    --proc /proc --ro-bind /sys /sys --tmpfs /run --tmpfs /tmp \
    --setenv XDG_RUNTIME_DIR /tmp/rt --setenv HOME /tmp/home --setenv PATH /sw/bin:/usr/bin \
    --setenv LANG C.UTF-8 --setenv USER "$USER" --setenv LOGNAME "$USER" \
    --setenv XDG_SESSION_TYPE wayland --setenv HYPRLAND_NO_SD_VARS 1 --setenv HYPRLAND_NO_SD_NOTIFY 1 \
    --setenv HYPRLAND_NO_SD_TARGET 1 --setenv HYPRLAND_NO_CRASHREPORTER 1 \
    --chdir /tmp bash -c 'mkdir -m 700 rt parent home logs && exec dbus-run-session -- bash /test/compositor.sh'
