"""Distinguish a missing bus, stalled discovery and a slow working registry."""

import ast
import json
import os
import select
import socket
import subprocess as sp
import tempfile
import time
from pathlib import Path

assert Path.cwd() == Path("/tmp") and not Path("/dev/input").exists()
assert os.environ["XDG_RUNTIME_DIR"] == "/tmp/rt" and Path("/bin-takt").is_file()
(address,) = ast.literal_eval(
    sp.check_output(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            "org.a11y.Bus",
            "--object-path",
            "/org/a11y/bus",
            "--method",
            "org.a11y.Bus.GetAddress",
        ],
        text=True,
    )
)
assert address.startswith("unix:path=/tmp/rt/")
bus = address.split(",", 1)[0].removeprefix("unix:path=")


def delayed_lookup(listener, path):
    # Hold the first handshake. Subsequent toolkit connections go directly
    # to the isolated AT-SPI bus via the same path.
    client, _ = listener.accept()
    with client, socket.socket(socket.AF_UNIX) as upstream:
        path.unlink()
        path.symlink_to(bus)
        upstream.connect(bus)
        time.sleep(0.018)
        while True:
            ready, _, _ = select.select([client, upstream], [], [], 1)
            assert ready, "registry handshake stalled"
            for peer in ready:
                data = peer.recv(65536)
                if not data:
                    return
                (upstream if peer is client else client).sendall(data)


with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
    root = Path(tmp)
    for name in ("hypr", "wayland-1"):
        (root / name).symlink_to(Path("/tmp/rt") / name)
    endpoint = root / "registry"
    env = dict(os.environ, XDG_RUNTIME_DIR=tmp, AT_SPI_BUS_ADDRESS=f"unix:path={endpoint}")
    query = ["/bin-takt", "query", "--strategy", "atspi"]
    daemon = sp.Popen(["/bin-takt", "serve"], env=env)
    try:
        for _ in range(100):
            if (root / "takt/control").is_socket():
                break
            time.sleep(0.01)
        missing = json.loads(sp.check_output(query, env=env, timeout=2))
        assert {w["via"] for w in missing["windows"]} == {"no-bus"}, missing["windows"]
        with socket.socket(socket.AF_UNIX) as listener:
            listener.bind(str(endpoint))
            listener.listen(2)
            listener.settimeout(2)
            stalled = json.loads(sp.check_output(query, env=env, timeout=2))
            listener.accept()[0].close()
            assert {w["via"] for w in stalled["windows"]} == {"registry-timeout"}, stalled[
                "windows"
            ]
            assert not stalled["targets"] and not any(w["regions"] for w in stalled["windows"])
            with sp.Popen(query, env=env, stdout=sp.PIPE) as process:
                delayed_lookup(listener, endpoint)
                report = json.loads(process.communicate(timeout=2)[0])
            assert report["registry_us"] >= 17000, report["registry_us"]
            assert [w["api"] for w in report["windows"]] == [12, 12], report["windows"]
            print(
                "PASS: missing bus, registry timeout and delayed discovery in",
                report["registry_us"],
                "µs with both windows intact",
            )
    finally:
        daemon.terminate()
        daemon.wait(timeout=2)
