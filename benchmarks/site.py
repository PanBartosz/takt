"""Build the chart summaries and separate point maps for the detail view."""

import json
from pathlib import Path

from replay import DEFAULT, GROUPS, TOOLS, mixed, points, score, summarize

site = Path(__file__).resolve().parents[1] / "docs"
data = json.loads(DEFAULT.read_text())
rows = data["rows"]
groups = {k: [r for r in rows if r["group"] in keys] for k, keys in GROUPS.items()}
summary = {k: {tool: summarize(group, tool) for tool in TOOLS} for k, group in groups.items()}
views = []
maps = {}
for r in rows:
    view_id = r["group"] + "-" + r["id"]
    windows = r["tools"]["auto"]["windows"]
    sources = {"api": sum(w[1] for w in windows), "visual": sum(w[2] for w in windows)}
    assert sum(sources.values()) == len(r["tools"]["auto"]["boxes"])
    views.append(
        {
            "id": view_id,
            "group": r["group"],
            "title": r["title"],
            "url": r.get("url"),
            "autoSources": sources,
            "tools": {key: score(r, key) for key in TOOLS},
        }
    )
    maps[view_id] = {
        "viewport": r["viewport"],
        "names": r.get("names"),
        "reference": r["reference"],
        "tools": {key: points(r, key) for key in TOOLS},
    }
result = {"summary": summary, "views": views, "tools": TOOLS, "mixed": mixed(data["mixed"])}
for file, content in [("results", result), ("points", maps)]:
    (site / (file + ".json")).write_text(
        json.dumps(content, ensure_ascii=False, separators=(",", ":")) + "\n"
    )
