#!/usr/bin/env python3
"""Install the Takt adapter into this user's Herdr mods, keeping local edits.

Default mode only reports changes. Stage all patches privately before
replacing any user source. Preserve directory links and built-in mods.
"""

import os
import shutil
import stat
import subprocess
from argparse import ArgumentParser
from datetime import datetime
from hashlib import sha256
from pathlib import Path
from tempfile import NamedTemporaryFile, TemporaryDirectory

HERE = Path(__file__).resolve().parent
MODS = Path(os.environ.get("HERDR_APP_HOME", Path.home() / ".config/herdr-app")) / "mods"
SCRIPTS = [Path("personal-pane") / name for name in ("terminal.js", "takt.js")]


def marked(data):
    return b"// Takt adapter, sha256 " + sha256(data).hexdigest().encode() + b"\n" + data


def apply(tmp, diff, *options):
    cmd = ["patch", "-p1", "--batch", "--silent", "--fuzz=0", "--forward"]
    result = subprocess.run([*cmd, *options], cwd=tmp, input=diff, capture_output=True, check=False)
    return result.returncode == 0


def changes(remove):
    if not (HERE / "roles.patch").is_file():
        raise SystemExit("Local Herdr role definitions required. See integration/herdr/README.md.")
    patch = (HERE / "roles.patch").read_bytes()
    chunks = {}
    for chunk in patch.split(b"--- a/")[1:]:
        rel = Path(chunk.splitlines()[0].decode())
        if (
            len(rel.parts) != 2
            or not rel.parts[0].startswith(("personal-", "plumbing"))
            or rel.suffix != ".js"
            or rel.is_absolute()
            or chunk.splitlines()[1] != b"+++ b/" + str(rel).encode()
        ):
            raise ValueError(f"Unexpected mod path {rel}")
        chunks[rel] = b"--- a/" + chunk
    if not chunks:
        raise ValueError("Missing role definitions")
    # Dependencies before importers. Removal uses the opposite order.
    with TemporaryDirectory() as tmp:
        for rel in SCRIPTS:
            source = (HERE / rel.name).read_bytes()
            path = MODS / rel
            old = path.read_bytes() if path.exists() else None
            if old is not None and old != source and old != marked(old.partition(b"\n")[2]):
                raise SystemExit(f"Review modified adapter {path} before continuing")
            yield rel, old, None if remove else marked(source)
        for rel, diff in chunks.items():
            src = MODS / rel
            dst = Path(tmp) / rel
            dst.parent.mkdir(exist_ok=True)
            data = src.read_bytes()
            dst.write_bytes(data)
            action = ["--reverse"] if remove else []
            opposite = [] if remove else ["--reverse"]
            if apply(tmp, diff, "--dry-run", *action) and apply(tmp, diff, *action):
                yield rel, data, dst.read_bytes()
            elif not apply(tmp, diff, "--dry-run", *opposite):
                raise SystemExit(f"Review local changes to {src} before continuing")


def write(path, data):
    if data is None:
        path.unlink(missing_ok=True)
        return
    with NamedTemporaryFile(dir=path.parent, delete=False) as pending:
        pending.write(data)
        pending.flush()
        os.fchmod(pending.fileno(), stat.S_IMODE(path.stat().st_mode) if path.exists() else 0o644)
    os.replace(pending.name, path)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--remove", action="store_true", help="reverse just the adapter changes")
    args = parser.parse_args()
    files = {}
    for rel, old, new in changes(args.remove):
        path = MODS / rel
        if path.is_symlink():
            raise SystemExit(f"Unexpected file symlink {path}")
        if old != new:
            files[rel] = (old, new)
    if args.remove:
        files = dict(reversed(files.items()))
    if not files:
        print("Herdr integration is absent." if args.remove else "Herdr integration is up to date.")
        return
    print(f"{len(files)} changes in {len({r.parent for r in files})} mods")
    if not args.apply:
        print("Dry run. Pass --apply to " + ("remove." if args.remove else "install."))
        return
    backup = (
        Path.home() / ".local/state/takt" / datetime.now().strftime("before-herdr-%Y%m%d-%H%M%S-%f")
    )
    backup.mkdir(mode=0o700, parents=True)
    for rel, (old, _) in files.items():
        path = MODS / rel
        if (path.read_bytes() if path.exists() else None) != old:
            raise SystemExit(f"Concurrent edit to {path}")
        if old is not None:
            (backup / rel).parent.mkdir(exist_ok=True)
            shutil.copy2(path, backup / rel)
    (backup / "added.txt").write_text("".join(f"{r}\n" for r, (o, _) in files.items() if o is None))
    print(f"Backup {backup}")
    installed = []
    try:
        for rel, (old, data) in files.items():
            path = MODS / rel
            if (path.read_bytes() if path.exists() else None) != old:
                raise SystemExit(f"Concurrent edit to {path}")
            write(path, data)
            installed.append(rel)
    except BaseException:
        for rel in reversed(installed):
            old = files[rel][0]
            write(MODS / rel, old)
        raise


if __name__ == "__main__":
    main()
