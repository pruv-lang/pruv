# memnorm (LMAP-EJ)

Port of the decision half of Lair `src/backend/common-memory-store.ts` at commit **654d6c67**
(`/Users/spica4345/Projects/lair`): the shape checks of a stored turn's memory fields and the pure verdicts inside the
store class. SQL, transactions, `Date` and the record edits stay on the host.

| Pieces | TS (line) | Pruv (`root.pruv`) and hand Rust (`hand/memnorm.rs`), same shape |
|---|---|---|
| limits | `COMMON_MEMORY_LIMITS` (shared) | `item_limit() 500`, `scope_limit() 2000`, `items_cap() 4000`, `candidates_cap() 3` |
| text | `normalizeMemoryText` (shared/common-memory.ts) | copied unchanged from bench/l3/memtext (LMAP-R) with its private fns |
| ID_TEXT, VERSION, SCOPES | 29-31 | `id_byte` + `id_text_ok`, `hex_byte` + `version_ok`, `scope_code` (0 / 1 global / 2 project / 3 session) |
| normalizeTurnMemory | 430 | `turn_memory_code(state, reason, version, chars, chars_ok)` (state + 4 reason + 16 version + 32 chars), `memory_item_ok`, `pick_items -> Vec<i64>` (kept indices, stops at 4000) |
| normalizeMemoryCandidates | 446 | `key_ok`, `code_points`, `key_copy`, `pick_candidates -> Vec<i64>` (kept indices, local `HashSet<String>`, stops at 3), `candidate_code(scope, rule, expiry)` (scope + 4 kept-rule), `sensitive_ok` (UTF-16 units from UTF-8 bytes) |
| normalizeTurnMemoryFields | 474 | `memory_fields_code` (per field 0 keep / 1 replace / 2 delete: m + 3a + 9c) |
| overLimit | 164 | `over_limit_code(chars, used, counted)` (0 / 1 item / 2 scope) |
| toDecision | 63 | `decision_code(state, how)` (saved 1 + 2 how) |
| undoCandidate | 409 | `undo_code(6 flags)` (0 go on / 1 no-decision / 2 not-undoable / 3 stale) |
| noteCandidateExpiry | 110 | `iso_less` (byte order, LMAPDR-G1), `expiry_slot(ends, key)` (insert index, -1 if present) |

