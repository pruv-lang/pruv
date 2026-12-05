# aicomputer (LMAP-EY)

Port of the decision half of Lair `src/desktop/targets/ai-computer-route.ts` at commit **5ee126a9**
(`/Users/spica4345/Projects/lair`, unchanged at Lair HEAD 67a8cfa4), plus `AI_SENDER_FIELD` from
`src/shared/core-types.ts`. The transport call and its promise, the computer list read, the error objects, i18n and the
message text stay on the host.

| Pieces | TS (line) | Pruv (`root.pruv`) and hand Rust (`hand/aicomputer.rs`), same shape |
|---|---|---|
| NAMES_MAX, clip | 28-29 | `names_max() 500`, `clip_name(name) -> String` (one byte walk counting UTF-16 units from UTF-8 lead bytes, `unit_size`; cut + `…` in one owned builder) |
| computerListForAi | 35 | `is_here(id)` (`id == "local"`) |
| computerPageForAi | 46 | `page_extra(here, has_support)`, `page_window(offset_kind, offset, total)` (host slices) |
| resolve | 69 | `resolve_pick(kind, query, ids, names)`: ASCII trim to a byte range (`is_ws`), fold compare without lowered copies (`fold`, `fold_eq`); -1 local / -2 invalid / -3 ambiguous / -4 not found / index |
| call: phase check | 88 | `phase_code(phase)` (1 connected / 2 version-mismatch / 3 revoked / 4 other; host: no connection 0) |
| call: participant filter | 97 | `sender_keep(keys, participant) -> Vec<i64>` (kept key indices; host: first is a non-null object) |
| call: catch | 102 | `error_code(code)`, `not_sent` (NOT_SENT_CODES), `unknown_code` (UNKNOWN_CODES), `failure_code(phase, code, mutate)`: 0 go / 1 computer-disconnected / 2 computer-version-mismatch / 3 remote-denied / 4 unconfirmed / 5 rejected (strip the code) / 6 rethrow |

