# LMAP-N: remote reach and request kinds

Lair source (read only): `/Users/spica4345/Projects/lair` at commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (pin `dc75b4738`).

## Pieces

| Lair file | function | port |
|---|---|---|
| src/desktop/remote-guest.ts | `transientHttpStatus` | `transient_http_status(i64) -> bool` |
| src/remote/reachable.ts | `usable` | `usable(PerTunnel, PerTunnel, Tunnel) -> bool` (`Record<Tunnel, boolean>` as a scalar record of two bools) |
| src/web/bridge-prepared.ts | `preparedKind` | `prepared_kind(&str) -> PreparedKind` |
| src/host/request-gate.ts | `classifyAppRequestKind` (+ `VIEW_KINDS`, `READ_MARK_KINDS` from src/shared/request-policy.ts) | `classify_app_request_kind(&str) -> Group`, local `[str; 70]` / `[str; 2]` arrays with a byte-loop compare (LMAP-G `secure_key` form) |

Files: `hand/reach.rs` (hand Rust, written first), `root.pruv` + `pruv.json` (Pruv port), `judge.mjs` (Node judge on the TS cut verbatim), `harness.rs`, `run.py`.

## How to run

```
python3 bench/l3/reach/run.py --only cases      # table check + judge over generated cases, rs/rust and rs/llvm
python3 bench/l3/reach/run.py --only mutants
python3 bench/l3/reach/run.py --only perf --rounds 21
```

`run.py` reads the five Lair files with `git show dc75b4738:<path>`. On a lane without the Lair repo pass `--lair-copy DIR` (a folder holding the same five files at that commit). The judge imports `work/lair/slices.ts`: request-policy.ts as written plus the four functions and the two Set lines cut verbatim (the rest of those files pulls Electron, i18n and DOM storage). Node 26 strips the types.

## Contracts

- `same`: exact (`result == (len(a) == len(b) && all bytes equal)`).
- `transient_http_status`, `usable`: exact.
- `prepared_kind`: exact byte pins for `Waiting` ("prepared") and `Sent` (the seven names); everything else is `Unclear`.
- `view_kind` / `read_mark_kind`: only `!result || len(kind) > 0` (LG-2, no exact per-name contract over a table). The tables are held by run.py's table check (port count, names and order against the TS `VIEW_KINDS` / `READ_MARK_KINDS`, both hand and Pruv), the judge and the mutants.
- `classify_app_request_kind`: `result != PcLook`, `len(kind) > 0 || result == Change`.

## Intent / bug / accident

- Intent: all four functions as written. No bugs found, so no known differences.
- Accident (chosen, not ported): TS `transientHttpStatus` takes any number (520.5 is true for 520..524 range checks); the port takes `i64` because an HTTP status is an integer. Cases use integers only.
- Host side: ill-formed UTF-16 (a lone surrogate) cannot reach a `&str` entry.
- Accident (kept): TS `preparedKind` / `classifyAppRequestKind` take any string; the port does too (empty string, `__proto__`, `constructor` are in the cases and match).
- Shape note: `Group` keeps `PcLook` though `classifyAppRequestKind` never returns it (same as the TS union).

## Results (2026-12-10, Mac)

- Table check: view 70/70, read-mark 2/2, same names and order as TS (309 policy kinds), hand and Pruv. The 11 view kinds new since pin `657ef63e` are the only output change.
- Cases: 12294 (T 4107, U 32 all inputs, P 3277, K 4878 incl. all 309 kinds), of which 986 are fixed: control characters U+0000–U+001F, `"`, `\`, U+2028, U+2029, U+FEFF before and after every new view kind, `prepared` and `accepted`; the empty text; the two removed kinds and their near misses. rs/rust 0 and rs/llvm 0 unexplained differences.
- Mutants 16/16 killed: 7 rejected by the checker (transient_530, transient_525, usable_ignore_failed, usable_swap, prepared_held_unclear, prepared_default_sent by ensures; same_len_skip by invariant_entry), 8 detected by the cases (view_name_typo, view_skip_first, view_drop_last, read_mark_as_view, read_mark_one_name, read_mark_before_view, view_drop_new_kind, local_log_as_read_mark), 1 by the table check (view_new_kind_order).

## Structure vs hand

| piece | hand | Pruv | diff |
|---|---|---|---|
| same | byte while loop | byte while loop | 0 |
| transient_http_status | one bool expression | one bool expression | 0 |
| Tunnel / PerTunnel | enum + Copy struct of two bools | enum + Copy struct of two bools | 0 |
| usable | match on tunnel, by value | match on tunnel, by value | 0 |
| prepared_kind | `same` chain, 3 returns | `same` chain, 3 returns | 0 |
| view_kind / read_mark_kind | local array + while loop | local array + while loop | 0 |
| classify_app_request_kind | view, read-mark, else change | same | 0 |

Test encodings (case lines as numbers) live in `harness.rs` only. Codegen-only differences (not structure): pub str functions get the `__pruv_body` wrapper and `pruv_len_slow` guard. Hand uses a `same` chain instead of `match` on strings to keep the same shape (LG-6 note). LG-5: tables are local arrays, not module consts.

## Perf smoke (2026-12-10, PC Linux, tree `e218cb70` plus this change, 15 rounds, load 0.2–0.4)

Ratio = Pruv / hand time. 0 allocations and equal peak heap in every cell.

| cell | rs/rust | rs/llvm |
|---|---|---|
| kind M (n=1e4) | 0.973 | 0.935 |
| prepared M | 0.766 | 0.793 |
| reach M | 0.883 | 0.294 |
| kind L (n=1e6) | 0.980 | 0.934 |
| prepared L | 0.931 | 0.917 |
| reach L | 0.995 | 0.221 |

Max RSS is equal except `rs/rust` kind M (1.0004) and kind L (1.003).

## History: perf at pin `657ef63e` (2026-12-04, Mac, loaded; with the integer test wrappers)

| cell | rs/rust | rs/llvm |
|---|---|---|
| kind M (n=1e4) | 0.987 | 1.080 |
| prepared M | 0.739 | 1.050 |
| reach M | 0.996 | 0.684 |
| kind L (n=1e6) | 1.001 | 0.995 |
| prepared L | 1.007 | 1.016 |
| reach L | 0.999 | 1.459 |

The rs/llvm reach L cell (1.46) is LG-4: `transient_http_status` and `usable_test` are tiny functions in the Pruv object called from the harness object, and the llvm back end has no cross-object inlining, so each call stays a call while hand inlines. Measured and noted, not worked around. The other cells are within noise of hand.
