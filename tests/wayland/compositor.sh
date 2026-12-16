#!/usr/bin/env bash
set -euo pipefail
[[ $PWD == /tmp && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input && -x /bin-takt ]]
umask 077
export GSETTINGS_BACKEND=memory GIO_USE_VFS=local GTK_USE_PORTAL=0
gcc -O2 /test/keyboardsim.c -o sim -lwayland-client -lxkbcommon
gcc -shared -fPIC /test/nested.c -o nested.so -ldl -lwayland-client

XDG_RUNTIME_DIR=/tmp/parent WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 \
    WLR_RENDERER=gles2 WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128 WLR_LIBINPUT_NO_DEVICES=1 \
    LD_LIBRARY_PATH=/sw/lib sway --unsupported-gpu -c /test/sway.conf >logs/sway 2>&1 &
wait_socket() {
    for ((i=0;i<100;i++)); do
        [[ ! -S $1 ]] || return 0
        sleep .05
    done
    cat logs/sway logs/hypr
    return 1
}
wait_socket parent/wayland-1
export XDG_CURRENT_DESKTOP=Hyprland XDG_SESSION_DESKTOP=Hyprland GDK_BACKEND=wayland HYPRLAND_NO_RT=1
cp /test/h.lua /tmp/h.lua
if [[ -x /herdr/bin/herdr-app ]]; then
    echo 'hl.window_rule({name="herdr", match={class="^herdr-app$"}, float=true, size="1133 1238", move="1158 45"})' >>/tmp/h.lua
fi
WAYLAND_DISPLAY=/tmp/parent/wayland-1 LD_PRELOAD=/tmp/nested.so \
    Hyprland --config /tmp/h.lua >logs/hypr 2>&1 &
wait_socket rt/wayland-1
export WAYLAND_DISPLAY=wayland-1
instances=(rt/hypr/*)
export HYPRLAND_INSTANCE_SIGNATURE=${instances[0]##*/}
sleep .65
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
export ACCESSIBILITY_ENABLED=1 GTK_A11Y=atspi
sleep 30 | /tmp/sim lab &
/bin-takt serve &
if [[ -n ${BROWSER_TEST:-} ]]; then
    exec bash /test/browser/session.sh
fi
if [[ -x /herdr/bin/herdr-app ]]; then
    exec bash /test/herdr/session.sh
fi
python /test/half.py L &
left=$!
sleep .43
GTK_A11Y=none NO_AT_BRIDGE=1 python /test/half.py R &
right=$!
sleep .6
python /test/check.py

# A frozen accessibility provider must not affect its neighbour. Only the
# private GTK fixtures in this nested compositor are ever signalled.
kill "$right"
wait "$right" || :
python /test/half.py R &
sleep .6
kill -STOP "$left"
python /test/frozen.py
kill -CONT "$left"

python /test/registry.py