Host prep (judge.mjs does it the host's way): the computer argument as kind 0 absent (undefined / null) / 1 a string /
2 anything else; the offset as kind 1 when it is a safe integer number (the value as i64), else 0; no connection is
phase 0; the thrown code as 0 no throw / `error_code` of a string / 8 anything else. Before sending the host asks
`failure_code(phase, 0, mutate)`, after a throw `failure_code(1, code, mutate)`. Step 0 table: work/lmapey/NOTES.md.

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/aicomputer.rs` | hand Rust, written first, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host prep, spec and lair answer per case |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | cases (fixed boundaries + random, judged), mutants, smoke perf |

Run:

```
python3 bench/l3/aicomputer/run.py --only cases          # git show 5ee126a9 from /Users/spica4345/Projects/lair
python3 bench/l3/aicomputer/run.py --only mutants
python3 bench/l3/aicomputer/run.py --only perf [--sizes 1000,100000] [--rounds 9]
python3 bench/l3/aicomputer/run.py --only cases --lair-copy DIR   # DIR holds the 2 files at 5ee126a9 (lanes without the Lair repo)
```

The compiler is `$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`. Both back ends (rs/rust, rs/llvm) run each
time. On rs/llvm the clip result is `PruvOwned<u8>` and the index list `PruvOwned<i64>`; the harness reads both through
`as_slice()` (the `Text` impl run.py puts in for `@OUTIMPL@`).

## Judge

`judge.mjs` cuts 8 pieces (64 lines): `AI_SENDER_FIELD` (core-types.ts); `NAMES_MAX`, `clip`, `computerListForAi`,
`computerPageForAi`, `UNKNOWN_CODES`, `NOT_SENT_CODES`, `createAiComputerRoute` (route file). run.py checks each is a
run of consecutive Lair lines. Host stubs: `wire`, `wireKo` and an `AiComputerError` class (its constructor parameter
property cannot be type-stripped). The pieces load three times:

- lair: the lines as they are;
- spec: `trim()` -> ASCII trim (1 site), `toLowerCase()` -> ASCII lower (3 sites), the clip slice drops a lone high
  surrogate at its end (1 site); the swap counts are asserted;
- trim: only the trim swap, to tell KD-2 from KD-3.

Each case prints `spec \t lair \t KD tag \t harness line`; the ports must equal spec, and run.py fails on any
`UNKNOWN` tag (spec != lair that no KD explains). `computerPageForAi` is checked per row of the whole list (here flag,
extras flag) plus the kept tail; `support()` is answered in list order over the rows that are not here. `call` checks
the sent first argument key by key (kept indices strictly increasing, values unchanged, the rest of `args` untouched).

Cases (seed 1): 271 fixed (clip at 499 / 500 / 501 units with ASCII, Hangul, emoji across the cut; resolve with
absent / null / number / object / blank / `local` in any case / U+00A0 / non-ASCII letters / a `local` row / a row
named `local`; page offsets undefined, null, 0..5, -1, 1.5, 2^53, 2^53-1, '1', true, -0; every phase × every throw ×
mutate) + 4000 random: C 1032, R 1428, P 603, K 1208.

## Behaviour split (intent / bug / accident)

- Intent: names longer than 500 UTF-16 units are cut to 499 + `…`; this computer is `local` or an empty / `local`
  query, and its row never matches by name; a query matches targetId or name case-insensitively after trimming;
  2+ matches are ambiguous; the page offset is clamped to the list; a participant connection never forwards
  `aiSender`; transport failures map to stable app codes, and unknown/timeout become `unconfirmed` only for mutating
  calls.
- Bug (ported fixed, KD rows): the clip slice can split a surrogate pair (KD-1); `trim()` and `toLowerCase()` are
  Unicode-wide while the port is ASCII (KD-2, KD-3) — the ASCII form is the spec (byte-range port, no lowered copies).
- Accident (kept, host side): `AI_SENDER_FIELD in first` follows the prototype while `Object.entries` drops inherited
  and symbol keys (the port only sees own string keys, as entries does); an array as the first argument is an object
  and is rebuilt as a plain object when it holds `aiSender`; a `rejected` error loses only its code.

## Known differences (KD)

| KD | Where | Lair | Port (spec) | Cases |
|---|---|---|---|---|
| KD-1 | clip | `slice(0, 499)` may end on a lone high surrogate (U+FFFD when encoded) | the whole pair is dropped | 96 |
| KD-2 | resolve | `trim()` also strips Unicode spaces (U+00A0, U+3000, ...) | ASCII TAB..CR and SPACE only | 498 |
| KD-3 | resolve | `toLowerCase()` folds non-ASCII letters (É, ...) | ASCII A-Z only | 12 |

## Results (2026-12-05, Mac)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok |
| cases (4271) | 0 unexplained differences, hand and Pruv | 0 unexplained differences |
| mutants | 10/10: clip-at-500 494, clip-keeps-pair-half 96, resolve-no-trim-end 253, resolve-case-sensitive 159, resolve-keeps-local-row 40, resolve-first-of-many 42, page-no-cap 105, unconfirmed-without-mutate 18, not-received-sent 14, sender-keeps-all 90 cases | 10/10, same counts |

`offset >= 0` for `offset > 0` is an equivalent mutant (from 0 either way) and is not in the list.

Contracts: exact for `names_max`, `unit_size`, `page_extra`, `page_window`, `is_ws`, `fold`, `not_sent`,
`unknown_code`, `failure_code` (every phase / code / mutate cell); `phase_code` 1..4, `error_code` 1..7;
`resolve_pick` pins `kind 0 -> -1`, `kind 2 -> -2`, empty query -> -1 and `-4 <= result < len(ids)`; `clip_name`
`len <= len(name) + 3` and `len == len(name) || len >= 3`; `sender_keep` `len <= len(keys)`, `!participant -> len ==
len(keys)`, indices in range and strictly increasing; `fold_eq` `result -> len(s) == b - a`. An always-empty or
always-error body fails them (`sender_keep` empty fails `!participant`, `resolve_pick` always -4 fails `kind 0`,
`clip_name` empty fails the length pair, `failure_code` constant fails the table). Set facts (which row matched,
the cut position) are carried by the judge and the mutants.

## Structure vs hand

| | hand | Pruv |
|---|---|---|
| fns (names, pub) | 16, same list and order | same |
| loops | 6 `while` | same |
| branches | same `if` / `else if` chains (32 lines with `if`) | same |
| vecs | `Vec<String>` per field in, `Vec<i64>` index result (`Vec::new`) | same (`vec_new`) |

Structure diff = 0 (Rust tail and `if` expressions are `return` / `let mut` + `if` in Pruv).

## Perf (smoke, loaded)

Mac, load average 22-55, median of 9 rounds, n calls per round. `resolve` = `resolve_pick` over 200 computers and 64
queries (one hit, two hits, none, `local`, blank); `clip` = `clip_name` over 64 texts around the cap (ASCII, Hangul,
emoji, long name lists); `failure` = `failure_code` over 64 code triples.

| Cell | rs/rust ratio Pruv / hand | rs/llvm ratio | allocs Pruv / hand |
|---|---|---|---|
| resolve M 1,000 | 0.960 | 0.932 | 0 / 0 |
| clip L 100,000 | 1.425 | **1.921** | 100000 / 100000 |
| failure L 100,000 | 1.023 | 1.013 | 0 / 0 |

A rerun of clip L gave 1.440 / 1.910. rs/llvm clip is >= 1.5x: GAPS row in work/lmapey/NOTES.md (same allocations, so
the cost is in the byte walk and the builder, not in allocation). The other cells: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | resolve calls=1000 | 0.856 (0.607-1.466) | noise band (under median) |
| rs/rust | clip calls=100000 | 0.999 (0.973-1.077) | noise band (under median) |
| rs/rust | failure calls=100000 | 1.082 (1.053-1.100) | over hand in every run |
| rs/llvm | resolve calls=1000 | 1.076 (0.930-1.583) | noise band (over median) |
| rs/llvm | clip calls=100000 | 1.313 (1.293-1.343) | over hand in every run |
| rs/llvm | failure calls=100000 | 0.929 (0.894-0.959) | at or under hand |
