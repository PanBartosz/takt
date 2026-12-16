"""Check the location of two temporary viewport markers in a compositor readback."""

import io
import json
import subprocess as sp
import sys

from PIL import Image

x, y, w, h, vw, vh = map(int, sys.argv[1:])
shot = sp.check_output(["grim", "-s", "1", "-g", f"{x},{y} {w}x{h}", "-"])
image = Image.open(io.BytesIO(shot)).convert("RGB")


def locate(a, b):
    found = [
        (i - a, j - b)
        for i in range(a, min(w, a + 24 + w - vw + 2))
        for j in range(b, min(h, b + 24 + h - vh + 2))
        if all(abs(c - d) <= 4 for c, d in zip(image.getpixel((i, j)), (17, 243, 163)))
    ]
    assert 400 <= len(found) <= 625, (a, b, len(found))
    return [round(sum(p[k] for p in found) / len(found) - 11.5) for k in (0, 1)]


start = locate(14, 14)
end = locate(vw - 60, vh - 60)
assert all(abs(a - b) <= 1 for a, b in zip(start, end)), (start, end)
print(json.dumps(start))
