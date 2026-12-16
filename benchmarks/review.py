"""Build the optional offline viewer next to isolated fixture screenshots."""
import json
from pathlib import Path
import sys
from replay import DATA, score

out = Path(sys.argv[1])
rows = []
for r in DATA["rows"]:
    for suffix in (".png", ".view.png"):
        assert (out / (r["id"] + suffix)).is_file()
    rows.append({k: r[k] for k in ("id", "title", "size", "neru", "takt", "offset", "reference")}
                | {"a": score(r, "neru"), "b": score(r, "takt")})
source = Path(__file__).with_name("review.html").read_text()
data = json.dumps(rows, ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
(out / "index.html").write_text(source.replace("/*DATA*/[]", data))
