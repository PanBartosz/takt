"""Exercise installs and rollback on private copies of just the touched scripts."""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

here = Path(__file__).resolve().parents[1] / "integration/herdr"
if not (here / "roles.patch").is_file():
    print("Skipped local mod integration. See integration/herdr/README.md.")
    sys.exit(0)
source = Path(os.environ.get("HERDR_APP_HOME", Path.home() / ".config/herdr-app")) / "mods"
roles = [
    Path(s[6:]) for s in (here / "roles.patch").read_text().splitlines() if s.startswith("--- a/")
]
scripts = [Path("personal-pane") / name for name in ("takt.js", "terminal.js")]

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    home = root / "herdr"
    mods = home / "mods"
    mods.mkdir(parents=True)
    (root / "plumbing").mkdir()
    (mods / "plumbing").symlink_to(root / "plumbing", target_is_directory=True)
    for rel in roles + scripts:
        if rel in scripts and not (source / rel).is_file():
            continue
        (mods / rel).parent.mkdir(exist_ok=True)
        shutil.copyfile(source / rel, mods / rel)

    def invoke(*args, conflict=False):
        result = subprocess.run(
            [sys.executable, here / "install.py", *args],
            env=dict(os.environ, HOME=temp, HERDR_APP_HOME=str(home)),
            capture_output=True,
            check=False,
            text=True,
        )
        assert (result.returncode != 0) == conflict, result
        if conflict:
            assert "Review" in result.stderr, result

    def snapshot():
        return {r: (mods / r).read_bytes() for r in roles + scripts if (mods / r).exists()}

    invoke("--remove", "--apply")
    assert all(not (mods / r).exists() for r in scripts)
    with (mods / roles[0]).open("ab") as out:
        out.write(b"\n// Unrelated local customization\n")
    clean = snapshot()
    invoke()
    assert clean == snapshot()
    invoke("--apply")
    applied = snapshot()
    assert all(applied.get(rel) != clean.get(rel) for rel in roles + scripts)
    invoke("--apply")
    assert snapshot() == applied and (mods / "plumbing").is_symlink()
    invoke("--remove", "--apply")
    assert snapshot() == clean
    (mods / roles[-1]).write_text("// conflict\n")
    prior = snapshot()
    invoke("--apply", conflict=True)
    assert prior == snapshot()
    (mods / roles[-1]).write_bytes(clean[roles[-1]])
    (mods / scripts[0]).write_text("// unrelated plugin\n")
    prior = snapshot()
    invoke("--apply", conflict=True)
    assert prior == snapshot()
    print(
        f"Install, idempotency, rollback, symlink and conflicts passed for {len(roles)} patched files and {len(scripts)} modules"
    )