Host prep (judge.mjs does it the host's way): a field that is not a string is passed as `""`; a number field as
`i64` + ok flag (`typeof number && Number.isSafeInteger`); `expiresAt` as 0 absent / 1 parsed / 2 unreadable
(parseExpiry stays host); `rule === true` as 0/1; the ISO key for `expiry_slot` is `new Date(at).toISOString()`.
`memoryChars` of the normalized text is counted in the port (UTF-8 lead bytes = code points), since that text only
exists there. `pick_candidates` checks the seen set last; Lair checks it first, the same result since only kept keys
enter the set. `rules` is in the `pick_candidates` signature but not read (Lair keeps or drops a candidate the same way
with or without `rule`). Step 0 table and deviations from the brief signatures: work/lmapej/NOTES.md.

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/memnorm.rs` | hand Rust, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host prep, expected value per case |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | cases (fixed boundaries + random, judged), mutants, smoke perf |

Run:

```
python3 bench/l3/memnorm/run.py --only cases          # git show 654d6c67 from /Users/spica4345/Projects/lair
python3 bench/l3/memnorm/run.py --only mutants
python3 bench/l3/memnorm/run.py --only perf
python3 bench/l3/memnorm/run.py --only cases --lair-copy DIR   # DIR holds the 3 files at 654d6c67 (Linux lane)
```

The three files: `src/backend/common-memory-store.ts`, `src/shared/common-memory.ts`, `src/backend/expiry.ts`. The
compiler is `$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`.

## Judge

`judge.mjs` cuts 23 pieces (134 lines): `COMMON_MEMORY_LIMITS`, `memoryChars`, `normalizeMemoryText`; from expiry.ts
`WITH_OFFSET`, `LOCAL`, `validParts`, `parseExpiry`, `MIN/MAX_EXPIRY_MS`, `readable`; from the store `ID_TEXT`,
`VERSION`, `SCOPES`, `toDecision`, `limitError`, `limitWire`, the three normalize functions, and the class members
`noteCandidateExpiry`, `candidateEnds`, `overLimit`, `undoCandidate`. run.py checks each is a run of consecutive Lair
lines. The members run in a stand-in class (fake `now`, `usage`, `transaction`, `decision`, `get`, `removeInside`, `db`).
Kept indices: items are matched greedily (kept items keep order); candidates by running the fold on growing prefixes.

Cases (seed 1): 74 fixed (4001 items, duplicate items, 500 / 501 code points, repeated keys, more than 3 kept, rule
with and without expiry, unreadable expiry, `expiresAt: null`, 4-byte sensitive at 40 / 41, overLimit grid, toDecision
grid) + 4000 random over T / M / F / O / D / U / E. Texts avoid Unicode whitespace other than U+2028 / U+2029 (KD-1,
inherited from memtext).

## Behaviour split (intent / bug / accident)

- Intent: drop only the malformed fields, keep the turn; at most 4000 items and 3 candidates; a timed `rule`
  candidate becomes a project candidate; undo only an auto save whose memory rev still matches.
- Accident (kept): a candidate with a malformed `expiresAt` is dropped rather than made permanent (comment says so,
  intent); a rule candidate's own `scope` must still be valid though it is replaced by `project`; the seen check runs
  before the text check, so a dropped candidate does not take its key (same in the port).
- Bug: none found.

## Known differences (KD)

None in the ports. KD-1 (Unicode whitespace in normalizeMemoryText) is memtext's, avoided by the generator.

## Results (2026-12-05)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok |
| cases (4074, Mac and PC Linux lane) | 0 unexplained differences, hand and Pruv | 0 unexplained differences |
| mutants (Mac and PC Linux) | 9/9: key-first-digit-0 323, items-cap-1 4, candidates-cap-4 3, no-seen-check 154, item-limit-501 44, rule-keeps-expiry 56, rev-ge-0 6, expiry-dup-inserts 101 cases; undo-stale-before-current rejected (ensures) | 9/9, same |

Contracts: exact for `id_text_ok`, `version_ok`, `key_ok`, `memory_fields_code`, `over_limit_code`, `undo_code`; ranges
and bit facts for `turn_memory_code`, `scope_code`, `candidate_code`, `decision_code`; kept indices ascending, in range,
`rev_oks == 1 && revs >= 1` (items) and `expiry != 2` (candidates) for the picks. The dedup and the 500 code point
check are carried by the judge and the mutants (LMAPDT-G2: set facts by cases). `sensitive_ok` proves `len <= 40 ==>
true` only: the prover does not know the bytes are UTF-8, so a byte count cannot bound the units by `len`.

## Structure vs hand

| | hand | Pruv |
|---|---|---|
| fns (names, pub) | 35, same list and order | same |
| loops | 13 `while` | same |
| branches | 54 `if` / `else if`, 1 `match` (normalize result) | same |
| sets / vecs | one `HashSet<String>` (owned keys, `key_copy`, LMAPDO-G1), `Vec<i64>` index results | same |

Structure diff = 0 (Rust tail expressions are `return` in Pruv).

## Perf (smoke, loaded; smoke only, counted in REMEAS-n)

Mac, load average ~9 (1 min) / 26 (5 min), median of 9 rounds, n calls per round. `cands` = `pick_candidates` over 6
candidates (kept, repeated key, bad scope, unreadable expiry, rule, ...), `item` = `memory_item_ok`, `version` =
`version_ok`.

| Cell | rs/rust ratio Pruv / hand | rs/llvm ratio | allocs Pruv / hand (rs/llvm) |
|---|---|---|---|
| cands M 1,000 | 1.015 | 0.979 | 14000 / 18000 |
| cands L 100,000 | 1.009 | 0.947 | 1400000 / 1800000 |
| item L 100,000 | 1.039 | 1.005 | 0 / 0 |
| version L 100,000 | 1.011 | 0.974 | 0 / 0 |

All under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.1-9.0 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | cands calls=1000 | 1.000 (0.953-1.691) | noise band (under median) |
| rs/rust | item calls=1000 | 1.058 (1.004-1.078) | over hand in every run |
| rs/rust | version calls=1000 | 0.991 (0.833-1.004) | noise band (under median) |
| rs/rust | cands calls=100000 | 0.976 (0.935-1.046) | noise band (under median) |
| rs/rust | item calls=100000 | 1.024 (1.004-1.041) | over hand in every run |
| rs/rust | version calls=100000 | 0.999 (0.990-1.021) | noise band (under median) |
| rs/llvm | cands calls=1000 | 0.930 (0.754-1.005) | noise band (under median) |
| rs/llvm | item calls=1000 | 1.148 (1.100-1.174) | over hand in every run |
| rs/llvm | version calls=1000 | 1.011 (0.997-1.015) | noise band (over median) |
| rs/llvm | cands calls=100000 | 0.920 (0.879-0.941) | at or under hand |
| rs/llvm | item calls=100000 | 1.141 (0.939-1.159) | noise band (over median) |
| rs/llvm | version calls=100000 | 1.010 (0.854-1.241) | noise band (over median) |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 29.9-38.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | cands calls=1000 | 0.947 (0.905-1.183) | noise band (under median) |
| rs/rust | item calls=1000 | 0.959 (0.795-0.997) | at or under hand |
| rs/rust | version calls=1000 | 0.995 (0.591-1.234) | noise band (under median) |
| rs/rust | cands calls=100000 | 0.883 (0.620-1.302) | noise band (under median) |
| rs/rust | item calls=100000 | 1.009 (0.956-1.115) | noise band (over median) |
| rs/rust | version calls=100000 | 0.748 (0.674-1.733) | noise band (under median) |
| rs/llvm | cands calls=1000 | 0.845 (0.784-0.895) | at or under hand |
| rs/llvm | item calls=1000 | 1.062 (1.003-1.245) | over hand in every run |
| rs/llvm | version calls=1000 | 1.005 (0.961-1.025) | noise band (over median) |
| rs/llvm | cands calls=100000 | 0.802 (0.617-1.786) | noise band (under median) |
| rs/llvm | item calls=100000 | 1.014 (0.514-1.431) | noise band (over median) |
| rs/llvm | version calls=100000 | 0.943 (0.803-1.008) | noise band (under median) |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.0-15.6 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | cands calls=1000 | 0.939 (0.855-0.968) | at or under hand |
| rs/rust | item calls=1000 | 1.012 (0.994-1.078) | noise band (over median) |
| rs/rust | version calls=1000 | 1.011 (1.004-1.027) | over hand in every run |
| rs/rust | cands calls=100000 | 0.921 (0.867-0.947) | at or under hand |
| rs/rust | item calls=100000 | 1.019 (0.924-1.525) | noise band (over median) |
| rs/rust | version calls=100000 | 1.003 (0.983-1.247) | noise band (over median) |
| rs/llvm | cands calls=1000 | 0.913 (0.566-0.930) | at or under hand |
| rs/llvm | item calls=1000 | 1.138 (1.125-1.198) | over hand in every run |
| rs/llvm | version calls=1000 | 1.000 (0.914-1.629) | noise band (under median) |
| rs/llvm | cands calls=100000 | 0.912 (0.849-1.060) | noise band (under median) |
| rs/llvm | item calls=100000 | 1.056 (1.018-1.148) | over hand in every run |
| rs/llvm | version calls=100000 | 1.048 (0.964-1.313) | noise band (over median) |
