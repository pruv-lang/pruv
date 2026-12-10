# Network request ring: slice / clip / headers / weight / eviction / event ladder, editor candidate

This LMAP-OG piece, moved to a new pin by LMAP-ZL, ports the pure parts of Lair `src/desktop/browser/network-records.ts`
(lines 1-125), `editCandidate` (`src/desktop/browser/agent-type.ts` lines 74-83) and `overNetLimit` / `addressHeaderName` /
`secretHeaderName` (`src/desktop/browser/net-redact.ts` lines 8-20) at commit `dc75b4738` (read only via `git show`). The
Node judge pins the sha256 of the three texts (`e0763d44…`, `d22f705d…`, `5b9e1f3f…`), runs the real TypeScript with fake
host pieces (the redactor turns `secret` into `[redacted]`, `redactText` turns `key` into `K` and `pin` into
`<pin-hidden>`, `redactNetUrl` hides a `pw=` value, plus `Date.now`) and observes `clip`, `trimHeaders`, `touchNet`,
`confirmDocument` and `recordNet`.

Host (not ported): `Date.now`, the record Map and `NetRecord` objects, CDP params and method dispatch, the redactor,
`redactText`, `redactNetUrl`, the 60-entry header slice, `typeof` guards, `String(value)`, duplicate-key collapse.

## Entries (hand Rust and Pruv: same functions, same order, same types)

| Entry | Result |
| --- | --- |
| `slice_end(s, max: usize) -> usize` | byte end of the longest whole-char prefix of at most `max` UTF-16 units |
| `post_cut(post) -> bool` | the raw post is longer than 2048 units |
| `over_net_limit(text) -> bool` | over 1 MiB (units, then UTF-8 bytes) |
| `secret_header_name(name) -> bool` | ASCII-case-insensitive `SECRET_NAME` substring test |
| `address_header_name(name) -> bool` | `location` / `referer` / `referrer` |
| `clip_step(text, masked, limit) -> ClipStep` | `Empty`, `Keep`, `Recut` (host runs `redactText`, then `slice_end(again, limit)`) |
| `header_step(name, value) -> HeaderStep` | `Blank`, `Secret`, `Address`, `Plain` |
| `header_bytes(headers: Vec<Header>) -> usize` | byte total of the stored pairs |
| `net_weight(Sizes, req, res) -> usize` | 200 + the six sizes |
| `bytes_after(bytes, weight, old) -> usize` | `bytes + weight - old` |
| `ring_evict(weights: Vec<usize>, bytes) -> Option<usize>` | drop count (oldest first); `None` for a weight over the total |
| `confirm_pick(loader_set, rows: Vec<DocRow>) -> Vec<usize>` | lifted indices, ascending, exactly the matching rows (proved) |
| `is_main(frame_known, same)` | main-frame test |
| `net_event_verdict(NetEvent, EventFacts) -> NetStep` | the event ladder |
| `edit_candidate(Editable, focusable) -> EditPick` | `{ editor, richtext, focusable }` |
| `edit_scan(props: Vec<Prop>) -> EditPick` | last property wins |

Private helpers on both sides: `utf16_units`, `fold_byte`, `fold_at`. Structure differences: 0 (run.py checks the function
names, order and visibility; slices in hand Rust are `Vec` params in Pruv).

## Unit choice

UTF-16 units are counted from UTF-8 bytes: a continuation byte (128..191) counts 0, a lead byte of 240 or more counts 2,
anything else 1 (same rule as bench/l3/chunks "Unit choice"; nothing is copied). Hand Rust walks bytes as `u8` / `usize`
and is never widened to `i64` (LMAPHE-S1).

## Known differences (KD)

- KD-1: a TS slice that splits a surrogate pair leaves a lone surrogate. The spec cuts before the char; the judge asserts
  the TS result differs for those fixtures.
- KD-2: the `ring_evict` `None` guard is unreachable from TS (the byte total is the sum of the weights); spec-only fixtures.
- KD-3: `toLowerCase()` in `secretHeaderName` folds non-ASCII letters (U+212A KELVIN SIGN to `k`); the port folds ASCII
  only. The judge asserts the TS result for those fixtures.
- KD-4: a lone surrogate (3 bytes for `Buffer.byteLength`) has no UTF-8 `str` input; host side.
- `header_bytes` skips a pair with a side over 1 MiB (cannot come out of `clip`); spec-only fixtures.

## Gaps cited

LMAPJE-P1 / KR-P1 / LG-P1 (tiny cross-object entry, `edit_candidate_tiny`), LMAPHB-P1 / HC-P1 (rs/llvm cross-object entry
not inlined, `ring_evict_L`), LMAPHE-S1. New cells over hand are in the GAPS rows named `LMAPZL-*`.

## Run

`python3 run.py [--lair-copy <dir with src/desktop/browser/...>] [--perf --rounds 7 | --perf-only]`. Without `--lair-copy`
the three files are read from `$LAIR_REPO` (default `~/Projects/lair`) at `dc75b4738`. Files: `hand/netrecords.rs`,
`root.pruv`, `judge.mjs`, `harness.rs`, `run.py`.

## Perf history (pin 33d3e35c, PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 4.4-20.1 at run start (loaded: up to 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | ring_evict_L | 0.997 (0.971-1.024) | noise band (under median) |
| rs/rust | ring_evict_deep_L | 0.802 (0.788-0.821) | at or under hand |
| rs/rust | net_weight_M | 1.212 (1.076-1.231) | over hand in every run |
| rs/rust | confirm_pick_M | 0.945 (0.942-0.960) | at or under hand |
| rs/rust | slice_end_L | 0.985 (0.961-1.009) | noise band (under median) |
| rs/rust | edit_candidate_tiny | 0.994 (0.983-1.001) | noise band (under median) |
| rs/llvm | ring_evict_L | 1.569 (1.388-1.666) | over hand in every run |
| rs/llvm | ring_evict_deep_L | 0.810 (0.797-0.816) | at or under hand |
| rs/llvm | net_weight_M | 1.292 (1.259-1.315) | over hand in every run |
| rs/llvm | confirm_pick_M | 0.946 (0.936-0.975) | at or under hand |
| rs/llvm | slice_end_L | 1.216 (1.170-1.267) | over hand in every run |
| rs/llvm | edit_candidate_tiny | 1.298 (1.260-1.304) | over hand in every run |
