# Browser secret redaction (LMAP-NJ)

Pure decisions from Lair commit `d0be5789`, file `src/desktop/browser/secret-guard.ts` (identical to `417befa1`). The Node oracle runs the exact pinned source lines (SHA-256 asserted line by line) with host fakes for `unknownSecretNodes` and `secretCaptureNodes`. Pass a directory holding that one file at `src/desktop/browser/secret-guard.ts` as `--lair-copy` (untracked, ignored; the PC has no Lair checkout).

| Entry | Lair lines | Result |
|---|---|---|
| `redact(text, joined, lens)` | `redactValues` 50-64 | every occurrence of every value, overlaps merged, each merged run becomes one `■`; empty set or empty text returns the text |
| `keep_secret(len_units)` | `rebuildSecrets` 84 | kept only when the UTF-16 length is over 2 (KD-2: the host passes the unit count) |
| `redact_verdict(has_values, unknown_nodes)` | `redactSecretText` 43-48 | 0 text unchanged, 1 the single `■`, 2 redact |
| `network_verdict(has_current, has_recent, unknown_nodes)` | `networkSecretRedactor` 73-79 | 0 unchanged, 1 the single `■`, 2 apply `current` then `recent` |

Host: the WeakMaps, `Field` records, HMAC fingerprints, printing / pending-write / evaluate state, `withSecretFreeOutput`, `recordSecret`, `secretCaptureNodes` and `redactNetworkSecretText`. The values reach `redact` as one joined text plus an `[i64]` of byte lengths in Set insertion order (no `Vec<String>` entry, LMAPIZ-P1).

## Why the sweep equals the TS ordering
The TS pushes `[start, stop]` for every occurrence (`indexOf(value, at + 1)`, so overlapping hits of one value all count), sorts by start (stable) and emits `■` when `start >= end`, then `end = max(end, stop)`. The sweep visits byte positions in increasing order, takes the largest stop of the values that start there, and applies the same two statements. Ties of equal start collapse because the first match sets `end > start`. UTF-8 is self-synchronising, so a byte match of a valid value starts on a char boundary (the `is_char_boundary` guards never fire). Cost shape: O(n x values x value length), the same scans as the TS; no Rust-only index.

KD rows: a zero-length value would make the TS loop forever; the host filters values to length over 2, the entry skips zero lengths. Malformed `lens` (negative, past `joined`) are skipped by the same guard in hand and Pruv. The 2^40 catalogue cap is mirrored by `CAP` guards in hand.

## Run
```sh
python3 bench/l3/secretredact/run.py --lair-copy bench/l3/secretredact/.lair-copy [--perf --rounds 3]
```
Seed 2026 gives 2,083 rows (R redact 1,649, W network composition 408, K keep 14, V 4, N 8). All rows match on hand and Pruv, rs/rust and rs/llvm (home PC Linux), 6/6 runtime mutants killed (keep over 2, merge `>=`, end max, last byte, first length, verdict order).
