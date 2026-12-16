"""Black-box test of a release archive. No access to the actual desktop required."""

import json
import os
import subprocess as sp
import sys
import tempfile
from pathlib import Path

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    home = root / "new home"
    home.mkdir()
    env = {"HOME": str(home), "PATH": os.environ["PATH"], "XDG_RUNTIME_DIR": tmp, "LANG": "C.UTF-8"}
    archive = sys.argv[1]
    sp.run(["tar", "-xf", archive, "-C", root], check=True)
    dist = next(root.glob("takt-v*"))
    install = dist / "install.py"
    binary = home / ".local/bin/takt"
    settings = home / ".config/takt/config.json"
    app = home / ".local/share/applications/takt.desktop"

    def run(*cmd, success=True, **extra):
        result = sp.run(cmd, env=env | extra, capture_output=True, text=True, timeout=6)
        assert (result.returncode == 0) == success, (cmd, result.stderr)
        return result.stdout

    run(install)
    assert not list(home.iterdir())
    run(install, "--apply")
    assert binary.is_file() and not settings.exists()
    assert f'Exec="{binary}" run --launcher' in app.read_text()
    assert not list(home.rglob("*brave*"))
    en = json.loads(run(binary, "profiles"))
    pl = json.loads(run(binary, "profiles", TAKT_LANG="pl"))
    assert en["presets"][1]["name"] == "Quiet" and pl["presets"][1]["name"] == "Dyskretny"
    run(binary, "set", "size=15", "layout=corner", "scope=all")
    run(binary, "set", "stable=false", "--session")
    trial = json.loads(run(binary, "profiles"))
    assert trial["active"]["size"] == 15 and not trial["active"]["stable"]
    assert trial["saved"]["stable"] and trial["temporary"]
    run(binary, "reset")
    before = settings.read_bytes()
    run(binary, "set", "size=10", "bogus=1", success=False)
    run(binary, "set", "size=999", success=False)
    assert settings.read_bytes() == before
    assert not json.loads(run(binary, "doctor", "--json", success=False))["ok"]
    version = binary.stat().st_ino
    run(install, "--apply")
    assert version == binary.stat().st_ino
    broken = root / "incompatible"
    broken.write_bytes(b"not an executable")
    previous_binary = binary.read_bytes()
    run(install, "--apply", "--binary", broken, success=False)
    assert binary.read_bytes() == previous_binary and settings.read_bytes() == before
    assert run(binary, "--version").startswith("takt ")
    app.write_text("custom desktop entry")
    run(install, "--apply", success=False)
    assert app.read_text() == "custom desktop entry"
    run(install, "--apply", "--replace")
    assert next(home.rglob("before-install-*/takt.desktop")).read_text() == "custom desktop entry"
    app.write_text("new custom desktop entry")
    run(install, "--remove", "--apply")
    assert not binary.exists() and settings.read_bytes() == before
    assert app.read_text() == "new custom desktop entry"
    app.unlink()
    app.symlink_to(settings)
    run(install, "--apply", "--replace", success=False)
    assert not binary.exists() and settings.read_bytes() == before
    paths = dict(
        XDG_CONFIG_HOME=str(home / "test config"),
        XDG_STATE_HOME=str(home / "state"),
        XDG_DATA_HOME=str(home / "data"),
    )
    run(install, "--apply", **paths)
    service = home / "test config/systemd/user/takt.service"
    assert f'ExecStart="{home}/test config/takt/sandbox"' in service.read_text()
    assert (home / "state/takt/installation.json").is_file()
    assert (home / "data/applications/takt.desktop").is_file()
    run(binary, "set", "size=15", **paths)
    run(install, "--remove", "--apply", **paths)
    assert (home / "test config/takt/config.json").is_file()
    assert not service.exists() and not binary.exists() and settings.read_bytes() == before
    print(
        "Install, locale, settings, XDG paths, rollback, backup, removal and symlink checks passed."
    )
