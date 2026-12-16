#!/usr/bin/env bash
set -euo pipefail
umask 077
ulimit -c 0
[[ $PWD == /tmp && $HOME == /tmp/home && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input ]]
export GSETTINGS_BACKEND=memory GIO_USE_VFS=local GTK_USE_PORTAL=0 PYTHONDONTWRITEBYTECODE=1
gcc -O2 /test/keyboardsim.c -o sim -lwayland-client -lxkbcommon
gcc -shared -fPIC /test/nested.c -o nested.so -ldl -lwayland-client
cp /test/sway.conf /tmp/sway.conf
cp /test/h.lua /tmp/h.lua
if [[ $LAB_SCALE == 1 ]]; then
    sed -i 's/3840x2160/2304x1296/g;s/scale=1.6666666/scale=1/' /tmp/h.lua /tmp/sway.conf
fi
XDG_RUNTIME_DIR=/tmp/parent WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 \
    WLR_RENDERER=gles2 WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128 WLR_LIBINPUT_NO_DEVICES=1 \
    LD_LIBRARY_PATH=/sw/lib sway --unsupported-gpu -c /tmp/sway.conf >/out/sway.log 2>&1 &
wait_socket() {
    for ((i = 0; i < 100; i++)); do
        if [[ -S $1 ]]; then return 0; fi
        sleep .05
    done
    echo "Missing socket $1" >&2
    exit 1
}
wait_socket parent/wayland-1
export XDG_CURRENT_DESKTOP=Hyprland XDG_SESSION_DESKTOP=Hyprland GDK_BACKEND=wayland HYPRLAND_NO_RT=1 QT_QPA_PLATFORM=wayland
case $1 in
    web) echo 'hl.window_rule({name="doc", match={class="^brave-browser$"}, float=true, size="1133 1238", move="13 45"})' >>h.lua ;;
    apps) echo 'hl.window_rule({name="apps", match={class=".+"}, float=true, size="1380 1100", move="135 105"})' >>h.lua ;;
esac
WAYLAND_DISPLAY=/tmp/parent/wayland-1 LD_PRELOAD=/tmp/nested.so Hyprland --config /tmp/h.lua >/out/hypr.log 2>&1 &
wait_socket rt/wayland-1
export WAYLAND_DISPLAY=wayland-1
instances=(rt/hypr/*)
export HYPRLAND_INSTANCE_SIGNATURE=${instances[0]##*/}
sleep .65
hyprctl -j monitors | jq -c '[.[]|{width,height,scale}]' >/out/monitor.json
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
gsettings set org.gnome.desktop.interface toolkit-accessibility true
export ACCESSIBILITY_ENABLED=1 QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 GTK_A11Y=atspi
sleep 475 | ./sim lab &
takt serve >/out/takt.log 2>&1 &
neru launch >/out/neru.log 2>&1 &
wait_socket rt/takt/control
wait_socket rt/neru/neru.sock
sleep .45
case $1 in
    web) node /lab/web.cjs ;;
    apps) source /lab/apps.sh ;;
    mixed) source /lab/mixed.sh ;;
esac
