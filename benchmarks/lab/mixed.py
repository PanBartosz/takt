"""Check actual activation on a split desktop using the real Takt overlay."""

import json
import subprocess as sp
import time
from pathlib import Path

from collect import capture, query

apps, _ = capture(["hyprctl", "-j", "clients"])
assert len(apps) == 2
reference = {}
for app in apps:
    side = app["title"][-1]
    x, y = app["at"]
    boxes = json.loads(Path("logs/geo" + side + ".json").read_text())
    reference.update({side + str(i): [a + x, b + y, w, h] for i, (a, b, w, h) in enumerate(boxes)})
assert len(reference) == 24


def point(rect):
    return [rect["x"] + rect["w"] // 2, rect["y"] + rect["h"] // 2]


def inside(p, r):
    x, y, w, h = r
    return x <= p[0] < x + w and y <= p[1] < y + h


def input_keys(keys):
    sp.run(["/tmp/sim", "lab"], input=(keys + "\n").encode(), timeout=3, check=True)
    time.sleep(0.16)


def log():
    path = Path("logs/clicks")
    return (
        [s + t for _, s, t in map(str.split, path.read_text().splitlines())]
        if path.exists()
        else []
    )


example = {"reference": reference, "modes": {}, "clicks": []}
for key in ["api", "pixels", "auto"]:
    items, ms, meta = query(key, "screen")
    candidates = [[point(r), source] for r, _, source in items]
    hits = [id for id, r in reference.items() if any(inside(p, r) for p, _ in candidates)]
    print(key, len(hits), len(items), meta, flush=True)
    example["modes"][key] = {"points": candidates, "windows": meta}

# Alternate between windows. Resolve labels afresh so focus or learning can change them.
for i in [3, 0, 10, 5, 11, 1, 7, 9, 2, 6, 8, 4]:
    for side in "LR":
        name = side + str(i)
        before = log()
        sp.run(["takt", "show", "--scope", "screen"], capture_output=True, check=True, timeout=3)
        data, _ = capture(["takt", "query"])
        matches = [t for t in data["targets"] if inside(point(t["rect"]), reference[name])]
        if matches:
            selected = min(matches, key=lambda t: (len(t["label"]), t["label"]))
            input_keys(selected["label"].lower())
        else:
            input_keys("!")
        result = log()[len(before) :]
        example["clicks"].append([name, result])
        if result != [name]:
            print(name, "observed", result, flush=True)
        sp.run(["takt", "cancel"], check=False, capture_output=True, timeout=2)
print("Actual clicks", sum(r == [name] for name, r in example["clicks"]), flush=True)
Path("/out/mixed.json").write_text(json.dumps(example))
