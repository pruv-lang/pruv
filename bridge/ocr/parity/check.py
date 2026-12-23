"""Prove the documents package and check the OCR-only Node export surface."""
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parents[3]
with tempfile.TemporaryDirectory() as temp:
    docs = pathlib.Path(temp) / "documents"
    shutil.copytree(root / "pkgs/documents", docs)
    source = docs / "root.pruv"
    # Node exports every public root function. Keep the two root dependencies
    # public and leave unrelated enum-valued document entries out of this addon.
    source.write_text(re.sub(r"(?m)^pub fn (?!(stopped|jpeg_orientation)\()", "fn ",
                             source.read_text(encoding="utf8")), encoding="utf8")
    args = [sys.argv[1], source, "--backend", "rust", "--emit", "napi",
            "--napi-state", "crate::ocr::OcrState", "-o", docs / "addon.rs"]
    for name, path in [("pruv_fs", "bridge/fs"), ("pruv_ocr", "bridge/ocr"),
                       ("pruv_str", "pkgs/engineimport/adapter")]:
        args += ["--rust-extern", f"{name}={root / path}"]
    for name in ("open", "status", "close", "image", "raw"):
        args += ["--napi-entry", f"crate::ocr::ocr_{name}"]
    subprocess.run(args + sys.argv[2:], check=True)
    bad = subprocess.run(args + ["--no-verify", "--napi-sync", "crate::ocr::ocr_image"],
                         capture_output=True, text=True)
    assert bad.returncode != 0 and "napi_glue" in bad.stdout + bad.stderr and "Cancel" in bad.stdout + bad.stderr, bad
