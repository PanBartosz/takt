"""Recalculate the score and timings from local rectangles, without a desktop."""
import json
from pathlib import Path
from statistics import median

DATA = json.loads(Path(__file__).with_name("measurements.json").read_text())


def inside(point, rect):
    x, y = point
    a, b, w, h = rect
    return a <= x < a + w and b <= y < b + h


def score(row, tool):
    width, height = row["viewport"]
    centers = [(x + w // 2, y + h // 2 - row["offset"]) for x, y, w, h in row[tool]]
    points = [p for p in centers if inside(p, [0, 0, width, height])]
    groups = [sum(any(inside(p, r) for r in item) for p in points) for item in row["reference"]]
    return dict(hints=len(centers), hits=sum(n > 0 for n in groups), total=len(groups),
                duplicates=sum(max(0, n-1) for n in groups),
                missing=[i for i, n in enumerate(groups) if n == 0],
                ms=median(row["timing"]["t"][tool]))


def summarize(rows, tool):
    results = [score(row, tool) for row in rows]
    return {k: sum(r[k] for r in results) for k in ("hits", "total", "hints", "duplicates")} | {
        "ms": median(r["ms"] for r in results)
    }


if __name__ == "__main__":
    for r in DATA["rows"]:
        a, b = [score(r, key) for key in ("neru", "takt")]
        name = f'[{r["title"]}]({r["site"]})' if r["site"] else r["title"]
        print(f'| {name} | {a["total"]} | {a["hits"]} | {b["hits"]} | {a["hints"]} | {b["hints"]} | '
              f'{a["ms"]:.1f} | {b["ms"]:.1f} |')
    for section in (DATA["rows"][:10], DATA["rows"][10:], DATA["rows"]):
        for tool in ("neru", "takt"):
            print(tool, summarize(section, tool))
    for scenario, tools in DATA["latency"].items():
        for name, times in tools.items():
            print(scenario, name, len(times), "p50", median(times), "p90", sorted(times)[int(.90*len(times))])
