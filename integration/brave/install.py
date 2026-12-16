#!/usr/bin/env python3
"""Stage an unpacked MV3 extension and its user-local Native Messaging manifest."""

import argparse
import base64
import hashlib
import json
import os
import shutil
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--apply", action="store_true")
parser.add_argument("--remove-launch", action="store_true")
args = parser.parse_args()
home = Path.home()
config = Path(os.environ.get("XDG_CONFIG_HOME", home / ".config"))
source = Path(__file__).resolve().parent / "extension"
dest = home / ".local/share/takt/brave"
manifest = json.loads((source / "manifest.json").read_text())
key = base64.b64decode(manifest["key"])
extension = (
    hashlib.sha256(key)
    .hexdigest()[:32]
    .translate(str.maketrans("0123456789abcdef", "abcdefghijklmnop"))
)
assert extension == "bbdomommbfofemhpbbbfekbacimogopo"
host = config / "BraveSoftware/Brave-Browser/NativeMessagingHosts/org.takt.desktop.json"
launcher = dest.parent / "brave-host"
flags = config / "brave-flags.conf"
line = f"--load-extension={dest}"
previous = flags.read_text() if flags.exists() else ""
lines = previous.splitlines(keepends=True)
new = [s for s in lines if s.strip() != line]
if not args.remove_launch:
    if any(s.strip().startswith("--load-extension=") for s in new):
        raise SystemExit(
            "Another --load-extension is set. Use Load unpacked without changing browser flags."
        )
    if new and not new[-1].endswith("\n"):
        new[-1] += "\n"
    new.append(line + "\n")


def write(path, data, mode=0o600):
    if path.is_symlink():
        raise SystemExit(f"Unexpected symlink {path}")
    if path.exists() and path.read_bytes() == data:
        return
    print(("Updating " if args.apply else "Would update ") + str(path))
    if args.apply:
        path.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
            f.write(data)
            os.fchmod(f.fileno(), mode)
        os.replace(f.name, path)


if not args.remove_launch:
    for name in ("content.js", "worker.js", "manifest.json"):
        write(dest / name, (source / name).read_bytes())
    write(launcher, b'#!/usr/bin/bash\nexec "$HOME/.local/bin/takt" browser-host "$@"\n', 0o700)
    write(
        host,
        (
            json.dumps(
                {
                    "name": "org.takt.desktop",
                    "description": "Takt",
                    "path": str(launcher),
                    "type": "stdio",
                    "allowed_origins": [f"chrome-extension://{extension}/"],
                },
                indent=2,
            )
            + "\n"
        ).encode(),
    )
if previous != "".join(new) and args.apply and flags.exists():
    backup = home / ".local/state/takt/before-browser"
    backup.mkdir(mode=0o700, parents=True, exist_ok=True)
    if not (backup / flags.name).exists():
        shutil.copy2(flags, backup)
write(flags, "".join(new).encode(), flags.stat().st_mode & 0o777 if flags.exists() else 0o600)
