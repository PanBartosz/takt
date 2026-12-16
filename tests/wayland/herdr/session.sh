#!/usr/bin/env bash
# Entered only in the isolated user, mount, device and network namespaces.
set -euo pipefail
[[ $PWD == /tmp && $HOME == /tmp/home && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input ]]
export PATH=/herdr/bin:$PATH HERDR_APP_HOME=$HOME/.config/herdr-app
export PYTHONDONTWRITEBYTECODE=1
mkdir -p "$HERDR_APP_HOME"/{layouts,mods} "$HOME/.local/bin"
ln -sf /herdr/bin/herdr-app "$HOME/.local/bin/"
cp -r /herdr/mods/* /test/herdr/linkprobe "$HERDR_APP_HOME/mods/"
printf '{"frame.welcomed":"skipped"}' >"$HERDR_APP_HOME/shared.json"
printf '{"telemetry":false,"font":"JetBrainsMono Nerd Font Mono","font_size":15}' >"$HERDR_APP_HOME/settings.json"
jq '.theme="paper" | .link_handlers=["linkprobe"]' /herdr/personal.json >"$HERDR_APP_HOME/layouts/lab.json"
git init -q "$HOME/work"
for n in {1..30}; do printf 'sample\n' >"$HOME/work/entry-$n.rs"; done
touch /tmp/home/some.rs
herdr-app >logs/app 2>&1 &
for i in {1..100}; do
    if herdr-app status >/dev/null 2>&1; then break; fi
    sleep .05
done
sleep .65
/bin-takt herdr-relay >logs/relay 2>&1 &
python /test/herdr/test.py || { tail -n 12 logs/app logs/relay; exit 1; }
for mod in "$HERDR_APP_HOME"/mods/{personal-*,plumbing*}; do
    herdr-app check "$mod" >>logs/checks 2>&1 || { tail -5 logs/checks; exit 1; }
done
grep -c "^check passed" logs/checks
