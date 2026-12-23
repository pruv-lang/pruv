"""Strict reader for Rust proof logs. Invalid tails must be repaired before inspection."""
import hashlib
from pathlib import Path


def records(root, kind="q"):
    tag = {"q": b"Q", "fn": b"F"}[kind]
    for path in sorted((Path(root) / "pruv-store-1").glob(kind + ".*.log")):
        data = path.read_bytes()
        assert data[:16] == b"pruv-store 1 " + tag + b"\n\0", path
        pos = 16
        while pos < len(data):
            assert data[pos:pos + 2] == b"\xa5" + tag, (path, pos)
            size = int.from_bytes(data[pos + 2:pos + 4], "little")
            assert kind != "q" or size == 0
            end = pos + 36 + size
            assert hashlib.sha256(data[pos:end]).digest()[:8] == data[end:end + 8], (path, pos)
            yield data[pos + 4:pos + 36].hex(), data[pos + 36:end].decode()
            pos = end + 8
