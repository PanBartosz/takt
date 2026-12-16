"""Isolated Brave, generated local document, no external traffic or user profile."""

import json
import os
import statistics
import subprocess as sp
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

assert (
    os.environ["XDG_RUNTIME_DIR"] == "/tmp/rt"
    and Path.cwd() == Path("/tmp")
    and not Path("/dev/input").exists()
)
events = {}


class Server(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        if self.path == "/state":
            self.wfile.write(events.get("state", "").encode())
            return
        self.wfile.write(Path("/test/browser/index.html").read_bytes())

    def do_POST(self):
        events[self.path] = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.send_response(204)
        self.end_headers()


server = ThreadingHTTPServer(("127.0.0.1", 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
addr = f"http://127.0.0.1:{server.server_port}"
with open("logs/brave", "w") as log:
    browser = sp.Popen(
        [
            "/usr/bin/brave",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-networking",
            "--disable-sync",
            "--disable-gpu",
            "--force-renderer-accessibility",
            "--ozone-platform=wayland",
            "--lang=pl",
            addr,
        ],
        stdout=log,
        stderr=log,
    )


def query(*args):
    return json.loads(sp.check_output(["/bin-takt", "query", *args]))


def wait_for(predicate):
    for _ in range(90):
        if predicate():
            return
        time.sleep(0.09)
    raise AssertionError((list(events), browser.poll()))


wait_for(lambda: "/layout" in events)
time.sleep(1.0)
page = events["/layout"]
print("layout", page["dpr"], page["w"], page["h"], flush=True)


def cli(*args):
    out = sp.check_output(["/bin-takt", *args], timeout=3)
    return json.loads(out) if out else {}


def key(text):
    sp.run(["/tmp/sim", "lab"], input=(text + "\n").encode(), check=True, timeout=3)
    time.sleep(0.26)


def mapped(report):
    result = {}
    for t in report["targets"]:
        r = t["rect"]
        x, y = r["x"] + r["w"] // 2, r["y"] + r["h"] // 2 - (1296 - page["h"])
        for i, b in enumerate(page["targets"]):
            if b["left"] <= x < b["right"] and b["top"] <= y < b["bottom"]:
                assert i not in result, (i, t, result[i])
                result[i] = t
    return result


visible = {0, 1, 2, 3, 4, 5, 6, 7, 9, 15}
for mode in ["atspi", "auto"]:
    samples = [query("--scope", "window", "--strategy", mode) for _ in range(10)]
    rows = mapped(samples[-1])
    times = sorted(d["total_us"] / 1000 for d in samples)
    print(
        mode,
        "hits",
        sorted(rows.keys()),
        "visible",
        len(visible.intersection(rows)),
        "extra",
        len(set(rows) - visible),
        "median ms",
        round(statistics.median(times), 2),
        "last",
        samples[-1]["windows"][0]["via"],
        flush=True,
    )
if os.environ["BROWSER_TEST"] == "--brave":
    assert set(rows) == visible
    assert all(t["source"] == "dom" for t in rows.values())
    assert all(any(t["source"] == "atspi" for t in d["targets"]) for d in samples)
    assert cli("memory")["browser"]
    assert query("--options", '{"browser":false}')["windows"][0]["via"] != "brave-dom"
    cli("show")
    key("~f")
    assert set(mapped(query())) == {2, 6}
    key("~a")
    assert set(mapped(query())) == {1, 15}
    key("~y")
    assert set(mapped(query())) == {1, 15}
    key(mapped(query())[1]["label"])
    assert sp.check_output(["wl-paste", "--no-newline"], timeout=2).decode() == addr + "/real"
    assert "/click" not in events
    print("PASS: fields, links and Copy without navigation", flush=True)
    cli("show")
    key("~a")
    key("~m")
    key(mapped(query())[15]["label"])
    assert events.get("/aux") == [1, 15]
    print("PASS: native middle click on filtered link", flush=True)
    cli("show")
    key("~h")
    key(mapped(query())[8]["label"])
    assert events.get("/hover") is True
    cli("show")
    key(mapped(query())[8]["label"])
    assert events.get("/click") == 8, events.get("/click")
    print("PASS: hover reveals a new target for the next scan", flush=True)
    cli("show")
    before = mapped(query())
    events["state"] = "hide"
    time.sleep(0.26)
    key(before[0]["label"])
    assert events.get("/click") == 8
    after = mapped(query())
    assert 0 not in after
    assert all(before[i]["label"] == after[i]["label"] for i in visible - {0})
    key(after[9]["label"])
    assert events.get("/click") == 9
    print("PASS: stale click cancelled, stable codes, actual shadow button click", flush=True)
    cli("show")
    key("~k")
    key(mapped(query())[3]["label"])
    key("fa@")
    assert mapped(query())[3]["pinned"] and mapped(query())[3]["label"] == "fa"
    cli("cancel")
    other = ThreadingHTTPServer(("127.0.0.1", 0), Server)
    threading.Thread(target=other.serve_forever, daemon=True).start()
    events["state"] = f"http://127.0.0.1:{other.server_port}"
    wait_for(lambda: events["/layout"]["origin"] == events["state"])
    wait_for(lambda: query()["windows"][0]["via"] == "brave-dom")
    assert not any(t.get("pinned") for t in query()["targets"])
    assert cli("memory")["pins"] == 1
    print(
        "PASS: browser toggle and pin isolation between identical pages on separate origins",
        flush=True,
    )
browser.terminate()
browser.wait(timeout=3)
