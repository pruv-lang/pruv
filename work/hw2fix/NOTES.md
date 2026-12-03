# HW2-FIX + LAIRMAP-1 notes

Branch lair/read-and-do-that-bundle-8f22 (worktree pruv-8f22b4c0), base 88ef9c2b. Start 2026-12-04 02:43 KST.

## Part A (commit 645fbafc)
- spec-trace.yml (new, small): SPEC.md / tests/spec_trace.py / tests/spec/** pushes and PRs run
  `python tests/spec_trace.py --no-run` (about 1 s, no compiler build). ci.yml keeps `**.md` ignored, so heavy jobs
  stay skipped; ci.yml only gets a pointer comment. The full trace with the compiler still runs in run_all group
  spec_trace. Local: `python3 tests/spec_trace.py --no-run` -> `spec_trace: 2575/2575 passed`, rc 0.
- node-bridge.yml: added pruvc-rs/crates/**, pruvc-rs/Cargo.toml, Cargo.lock, rust-toolchain.toml,
  bench/l0/run.py, bench/g2/run.py (regen loads both) to push paths.
- regen.py: all sources compile into the temp dir first; gen/ is written (or compared) only after all succeed.
  - `regen.py --check` on 88ef9c2b with main's pruvc (same pruvc-rs source digest): rc 1, 26 files "out of date",
    identical list with the old regen.py (run from a temp copy, deleted). So the behaviour is unchanged, but
    FINDING: main's bridge/node/gen/ is stale against the current compiler for 26 of 47 sources
    (version_at_least, term_plain, decode_bytes, zip_total, encode_png, split_text, group_text, image_shrink,
    number_ranges, clip_sheet, kind_of, row_pieces, sheet_chunks, text_around, parse_html, docx_parts, tokenize,
    doc_labels, join_ranges, sheet_range, page_ranges, grouped_number, cell_date, extract_version, chunk_page,
    image_counts). With the new trigger paths the next compiler push will fail node-bridge regen until main runs
    `python3 bridge/node/regen.py` and commits gen/ (not done here: gen/ is outside this bundle's files).
  - Forced failure: fake PRUVC_RS that writes "garbage" for every source and exits 3 on tokenize -> rc 3,
    "compile failed for tokenize", `git status bridge/` shows only regen.py (gen/ unchanged).
- YAML: no python yaml module; parsed all three workflows with `ruby -ryaml` (jobs and paths as expected).

## Part B (WSL pruv-ubuntu Python 3.9)
- python-build-standalone 20241016 cpython-3.9.20 x86_64-unknown-linux-gnu install_only, sha256
  c20ee831f7f46c58fa57919b75a40eb2b6a31e03fd29aaa4e8dab4b9c4b60d5d, extracted to /root/py39 (no uv on the lane,
  no system python change, lane locks and ~/pruv* untouched).
- Binary: /root/py39/bin/python3.9 (Python 3.9.20; ssl, sqlite3, json import ok). Main puts it on the lane PATH.

## Part C (LAIRMAP-1)
- Copy of ~/Projects/lair/src (.ts/.tsx only, lair 657ef63e) at work/hw2fix/lair_src for the research workers
  (they only read inside the worktree). Not committed; deleted at the end.
- Brief work/hw2fix/lairmap_brief.md; two Codex gpt-6.2-astra high research delegations (1216f963 backend side,
  cc5fe0bc desktop/renderer/shared side).

## Temp copies (all deleted)
- /tmp/hw2fix_py39.sh, /tmp/hw2fix_regen_check.log, /tmp/hw2fix_regen_orig.log, /tmp/hw2fix_fake.* (fake compiler),
  bridge/node/regen_orig_tmp.py, WSL mktemp download dir.

## Part C result
- docs/LAIR_PORT_MAP.md written from the two research answers; cited paths (spec docs, bench/l3 files,
  `port.pruv:549` thread_slot, `guest-page-number.ts` bounds, `speech/index.ts:72` 750/0) and the P-row names were
  checked by hand; TS line counts are my own `wc -l` over lair 657ef63e.
- work/hw2fix/lair_src deleted after use.
- End 2026-12-04 (see commit time).
