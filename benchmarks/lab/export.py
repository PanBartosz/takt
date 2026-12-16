"""Combine isolated JSON runs only. No screenshots, tree dumps, logs or profiles."""

import argparse
import json
from pathlib import Path

here = Path(__file__).resolve().parent
apps = {
    "dolphin": "Dolphin",
    "nautilus": "GNOME Files",
    "okular": "Okular",
    "code": "Visual Studio Code",
    "archiver": "Archive Manager",
    "inkscape": "Inkscape",
    "writer": "LibreOffice Writer",
    "firefox": "Firefox",
    "gimp": "GIMP",
    "transmission": "Transmission",
}
web = {
    "neru": "Neru docs",
    "github": "GitHub · Neru",
    "wiki": "Wikipedia PL",
    "mdn": "MDN · display",
    "arch": "Arch Linux",
    "books": "Books to Scrape",
    "python": "Python · pathlib",
    "hn": "Hacker News",
    "kde": "KDE Plasma",
    "rust": "The Rust Book",
}


def read(path):
    return json.loads(path.read_text())


def export(main, browser, scale):
    controls = read(here / "controls.json")
    rows = []
    for group, names in (("web", web), ("apps", apps), ("scale1", web)):
        for key, title in names.items():
            src = (
                main / key if group == "apps" else (scale if group == "scale1" else browser) / "web"
            )
            row = read(src / (key + ".json"))
            assert row["id"] == key
            if group == "apps":
                assert len(controls[key]) == 12
                row.update(
                    reference=[[box] for _, *box in controls[key]],
                    origin=[0, 0],
                    viewport=row["size"],
                    names=[s[0] for s in controls[key]],
                )
            else:
                assert row.pop("stable") and row["reference"] and row["url"].startswith("https://")
            row.update(group=group, title=title)
            rows.append(row)
    data = {"rows": rows, "mixed": read(main / "mixed" / "mixed.json")}
    payload = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    assert not any(term in payload for term in ("/home/", "/tmp/", "localhost", "@", "/run/user/"))
    return payload


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("main", type=Path, help="directory with native runs and the mixed fixture")
    parser.add_argument("browser", type=Path, help="directory with the 5/3 web run")
    parser.add_argument("scale", type=Path, help="directory with the 1x web run")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(export(args.main, args.browser, args.scale) + "\n")
