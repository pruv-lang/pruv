# Network request ring: slice / weight / eviction / event ladder, editor candidate

This LMAP-OG piece ports the pure parts of Lair `src/desktop/browser/network-records.ts` (lines 1-111) and `editCandidate`
(`src/desktop/browser/agent-type.ts` lines 71-80) at commit `33d3e35c` (read only via `git show`). The Node judge pins the
sha256 of both texts (`63d85501…` for the whole file, `acd2e752…` for the `editCandidate` text), runs the real TypeScript
with a fake redactor (`secret` becomes `[redacted]`) and a fake `Date.now`, and observes the ring through real `touchNet`,
`confirmDocument` and `recordNet` calls.

Host (not ported): `Date.now`, the record Map and `NetRecord` objects, CDP params and method dispatch, the redactor, the
60-entry header slice, `typeof` guards, `String(value)`, duplicate-key collapse.

## Entries

| Entry | Result |
| --- | --- |
| `slice_end(s, max)` | byte end of the longest whole-char prefix of at most `max` UTF-16 units |
| `post_cut(post)` | `slice_end(post, 2048) < len(post)` |
| `header_cost(name, value)` | byte length of the capped name (100) / value (1000) pair |
| `net_weight(url, post, failure, mime, req_headers, res_headers)` | 200 + the six scalars |
| `bytes_after(bytes, weight, old)` | `bytes + weight - old` |
| `ring_evict(weights, bytes)` | drop count (oldest first) while `left > 200 \|\| (total > 1 MiB && left > 1)`; -1 for a weight outside 0..2^40 |
| `confirm_pick(loader_set, main, is_doc, loader_eq, inout lift)` | writes 1/0 per record, returns the count |
| `is_main(frame_known, same)` | main-frame test |
| `net_event_verdict(...)` | code 0 nothing, 1 main frame only, 2 main frame + loader, 3 redirect, 4 new record, 5 response, 6 data, 7 finished, 8 canceled, 9 failed with text, 10 failed generic |
| `edit_candidate(editable, focusable)` | 0 not an editor, 1 plain, 2 richtext |
| `edit_scan(kinds, values)` | last property wins |

## Unit choice

UTF-16 units are counted from UTF-8 bytes: a continuation byte (128..191) counts 0, a lead byte of 240 or more counts 2,
anything else 1 (same rule as bench/l3/chunks "Unit choice"; nothing is copied). Hand Rust walks bytes as `u8` / `usize`
and is never widened to `i64` (LMAPHE-S1).

## Known differences (KD)

- KD-1: a TS slice that splits a surrogate pair leaves a lone surrogate. The spec cuts before the char; the judge asserts
  the TS result differs for those fixtures.
- KD-2: the `ring_evict` -1 guard (weight outside 0..2^40) is unreachable from TS; covered by spec-only fixtures.
- A post cut is computed on the raw `postData` units; `edit_scan` takes codes from the host.

## Gaps cited

LMAPJE-P1 / KR-P1 / LG-P1 (tiny cross-object entry, `edit_candidate_tiny`), LMAPHB-P1 / HC-P1 (rs/llvm cross-object entry
not inlined, `ring_evict_L`), LMAPHW-P2 (array-arg entry), LMAPKG-S1 / KO-G1 (no `is_char_boundary` ensures through a usize
index), LMAPHE-S1. Entry requires are the code ranges only; no per-element `forall`.

## Run

`python3 run.py --lair-copy <dir with src/desktop/browser/{network-records,agent-type}.ts> [--perf --rounds 7]` (the PC has no
Lair checkout; without `--lair-copy` the files are read from `/Users/spica4345/Projects/lair` at `33d3e35c`). Files:
`hand/netrecords.rs`, `root.pruv`, `judge.mjs`, `harness.rs`, `run.py`.
