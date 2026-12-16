#!/usr/bin/env bash
set -euo pipefail
[[ $PWD == /tmp && $HOME == /tmp/home && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input ]]
export PYTHONDONTWRITEBYTECODE=1
if [[ $BROWSER_TEST == --brave ]]; then
    mkdir -p "$HOME/.local/bin"
    ln -s /bin-takt "$HOME/.local/bin/takt"
    python /web/install.py --apply
fi
python /test/browser/test.py || { tail -12 logs/brave; exit 1; }
