import json
import subprocess as sp


def query(*flags):
    return sp.check_output(["/bin-takt", "query", *flags], timeout=2)


report = json.loads(query())
windows = report["windows"]
assert len(windows) == 2, windows
assert any(w["via"] == "timeout" and w["visual"] >= 12 for w in windows), windows
assert any(w["api"] == 12 and not w["visual"] for w in windows), windows
assert not any(w["regions"] for w in json.loads(query("--strategy", "atspi"))["windows"])
print("PASS: an unresponsive provider falls back locally, neighbouring controls survive")
