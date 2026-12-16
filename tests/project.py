"""Check relative links, release metadata and the chart on a clean checkout."""

import json
import re
import tomllib
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
site = root / "docs"
index = (site / "index.html").read_text()
assert f"takt-v{version}-linux-x86_64.tar.gz" in index
assert f"v{version}" in (root / "README.md").read_text()
chart = json.loads((site / "results.json").read_text())
assert len(chart) == 20
for tool, expected in (("takt", (1199, 1203, 1635, 40)), ("neru", (1044, 1203, 3528, 395))):
    assert (
        tuple(sum(r[tool][k] for r in chart) for k in ("hits", "total", "hints", "duplicates"))
        == expected
    )


def validate(folder, link):
    url = urlsplit(link)
    if url.scheme:
        if url.netloc == "github.com" and url.path.startswith("/PanBartosz/takt/blob/main/"):
            validate(root, url.path.split("/main/")[1])
        return
    if url.path:
        dest = (folder / unquote(url.path)).resolve()
        assert dest.is_relative_to(root) and dest.exists(), (folder, link)


class CheckHTML(HTMLParser):
    def handle_starttag(self, tag, attrs):
        for name, value in attrs:
            if name in ("href", "src"):
                validate(site, value)
                if value.startswith("#"):
                    assert f'id="{value[1:]}"' in index, value


CheckHTML().feed(index)
for path in [*root.glob("*.md"), *root.glob("guide/*.md"), *root.glob("integration/*/*.md")]:
    for link in re.findall(r"\]\(([^)]+)\)", path.read_text()):
        validate(path.parent, link)
print("Local links, chart totals and release metadata passed.")
