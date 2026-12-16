"""Check links, release metadata and the figures published on GitHub Pages."""

import json
import re
import tomllib
from html.parser import HTMLParser
from pathlib import Path
from statistics import median
from urllib.parse import parse_qs, unquote, urlsplit

root = Path(__file__).resolve().parents[1]
site = root / "docs"
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
index = (site / "index.html").read_text()
assert f"takt-v{version}-linux-x86_64.tar.gz" in index
assert f"v{version}" in (root / "README.md").read_text()
report = (root / "BENCHMARK.md").read_text()
chart = json.loads((site / "results.json").read_text())
maps = json.loads((site / "points.json").read_text())
measurements = (root / "benchmarks/measurements.json").read_text()
assert not any(item in measurements for item in ("/home/", "/tmp/", "@", "localhost", "/run/user/"))
raw = json.loads(measurements)
views = {view["id"]: view for view in chart["views"]}
assert len(views) == len(raw["rows"]) == 30 and views.keys() == maps.keys()
assert len(chart["tools"]) == 9
sets = {"all": {"web", "apps"}, "web": {"web"}, "apps": {"apps"}, "scale1": {"scale1"}}
assert chart["summary"].keys() == sets.keys()


def validate(folder, link, current=None):
    url = urlsplit(link)
    if url.scheme:
        if url.netloc == "github.com" and url.path.startswith(
            ("/PanBartosz/takt/blob/main/", "/PanBartosz/takt/tree/main/")
        ):
            validate(root, url.path.split("/main/")[1])
        if url.netloc == "panbartosz.github.io" and url.path.startswith("/takt/"):
            validate(site, link.split("/takt/", 1)[1], site / "index.html")
        return
    dest = (folder / unquote(url.path)).resolve() if url.path else current
    if dest is None:
        return
    assert dest.is_relative_to(root) and dest.exists(), (folder, link)
    if dest == site:
        dest = site / "index.html"
    if url.fragment and dest.suffix in {".html", ".svg"}:
        assert f'id="{url.fragment}"' in dest.read_text(), link
    if dest.name == "benchmarks.html" and url.query:
        params = parse_qs(url.query)
        group = params.get("set", ["all"])[0]
        assert group in sets
        if "view" in params:
            assert views[params["view"][0]]["group"] in sets[group], link
        if "vs" in params:
            assert params["vs"][0] in chart["tools"] and params["vs"][0] != "auto", link


class CheckHTML(HTMLParser):
    def __init__(self, path):
        super().__init__()
        self.path = path
        self.ids = set()
        self.references = set()
        self.feed(path.read_text())
        self.close()
        assert self.references <= self.ids, (path, self.references - self.ids)

    def handle_starttag(self, tag, attrs):
        if tag == "meta" and dict(attrs).get("property") in {"og:image", "og:url"}:
            validate(site, dict(attrs)["content"], self.path)
        for name, value in attrs:
            if name in ("href", "src"):
                validate(site, value, self.path)
            if name == "id":
                assert value not in self.ids, (self.path, value)
                self.ids.add(value)
            if name in {"aria-labelledby", "aria-describedby", "aria-controls", "for"}:
                self.references.update(value.split())
        if tag == "img":
            assert "alt" in dict(attrs)


for page in site.glob("*.html"):
    CheckHTML(page)
for path in [
    *root.glob("*.md"),
    *root.glob("guide/*.md"),
    *root.glob("integration/*/*.md"),
    *root.glob("benchmarks/**/*.md"),
]:
    for link in re.findall(r"\]\(([^)]+)\)", path.read_text()):
        validate(path.parent, link)
for css in site.glob("*.css"):
    for url in re.findall(r"url\(([^)]+)\)", css.read_text()):
        validate(site, url.strip("'\""))


def contains(rect, point):
    x, y, w, h = rect
    return x <= point[0] < x + w and y <= point[1] < y + h


