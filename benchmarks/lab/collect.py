"""Query one unchanged view. Run only inside the nested test compositor."""

import json
import os
import subprocess as sp
import sys
import time
from pathlib import Path

assert Path.cwd() == Path("/tmp") and not Path("/dev/input").exists()
assert os.environ["XDG_RUNTIME_DIR"] == "/tmp/rt" and Path("/out").is_dir()
keys = ("auto", "neru", "pixels", "segment", "api", "contour", "vision")
cv = dict(
    os.environ,
    LD_LIBRARY_PATH="/cv/lib",
    PYTHONPATH=f"/hints:/python:/cv/lib/python{sys.version_info.major}.{sys.version_info.minor}/site-packages",
)


def capture(cmd, env=None):
    before = time.monotonic_ns()
    run = sp.run(cmd, check=False, text=True, capture_output=True, timeout=14, env=env)
    ms = round((time.monotonic_ns() - before) / 1e6, 3)
    if run.returncode:
        raise RuntimeError((cmd, run.stderr[-650:]))
    return json.loads(run.stdout), ms


def query(key, scope="window"):
    if key in ("auto", "api", "pixels"):
        cmd = ["takt", "query", "--scope", scope]
        if key != "auto":
            cmd.extend(["--strategy", "atspi" if key == "api" else "vision"])
        data, ms = capture(cmd)
        assert not any(w["capture_error"] for w in data["windows"]), data["windows"]
        return (
            [(t["rect"], t.get("label", ""), t["source"]) for t in data["targets"]],
            ms,
            [[w["via"], w["api"], w["visual"], len(w["regions"])] for w in data["windows"]],
        )
    cmd = ["neru", "query", "hints", "--json", "--capture-scope", scope]
    if key != "neru":
        cmd.extend(["--strategy", key])
    data, ms = capture(cmd)
    items = data["hints"] or []
    return (
        [
            (
                {"x": t["x"], "y": t["y"], "w": t["width"], "h": t["height"]},
                t["label"],
                t.get("source", ""),
            )
            for t in items
        ],
        ms,
        [],
    )


def measure(name, reference):
    app, _ = capture(["hyprctl", "-j", "activewindow"])
    x, y = app["at"]
    w, h = app["size"]

    def rect(r):
        return [r["x"] - x, r["y"] - y, r["w"], r["h"]]

    def local(items):
        return [[a - x, b - y, c, d] for a, b, c, d in items]

    result = {"id": name, "size": [w, h], "reference": reference, "tools": {}}
    region = f"{x},{y} {w}x{h}"
    for i in range(6):
        order = keys[i:] + keys[:i]
        for key in order:
            items, ms, meta = query(key)
            if i == 0:
                continue
            entry = result["tools"].setdefault(key, {"ms": [], "counts": []})
            entry["ms"].append(ms)
            entry["counts"].append(len(items))
            if i == 3:
                entry["boxes"] = [rect(r) for r, _, _ in items]
                entry["sources"] = sorted({s for _, _, s in items})
                if meta:
                    entry["windows"] = meta
        if i == 0:
            sp.run(["grim", "-s", "1", "-g", region, "/out/" + name + ".png"], check=True)
    # Hints and wl-kbptr expose no equivalent geometry CLI. Keep them out
    # of timing comparisons. Both still read this same live Wayland window.
    items, _ = capture(["python3", "/lab/collect-hints.py"], env=cv)
    result["tools"]["hints"] = {"boxes": local(items)}
    items, _ = capture(
        [
            "areas",
            "-r",
            f"{w}x{h}+{x}+{y}",
            "-o",
            "modes=floating,click",
            "-o",
            "mode_floating.source=detect",
        ],
        env=cv,
    )
    result["tools"]["kbptr"] = {"boxes": local(items)}
    after, _ = capture(["hyprctl", "-j", "activewindow"])
    assert all(after[k] == app[k] for k in ("at", "size", "address"))
    Path("/out", name + ".json").write_text(json.dumps(result, separators=(",", ":")))
    print(name, app["class"], w, h, "ok", flush=True)


if __name__ == "__main__":
    measure(sys.argv[1], json.loads(Path(sys.argv[2]).read_text()) if len(sys.argv) > 2 else [])
