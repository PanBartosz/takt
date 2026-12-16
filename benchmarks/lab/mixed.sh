# Identical GTK apps. Only the first exports accessibility information.
[[ $PWD == /tmp && $HOME == /tmp/home && $XDG_RUNTIME_DIR == /tmp/rt && ! -d /dev/input ]] || exit 1
python /test/half.py L &
sleep .43
GTK_A11Y=none NO_AT_BRIDGE=1 python /test/half.py R &
sleep .9
python3 /lab/mixed.py
