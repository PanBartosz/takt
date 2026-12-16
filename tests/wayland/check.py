"""Exercise the actual layer, AT-SPI collection, crop and virtual pointer."""
import json
import os
from pathlib import Path
import subprocess as sp
import time

assert os.getenv("XDG_RUNTIME_DIR") == "/tmp/rt" and not Path("/dev/input").exists()


def cli(*args):
    out = sp.check_output(["/bin-takt", *args], timeout=3)
    return json.loads(out) if out else None


def key(keys):
    sp.run(["/tmp/sim", "lab"], input=(keys + "\n").encode(), check=True, timeout=2)
    time.sleep(.23)


def target(source, *opts):
    data = cli("query", *opts)
    return next(t["label"] for t in data["targets"] if t["source"] == source
                and 48 < t["rect"]["y"] < 111 and t["rect"]["x"] % 1152 < 242)


cli("show")
windows = cli("query")["windows"]
assert len(windows) == 2, windows
assert any(w["api"] == 12 and not w["regions"] for w in windows), windows
assert any(w["visual"] >= 12 and not w["api"] for w in windows), windows
key(target("atspi"))
cli("show")
key(target("vision"))
assert sorted(line.split()[1:] for line in Path("logs/clicks").read_text().splitlines()) == [
    ["L", "0"], ["R", "0"]]
assert not Path("logs/synthetic-keys").exists()

# Semantic filters never present pixel-only guesses as form fields.
cli("show")
semantic_x=next(t["rect"]["x"] for t in cli("query")["targets"] if t["source"]=="atspi")
key("~b")
assert cli("status")["filter"] == "buttons"
assert len(cli("query")["targets"]) == 12
key("~f")
assert cli("status")["filter"] == "fields"
assert not cli("query")["targets"]
key("~w")
windows = cli("query")["targets"]
assert len(windows) == 2, windows
key(next(t for t in windows if t["rect"]["x"] <= semantic_x < t["rect"]["x"]+t["rect"]["w"])["label"])
assert cli("status")["narrowed"] and len(cli("query")["targets"]) == 12, (cli("status"),cli("query")["windows"])
key("~y")
key(target("atspi"))
assert sp.check_output(["wl-paste","--no-newline"],timeout=2).decode() == "Nowy"
assert cli("status")["mode"] == "idle"
cli("show")
key("~k")
key(target("atspi"))
assert cli("status")["pinning"]
key("fa@")
assert target("atspi") == "fa" and cli("memory")["pins"] == 1
cli("cancel")
cli("show")
assert target("atspi") == "fa"
key("~kfa  @")
assert cli("memory")["pins"] == 0
cli("cancel")
assert len(Path("logs/clicks").read_text().splitlines()) == 2
print("PASS: filters, window selection, clipboard, pin and unpin without clicks",flush=True)

cli("show", "--strategy", "vision")
key("~b")
assert len(cli("query")["targets"]) == 12
key("~~")
unfiltered = cli("query")["targets"]
assert unfiltered and all(t["source"] == "vision" for t in unfiltered)
cli("cancel")
print("PASS: clearing a semantic filter restores the previous detector", flush=True)

for layout in ("corner", "mixed"):
    opts = ("--layout", layout)
    cli("show", *opts)
    status = cli("status")
    assert status["layout"] == layout and status["spread_initials"] == (layout == "mixed")
    if layout == "corner":
        key(".")
        assert cli("status")["rotation"] == 1
        key("~")
        assert cli("status")["mode"] == "menu"
        key("~")
        assert cli("status")["rotation"] == 0
    key(target("atspi", *opts))
    cli("show", *opts)
    key(target("vision", *opts))
    assert sorted(line.split()[1:] for line in Path("logs/clicks").read_text().splitlines()[-2:]) == [
        ["L", "0"], ["R", "0"]]
assert len(Path("logs/clicks").read_text().splitlines()) == 6

cli("session", '{"layout":"corner"}')
assert cli("profiles")["active"]["layout"] == "corner"
cli("save", '{"layout":"mixed","mixed_reverse":false}')
profile = cli("profiles")
assert not profile["temporary"] and profile["active"] == profile["saved"]
assert profile["active"]["layout"] == "mixed" and not profile["active"]["mixed_reverse"]
cli("save", "{}")

pure = cli("query", "--strategy", "atspi")
assert len(pure["targets"]) == 12
assert all(not w["regions"] for w in pure["windows"])
cli("show")
key("~s")
assert cli("status")["mode"] == "scroll"
assert not cli("query")["targets"]
key("~~")
assert len(cli("query")["targets"]) >= 24
key("~g")
key("~d")
assert cli("status")["mode"] == "grid"
key("!")
assert cli("status")["mode"] == "idle"
assert not Path("logs/synthetic-keys").exists()
print("PASS: mixed windows, six real clicks, three layouts, settings, API-only mode, scroll refresh and grid")