# Score the public point maps independently of the Python report generator.
for row in raw["rows"]:
    key = row["group"] + "-" + row["id"]
    view, geo = views[key], maps[key]
    assert geo["reference"] == row["reference"] and geo["viewport"] == row["viewport"]
    assert view["tools"].keys() == geo["tools"].keys() == chart["tools"].keys()
    assert sum(view["autoSources"].values()) == view["tools"]["auto"]["hints"]
    if row["group"] == "apps":
        assert len(row["reference"]) == len(geo["names"]) == 12
    else:
        assert row["url"].startswith("https://")
        if row["group"] == "scale1":
            other = maps["web-" + row["id"]]
            assert geo["viewport"] == other["viewport"]
            assert len(geo["reference"]) == len(other["reference"])
    dx, dy = row["origin"]
    for tool, entry in view["tools"].items():
        sample = row["tools"][tool]
        points = geo["tools"][tool]
        assert points == [[x + w // 2 - dx, y + h // 2 - dy] for x, y, w, h in sample["boxes"]]
        assert len(points) == entry["hints"]
        inside = [p for p in points if contains([-dx, -dy, *row["size"]], p)]
        assert len(points) - len(inside) == entry["outside"]
        relevant = [p for p in inside if contains([0, 0, *geo["viewport"]], p)]
        counts = [
            sum(any(contains(rect, p) for rect in target) for p in relevant)
            for target in geo["reference"]
        ]
        assert entry["misses"] == [i for i, n in enumerate(counts) if not n]
        assert entry["hits"] == sum(n > 0 for n in counts)
        assert entry["total"] == len(counts)
        assert entry["duplicates"] == sum(counts) - entry["hits"]
        if tool in {"hints", "kbptr"}:
            assert entry["ms"] is None
        else:
            assert len(sample["ms"]) == len(sample["counts"]) == 5
            assert median(sample["ms"]) == entry["ms"] and sample["counts"][2] == len(points)

for group, where in sets.items():
    selected = [v for v in views.values() if v["group"] in where]
    assert len(selected) == 10 * len(where)
    for tool, result in chart["summary"][group].items():
        rows = [v["tools"][tool] for v in selected]
        for metric in ("hits", "total", "hints", "duplicates", "outside"):
            assert result[metric] == sum(r[metric] for r in rows)
        times = [r["ms"] for r in rows if r["ms"] is not None]
        assert result["ms"] == (round(median(times), 2) if times else None)
        assert result["meanCoverage"] == round(
            100 * sum(r["hits"] / r["total"] for r in rows) / len(rows), 2
        )
        ms = f"{result['ms']:.2f} ms" if times else "—"
        published = (
            f"| {chart['tools'][tool]} | {result['hits']} / {result['total']} | "
            f"{result['hits'] / result['total']:.1%} | {result['meanCoverage']:.2f}% | "
            f"{result['hints']:,} | {result['duplicates']:,} | {result['outside']:,} | {ms} |"
        )
        assert published in report, (group, published)

for tool, expected in {
    "auto": (792, 801, 1632, 15),
    "neru": (193, 801, 1547, 73),
    "segment": (777, 801, 5484, 1170),
    "kbptr": (796, 801, 6112, 1302),
    "hints": (212, 801, 2602, 112),
}.items():
    assert (
        tuple(chart["summary"]["all"][tool][k] for k in ("hits", "total", "hints", "duplicates"))
        == expected
    )
for tool in ("neru", "hints"):
    assert chart["summary"]["scale1"][tool]["hits"] == 667
assert views["apps-archiver"]["tools"]["api"]["misses"] == [11]
assert maps["apps-archiver"]["names"][11] == "Documents"
assert views["apps-archiver"]["tools"]["auto"]["misses"] == []
example = views["web-neru"]["tools"]
for key, count in {"auto": 63, "segment": 290}.items():
    assert example[key]["hits"] == example[key]["total"] == 37
    assert example[key]["hints"] == count

split = chart["mixed"]
assert split["clicks"] == split["attempts"] == 24
assert set(raw["mixed"]["reference"]) == {
    k for k, events in raw["mixed"]["clicks"] if events == [k]
}
for key, expected in {"api": (12, 12), "pixels": (24, 30), "auto": (24, 28)}.items():
    mode = split["modes"][key]
    assert (mode["hits"], mode["hints"]) == expected
    assert len(mode["points"]) == mode["hints"]
    assert mode["hits"] == sum(
        any(contains(rect, p) for p, _ in mode["points"]) for rect in split["reference"]
    )
print("Links, release metadata, 270 sets of points, published tables and 24 GTK clicks passed.")
