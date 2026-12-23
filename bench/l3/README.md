# bench/l3: larger Pruv programs and libraries

- `lib/`: Pruv ports of parser helpers, each with a hand Rust baseline.
- `pkgs/`: Pruv library packages (JSON, text, transport, HTTP framing, process supervision and others).
- `mcp/`: a client check for an MCP stdio server.
- `ocr/`: image and page preparation for OCR.
- `engineimport/`: a streaming importer for session records.

The Pruv sources, the hand Rust baselines, the case generators and the proof checks are here and build on their own.
Comparison tests against another implementation are not included, so a `run.py` that compares against it stops when those
files are missing. CI and `cargo test` do not run them.
