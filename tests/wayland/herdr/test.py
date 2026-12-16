"""Exercise Herdr with a real private AT-SPI bus and virtual pointer."""

import itertools
import json
import os
import subprocess as sp
import time
from pathlib import Path

assert os.getcwd() == "/tmp" and os.environ["XDG_RUNTIME_DIR"] == "/tmp/rt"
assert not Path("/dev/input").exists() and Path("/herdr/personal.json").exists()


def get(*args):
    return json.loads(sp.check_output(args, timeout=4) or b"null")


def do(command, **params):
    get("herdr-app", "do", command, json.dumps(params))


def key(text):
    sp.run(["/tmp/sim", "lab"], input=(text + "\n").encode(), check=True, timeout=3)
    time.sleep(0.28)


def scan(show=False):
    if show:
        get("/bin-takt", "show")
    data = get("/bin-takt", "query")
    assert "example.invalid" not in str(data) and "some.rs" not in str(data)
    return data["targets"]


def links(items):
    return sorted(
        (t for t in items if t.get("ctrl_click")), key=lambda t: (t["rect"]["y"], t["rect"]["x"])
    )


def clicked(item):
    before = set(Path("rt").glob("trap-*"))
    key(item["label"])
    new = set(Path("rt").glob("trap-*")) - before
    assert len(new) == 1, (item, new)
    return json.loads(new.pop().read_text())["link"]


do("layout.switch", name="lab")
do(
    "space.new",
    name="Sandbox",
    folder="/tmp/home/work",
    argv=["/bin/bash", "/test/herdr/fixture.sh"],
)
time.sleep(0.42)
do("pane.split", direction="down")
time.sleep(1.0)
panes = [t["pane"] for t in get("herdr-app", "ls")["spaces"][0]["tabs"][0]["terminals"]]
assert len(panes) == 2

for i in range(12):
    items = scan()
    assert len(links(items)) == 4, (i, items)
    assert sum(t["role"] == 79 for t in items) == 2, (i, [t["role"] for t in items])
    assert any(t["role"] == 37 for t in items)
print("Two terminals, tab and four link hints", flush=True)

for i in [0, 1, 0]:
    inputs = sorted([t for t in scan(True) if t["role"] == 79], key=lambda t: t["rect"]["y"])
    key(inputs[i]["label"])
    assert get("herdr-app", "status")["focused_pane"] == panes[i]
print("Both terminal inputs focus the intended split", flush=True)

scan(True)
key("~f")
fields = sorted(scan(), key=lambda t: t["rect"]["y"])
assert len(fields) == 2 and all(t["role"] == 79 for t in fields), fields
key(fields[-1]["label"])
assert get("herdr-app", "status")["focused_pane"] == panes[1]
scan(True)
key("~a")
assert len(scan()) == len(links(scan())) == 4
assert clicked(links(scan())[0])["url"] == "https://example.invalid/first"
print("PASS: filtered prompt focus and native Herdr link", flush=True)

for i, expected in enumerate(["first", "file", "hidden", "next"]):
    hit = clicked(links(scan(True))[i])
    if expected == "file":
        assert (hit["path"], hit["line"], hit["column"]) == ("/tmp/home/some.rs", 19, 3), hit
    else:
        assert hit["url"] == "https://example.invalid/" + expected, hit
print("Native URLs, file position, wide characters and OSC 8", flush=True)

scan(True)
key("~l")
words = links(scan())
assert len(words) > 9, words
assert clicked(words[6])["url"] == "https://example.invalid/any"
print("Arbitrary OSC 8 label via Space L", flush=True)

do("terminal.scroll", to="top")
time.sleep(0.32)
history = links(scan(True))
assert len(history) == 1, history
assert clicked(history[0])["url"] == "https://example.invalid/history"
do("terminal.scroll", to="bottom")
time.sleep(0.25)
assert len(links(scan())) == 4
print("Scrolled terminal targets the visible history row and then the live viewport", flush=True)

# The + button lives next to the conversation search in the lab layout.
plus = next(t for t in scan(True) if t["role"] == 43 and abs(t["rect"]["x"] - 2047) < 4)
key(plus["label"])
assert get("herdr-app", "status")["overlays"][-1] == "new-menu"
popup = scan()
assert 4 <= len(popup) <= 10 and all(t["source"] == "vision" for t in popup), popup
centers = sorted(t["rect"]["y"] + t["rect"]["h"] / 2 for t in popup)
assert all(y - x > 14 for x, y in itertools.pairwise(centers)), centers
do("overlay.close")
time.sleep(0.2)
print("New tab menu grouped into", len(popup), "actions", flush=True)

for name in [
    "personal-picker",
    "personal-library",
    "personal-mod-health",
    "plumbing",
    "personal-desk",
    "personal-codex",
]:
    do("mod.open", name=name)
    time.sleep(0.3)
    for _ in range(3):
        targets = scan()
        assert targets and not links(targets), (name, targets)
        assert any(t["role"] == 43 for t in targets)
        if name in ["personal-picker", "personal-library", "plumbing"]:
            assert any(t["role"] == 79 for t in targets)
    do("overlay.close")
    time.sleep(0.17)
print("Only the active dialog is targeted", flush=True)

# A new modal or scrolling output must not turn a stale URL into a click.
old = links(scan(True))[0]
do("mod.open", name="personal-picker")
time.sleep(0.35)
before = set(Path("rt").glob("trap-*"))
key(old["label"])
assert before == set(Path("rt").glob("trap-*"))
get("/bin-takt", "cancel")
do("overlay.close")
assert not get("herdr-app", "status")["errors"]
print("Stale link cancelled", flush=True)

# Native file and change lists lack semantic rows. Keep image analysis
# local to the right-hand panel while both terminal viewports reflow.
time.sleep(0.18)
for panel in ["files", "changes"]:
    do("layout.select", stack="panel-body", child=panel)
    do("layout.show", id="panel")
    time.sleep(0.55)
    data = get("/bin-takt", "query")
    window = next(w for w in data["windows"] if w["class"] == "herdr-app")
    assert window["via"] == "herdr" and window["visual"] > 0, (panel, data["registry_us"], window)
    assert all(r["x"] > 1800 for r in window["regions"]), (panel, window)
    if panel == "files":
        # A Git mark for each untracked file must not double the hint count.
        assert 30 <= window["visual"] <= 34, window
    assert len(links(data["targets"])) == 4, (panel, window)
    if panel == "changes":
        assert any(t["role"] == 79 and t["rect"]["x"] > 1800 for t in data["targets"])
    print(panel, window["api"], "API and", window["visual"], "local image targets", flush=True)
do("layout.hide", id="panel")
time.sleep(0.4)
do("app.zoom_in")
do("app.zoom_in")
time.sleep(0.6)
assert clicked(links(scan(True))[1])["path"] == "/tmp/home/some.rs"
assert not get("herdr-app", "status")["errors"]
print("File position after reflow and zoom", flush=True)
