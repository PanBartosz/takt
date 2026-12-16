"""Generate the public chart inputs from the published rectangles."""

import json
from pathlib import Path

from replay import DATA, score

titles = {
    "Dokumentacja Neru": "Neru docs",
    "Pliki GNOME": "GNOME Files",
    "Menedżer archiwów": "Archive Manager",
}
rows = []
for i, row in enumerate(DATA["rows"]):
    item = {"name": titles.get(row["title"], row["title"]), "group": "web" if i < 10 else "apps"}
    for tool in ("takt", "neru"):
        result = score(row, tool)
        item[tool] = {k: result[k] for k in ("hits", "hints", "total", "duplicates")}
    rows.append(item)
out = Path(__file__).resolve().parents[1] / "docs" / "results.json"
out.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n")
