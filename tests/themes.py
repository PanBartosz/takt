"""Check every local theme, style and preset via a private socket, offline."""

import json
import os
import socket
import subprocess as sp
import tomllib
from itertools import product
from pathlib import Path
from tempfile import TemporaryDirectory

bin_path = Path(__file__).resolve().parents[1] / "target/release/takt"
config = Path(os.getenv("XDG_CONFIG_HOME", Path.home() / ".config"))


def profiles(folder, key):
    return [
        dict(tomllib.loads(p.read_text()), id=p.stem)
        for p in (config / folder / key).glob("*.toml")
    ]


def luminance(rgb):
    def linear(channel):
        v = channel / 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return sum(k * linear((rgb >> b) & 255) for k, b in zip((0.2126, 0.7152, 0.0722), (16, 8, 0)))


def contrast(a, b):
    lo, hi = sorted((luminance(a), luminance(b)))
    return (hi + 0.05) / (lo + 0.05)


with TemporaryDirectory() as tmp, socket.socket(socket.AF_UNIX) as server:
    env = dict(
        os.environ, XDG_RUNTIME_DIR=tmp, XDG_CONFIG_HOME=tmp, HYPRLAND_INSTANCE_SIGNATURE="demo"
    )
    palettes = profiles("desktop-theme", "themes")
    styles = profiles("desktop-style", "styles")
    if not palettes:
        palettes = [
            {
                "id": "test-dark",
                "colors": {
                    "background": "#111217",
                    "surface": "#212329",
                    "accent": "#d0fc58",
                    "text": "#fafafa",
                },
            },
            {
                "id": "test-light",
                "colors": {
                    "background": "#ffffff",
                    "surface": "#e7e7e7",
                    "accent": "#157342",
                    "text": "#222222",
                },
            },
        ]
    if not styles:
        styles = [
            {"id": str(i), "panels": {"control": i}, "windows": {"animations": bool(i)}}
            for i in [0, 4, 12]
        ]
    options = json.loads(sp.check_output([bin_path, "profiles"], env=env))["presets"]
    assert palettes and styles and options
    (Path(tmp) / "takt").mkdir()
    server.bind(tmp + "/takt/control")
    server.listen(1)
    server.settimeout(4)
    colors = Path(tmp) / "desktop-theme/current/palette.json"
    layout = Path(tmp) / "desktop-style/current/style.json"
    colors.parent.mkdir(parents=True)
    layout.parent.mkdir(parents=True)
    ratios = []
    for theme, style, preset in product(palettes, styles, options):
        colors.write_text(json.dumps(theme))
        layout.write_text(json.dumps(style))
        with sp.Popen(
            [bin_path, "show", "--options", json.dumps(preset["options"])], env=env
        ) as proc:
            client, _ = server.accept()
            with client, client.makefile() as data:
                request = json.load(data)
            assert proc.wait(timeout=3) == 0
        p = request["palette"]
        assert p["style"] == style["id"] and p["theme"] == theme["id"]
        assert p["radius"] == min(10, style["panels"]["control"])
        assert p["animate"] == style["windows"]["animations"]
        assert p["accent"] == int(theme["colors"]["accent"][1:], 16)
        ratios.append(contrast(p["fill"], p["ink"]))
        assert ratios[-1] >= 4.5, (theme["id"], style["id"], preset["name"])
    print(
        f"{len(palettes)} palettes × {len(styles)} styles × {len(options)} presets, "
        f"{len(ratios)} passed, lowest contrast {min(ratios):.2f}:1"
    )
