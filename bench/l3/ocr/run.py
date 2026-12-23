"""Compare a release measure executable with tesseract.js 7 on Windows or Linux."""
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

parity = Path(__file__).resolve().parents[3] / "bridge/ocr/parity"


def measure(command, image, count):
    with tempfile.TemporaryFile() as output:
        proc = subprocess.Popen([*command, parity / image, str(count)], stdout=output)
        if os.name == "nt":
            proc.wait()
        else:
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise RuntimeError((command, image, proc.returncode))
        output.seek(0)
        init, ms, *peak = map(float, output.readline().split())
        body = output.read().decode()
    rss = (peak[0] if os.name == "nt" else usage.ru_maxrss) / 1024
    return dict(open_ms=init, ms=ms, peak_mib=rss, text=body)


# BMP is decoded in ocr.pruv, so it is measured through the Node addon, not this bridge executable.
for image, count in [("page.png", 5), ("page.jpg", 5), ("page.gif", 5),
                     ("page.tif", 5), ("page.webp", 5), ("dense.png", 2), ("dense.png", 0)]:
    results = {}
    for engine, command in [("js", ["node", parity / "reference.cjs"]), ("native", [sys.argv[1]])]:
        if count:
            results[engine] = measure(command, image, count)
        else:
            trials = [measure(command, image, 0) for _ in range(5)]
            times = [row["ms"] for row in trials]
            results[engine] = dict(open_ms=median(row["open_ms"] for row in trials),
                                   ms=median(times), samples_ms=times,
                                   peak_mib=max(row["peak_mib"] for row in trials), text="")
    js, native = results["js"], results["native"]
    same = js["text"] == native["text"]
    passed = native["ms"] <= js["ms"] and native["peak_mib"] <= js["peak_mib"]
    print(json.dumps(dict(image=image, pages=count, same=same, performance=passed, **results)))
    if not same or (count and not native["text"].strip()):
        raise SystemExit("text mismatch or empty recognition")
