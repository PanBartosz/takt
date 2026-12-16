#!/usr/bin/env python3
"""Install Takt for the current desktop user. The default is a dry run."""

import argparse
import hashlib
import json
import os
import shutil
import stat
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
HOME = Path.home()
CONFIG = Path(os.environ.get("XDG_CONFIG_HOME") or HOME / ".config")
DATA = Path(os.environ.get("XDG_DATA_HOME") or HOME / ".local/share")
STATE = Path(os.environ.get("XDG_STATE_HOME") or HOME / ".local/state") / "takt"
MANIFEST = STATE / "installation.json"
BINARY = HOME / ".local/bin/takt"
WRAPPER = CONFIG / "takt/sandbox"
UNIT = CONFIG / "systemd/user/takt.service"
APPS = DATA / "applications"
FILES = (BINARY, WRAPPER, UNIT, APPS / "takt.desktop", APPS / "takt-settings.desktop")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    if path.is_symlink() or path.exists() and not path.is_file():
        raise SystemExit(f"Refusing non-regular file {path}")
    if path.exists():
        return path.read_bytes(), stat.S_IMODE(path.stat().st_mode)
    return None


def write(path, item):
    if item is None:
        path.unlink(missing_ok=True)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    data, mode = item
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write(data)
        os.fchmod(out.fileno(), mode)
    os.replace(out.name, path)


def sources(binary):
    if not binary.is_file():
        raise SystemExit(f"Missing {binary}. Run cargo build --locked --release first.")
    for path in (*FILES, STATE):
        if not path.is_absolute() or any(ch in str(path) for ch in '\n\r"\\$%\x60'):
            raise SystemExit(f"Unsupported path {path!r}")
    assets = ROOT / "integration"
    service = (assets / "systemd/takt.service").read_text()
    if WRAPPER != HOME / ".config/takt/sandbox":
        service = service.replace("%h/.config/takt/sandbox", f'"{WRAPPER}"')
    result = {
        BINARY: (binary.read_bytes(), 0o755),
        WRAPPER: ((assets / "sandbox").read_bytes(), 0o755),
        UNIT: (service.encode(), 0o644),
    }
    for path in FILES[3:]:
        entry = (assets / path.name).read_text().replace("Exec=takt ", f'Exec="{BINARY}" ')
        result[path] = (entry.encode(), 0o644)
    return result


def systemctl(*args):
    subprocess.run(["systemctl", "--user", *args], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true", help="write the listed files")
    parser.add_argument(
        "--replace", action="store_true", help="back up and replace conflicting files"
    )
    parser.add_argument("--remove", action="store_true", help="remove unchanged managed files")
    parser.add_argument(
        "--start", action="store_true", help="enable and start or restart the user service"
    )
    bundled = ROOT / "bin/takt"
    parser.add_argument(
        "--binary", type=Path, default=bundled if bundled.exists() else ROOT / "target/release/takt"
    )
    args = parser.parse_args()
    if args.remove and (args.start or args.replace):
        parser.error("--remove cannot be combined with --start or --replace")
    if args.apply and os.geteuid() == 0:
        parser.error("run the installer as your desktop user, without sudo")
    if args.start:
        for key in ("WAYLAND_DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE", "XDG_RUNTIME_DIR"):
            if not os.getenv(key):
                parser.error(f"{key} is missing. Run --start inside Hyprland.")
        for cmd in ("bwrap", "systemctl", "gdbus", "timeout"):
            if not shutil.which(cmd):
                parser.error(f"Install {cmd} before using --start")

    previous = read(MANIFEST)
    hashes = json.loads(previous[0]) if previous else {}
    if hashes and set(hashes) != set(map(str, FILES)):
        parser.error("Installation paths differ. Check the original XDG directories.")
    targets = {p: None for p in FILES if str(p) in hashes} if args.remove else sources(args.binary)
    plan = {}
    conflicts = []
    for path, target in targets.items():
        current = read(path)
        if current == target:
            continue
        if current and digest(current[0]) != hashes.get(str(path)):
            if args.remove:
                print(f"Keep modified file {path}")
                continue
            conflicts.append(path)
        print(f"{'Remove' if args.remove else 'Install'} {path}")
        plan[path] = current, target
    if conflicts and not args.replace:
        parser.error(
            "Local files differ. Review before using --replace: " + ", ".join(map(str, conflicts))
        )
    manifest = (
        None
        if args.remove
        else (
            json.dumps({str(p): digest(item[0]) for p, item in targets.items()}, indent=2).encode(),
            0o600,
        )
    )
    if manifest != previous:
        plan[MANIFEST] = previous, manifest
    if not args.apply:
        print("Dry run. Use --apply to make these changes.")
        return
    if conflicts:
        STATE.mkdir(mode=0o700, parents=True, exist_ok=True)
        backup = Path(tempfile.mkdtemp(prefix="before-install-", dir=STATE))
        print(f"Saving replaced files in {backup}")
        for path in conflicts:
            shutil.copy2(path, backup / path.name)
    if (
        args.remove
        and UNIT in plan
        and shutil.which("systemctl")
        and (Path(os.getenv("XDG_RUNTIME_DIR", "/nonexistent")) / "bus").exists()
    ):
        systemctl("disable", "--now", "takt.service")
    done = []
    try:
        for path, (old, target) in plan.items():
            if read(path) != old:
                raise RuntimeError(f"Concurrent modification of {path}")
            write(path, target)
            done.append(path)
            if path == BINARY and target is not None:
                # Check the host loader and shared libraries before restarting the service.
                try:
                    subprocess.run(
                        [path, "--version"], check=True, stdout=subprocess.DEVNULL, timeout=5
                    )
                except (OSError, subprocess.SubprocessError) as err:
                    raise SystemExit(
                        f"Cannot run {path}. Check runtime libraries or build from source. {err}"
                    ) from err
    except BaseException:
        for path in reversed(done):
            write(path, plan[path][0])
        raise
    if args.start:
        systemctl("import-environment", "WAYLAND_DISPLAY", "HYPRLAND_INSTANCE_SIGNATURE")
        systemctl("daemon-reload")
        systemctl("enable", "takt.service")
        systemctl("restart", "takt.service")
    if args.remove:
        print(
            "Removed managed files. Settings, pin history and optional integrations are preserved."
        )
    else:
        print(f"Takt installed at {BINARY}. Run takt doctor in Hyprland.")


if __name__ == "__main__":
    main()
