# aicomputer (LMAP-EY, re-pinned and re-shaped by LMAP-AAG)

Port of the decision half of Lair `src/desktop/targets/ai-computer-route.ts` at commit **dc75b4738**
(`dc75b47387aa08588e86098859d61bbf3e1d59a4`), plus `AI_SENDER_FIELD` from `src/shared/core-types.ts`. The transport
call and its promise, the computer list read, the error objects, i18n and the message text stay on the host.

| Pieces | TS (line) | Pruv (`root.pruv`) and hand Rust (`hand/aicomputer.rs`), same shape |
|---|---|---|
| NAMES_MAX, clip | 28-29 | `names_max() -> usize`, `clip_name(name) -> String` (one byte walk counting UTF-16 units from UTF-8 lead bytes, `unit_size`; cut + `…` in one owned builder) |
| computerListForAi | 35 | `is_here(id)` (`id == "local"`) |
| computerPageForAi | 46 | `page_extra(here, has_support)`, `page_start(offset: Option<i64>, total) -> usize` (host slices) |
| resolve | 69 | `resolve_pick(computer: Computer, rows: Vec<Row>) -> Pick`: ASCII trim to a `[u8]` sub-view (`is_ws`), fold compare without lowered copies (`fold`, `fold_eq`); `Pick::{Here, Invalid, Ambiguous, NotFound, Row(index)}` |
| call: phase check | 88 | `phase_of(phase) -> Phase` (no connection: `None`, host) |
| call: participant filter | 97 | `sender_keep(keys, participant) -> Vec<usize>` (kept key indices; host: first is a non-null object) |
| call: catch | 102 | `thrown_of(code) -> Thrown`, `not_sent` (NOT_SENT_CODES), `unknown_code` (UNKNOWN_CODES), `failure(phase: Option<Phase>, thrown: Option<Thrown>, mutate) -> Failure` |

