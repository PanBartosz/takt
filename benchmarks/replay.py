"""Recalculate the study with Python's standard library. No desktop required."""

import argparse
import json
from pathlib import Path
from statistics import median

TOOLS = {
    "auto": "Takt Auto",
    "neru": "Neru AXTree",
    "segment": "Neru Segment",
    "hints": "Hints",
    "kbptr": "wl-kbptr Detect",
    "api": "Takt AT-SPI",
    "pixels": "Takt Visual",
    "contour": "Neru Contour",
    "vision": "Neru Vision",
}
GROUPS = {"all": ("web", "apps"), "web": ("web",), "apps": ("apps",), "scale1": ("scale1",)}
DEFAULT = Path(__file__).with_name("measurements.json")


def inside(point, box):
    x, y, w, h = box
    return x <= point[0] < x + w and y <= point[1] < y + h


def points(row, key):
    ox, oy = row["origin"]
    return [
        (int(x + w // 2 - ox), int(y + h // 2 - oy)) for x, y, w, h in row["tools"][key]["boxes"]
    ]


def score(row, key):
    tool = row["tools"][key]
    pts = points(row, key)
    in_window = [p for p in pts if inside(p, [-row["origin"][0], -row["origin"][1], *row["size"]])]
    relevant = [p for p in in_window if inside(p, [0, 0, *row["viewport"]])]
    counts = [
        sum(any(inside(p, r) for r in target) for p in relevant) for target in row["reference"]
    ]
    return {
        "hits": sum(n > 0 for n in counts),
        "total": len(counts),
        "hints": len(pts),
        "outside": len(pts) - len(in_window),
        "duplicates": sum(max(0, n - 1) for n in counts),
        "ms": median(tool["ms"]) if tool.get("ms") else None,
        "misses": [i for i, n in enumerate(counts) if not n],
    }


def summarize(rows, key):
    scores = [score(row, key) for row in rows]
    metrics = ("hits", "total", "hints", "outside", "duplicates")
    times = [s["ms"] for s in scores if s["ms"] is not None]
    return {k: sum(s[k] for s in scores) for k in metrics} | {
        "ms": round(median(times), 2) if len(times) == len(scores) else None,
        "meanCoverage": round(100 * sum(s["hits"] / s["total"] for s in scores) / len(scores), 2),
    }


def mixed(data):
    reference = list(data["reference"].values())
    output = {}
    for key, mode in data["modes"].items():
        pts = mode["points"]
        hits = [any(inside(p, box) for p, _ in pts) for box in reference]
        output[key] = {"hits": sum(hits), "hints": len(pts), "points": pts}
    return {
        "reference": reference,
        "modes": output,
        "clicks": sum(result == [name] for name, result in data["clicks"]),
        "attempts": len(data["clicks"]),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path, default=DEFAULT, nargs="?")
    data = json.loads(parser.parse_args().file.read_text())
    for group, where in GROUPS.items():
        rows = [row for row in data["rows"] if row["group"] in where]
        print(f"{group:16} hits/total points duplicates outside view_mean median_ms")
        for key, label in TOOLS.items():
            s = summarize(rows, key)
            print(
                f"{label:16} {s['hits']:4}/{s['total']:4} {s['hints']:6} {s['duplicates']:10} {s['outside']:7} {s['meanCoverage']:8.2f}% {s['ms'] or '—'}"
            )
    case = mixed(data["mixed"])
    print("Split desktop, confirmed clicks", case["clicks"], "/", case["attempts"])