Host prep (judge.mjs does it the host's way): the computer argument as `Computer::Absent` (undefined / null) /
`Text` (a string) / `Other`; the offset is `Some` when it is a safe integer number; no connection is phase `None`; no
throw is `None` and a thrown code that is not a string is `Thrown::NotText`. Before sending the host asks
`failure(phase, None, mutate)`, after a throw `failure(Some(Connected), thrown, mutate)`. The numbers on judge case
lines are the harness's packet form of these enums; the ports never see them. Notes: work/lmapey/NOTES.md,
work/lmapaag/NOTES.md.

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/aicomputer.rs` | hand Rust, written first, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host prep, spec and lair answer per case |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | structure check, cases (boundaries + random + fixed, judged), mutants, smoke perf |

Run (the Lair checkout is `$LAIR_REPO`, default `~/Projects/lair`):

```
python3 bench/l3/aicomputer/run.py --only structure
python3 bench/l3/aicomputer/run.py --only cases          # git show dc75b4738
python3 bench/l3/aicomputer/run.py --only mutants
python3 bench/l3/aicomputer/run.py --only perf [--sizes 1000,100000] [--rounds 11]
python3 bench/l3/aicomputer/run.py --only cases --lair-copy DIR   # DIR holds the 2 files at dc75b4738
```

The compiler is `$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`. Both back ends (rs/rust, rs/llvm) run each
time. On rs/llvm the clip result is `PruvText`; the harness reads it as bytes (the `Text` impl run.py puts in for
`@OUTIMPL@`).

## Judge

`judge.mjs` cuts 8 pieces (64 lines): `AI_SENDER_FIELD` (core-types.ts); `NAMES_MAX`, `clip`, `computerListForAi`,
`computerPageForAi`, `UNKNOWN_CODES`, `NOT_SENT_CODES`, `createAiComputerRoute` (route file). run.py holds each
range as line numbers + sha256, checks them, and hands the numbers to the judge. Host stubs: `wire`, `wireKo` and an `AiComputerError` class (its constructor parameter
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
mutate) + 4000 random: C 1032, R 1428, P 603, K 1208. Plus 642 fixed cases (LMAP-AAG): every C0 byte at the start,
middle and end of the query, an id, a name, the phase, the code and a key; empty and one-row lists; a row whose id and
name both match; ids at the 499 / 500 / 501 unit cut; offsets at ±(2^53-1), -1, 0, total±1; no keys and only the
sender key. `Some(i64::MIN)` cannot come from a JS safe integer and is covered by the `page_start` contract only.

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

## Results (2026-12-10, LMAP-AAG, Lair dc75b4738; Mac and PC Linux)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok |
| cases (4913 = 4271 boundary + random + 642 fixed) | 0 unexplained differences, hand and Pruv | 0 unexplained differences |
| mutants | 14/14: 12 detected, 2 rejected by the verifier | 14/14, same counts |

Mutants, cases that differ: clip-at-500 496, clip-keeps-pair-half 96, resolve-no-trim-end 266, resolve-case-sensitive
163, resolve-keeps-local-row 43, resolve-first-of-many 45, resolve-last-of-many 45, page-no-cap 111,
unconfirmed-without-mutate 18, revoked-as-disconnected 271, not-received-sent 14, sender-keeps-all 235;
page-clamp-turned rejected (ensures), sender-drops-first rejected (invariant_preserved).

`offset >= 0` for `offset > 0`, and `>` for `>=` at the clamp, are equivalent mutants and are not in the list.

Contracts: exact for `names_max`, `unit_size`, `page_extra`, `page_start`, `is_ws`, `fold`, `not_sent`,
`unknown_code`, `failure` (every phase / throw / mutate cell); `thrown_of` never gives `NotText`; `resolve_pick` pins
`Absent -> Here`, `Other -> Invalid`, empty query -> `Here` and a `Row` index below `len(rows)`; `clip_name`
`len <= len(name) + 3` and `len == len(name) || len >= 3`; `sender_keep` `len <= len(keys)`, `!participant -> len ==
len(keys)`, indices in range and strictly increasing; `fold_eq` `result -> len(s) == len(q)`. Set facts (which row
matched, the cut position) are carried by the judge and the mutants.

## Structure vs hand

`run.py --only structure`: 6 types (with their variants) and 16 fns in the same order, and per fn the same count of
loops, fresh owned values and pushes; diff 0. Spelling differences the language asks for: `i64()` at `subview`,
`is_char_boundary` and `string_with_capacity`; `u8()` on a `[u8]` element; `let id: ref str = r.id;` before
`str_bytes`; `string_eq` for `==` on text.

## Perf (smoke, 2026-12-10, PC Linux, 11 alternating rounds)

`resolve` = `resolve_pick` over 200 rows (`Vec<Row>`) and 64 queries; `clip` = `clip_name` over 64 texts around the
cap; `failure` = `failure` over 64 (phase, throw, mutate) triples. Ratio = Pruv / hand. Allocations and peak heap are
equal in every cell.

| Cell | rs/rust | rs/llvm | allocs per round | peak bytes |
|---|---|---|---|---|
| resolve 1,000 | 1.179 | 1.062 | 0 | 256 |
| clip 100,000 | 1.031 | 1.386 | 100000 | 1500 |
| failure 100,000 | 1.026 | 1.593 | 0 | 256 |

rs/llvm `failure` (3.04 vs 1.91 ns per call): the generated binding turns the two `Option<enum>` arguments into stack
words, the LLVM entry checks both tags and the result is matched back to the enum, around a body of about 2 ns (read in
the generated code, not isolated by experiment). GAPS LMAPAAG-P1..P6.

Perf history below was measured on 5ee126a9 with the i64-code shape.

## Perf history: 5ee126a9, i64-code shape (Mac smoke)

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

## Perf history: 5ee126a9, i64-code shape (PC Linux, REMEAS-2, K=5)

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
