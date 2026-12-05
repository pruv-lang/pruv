# LMAP-FK: turn / record / snapshot diff against the client's known sigs (Lair turn-diff.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**d4ba65e3**, on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair d4ba65e3 | port | entry |
|---|---|---|
| shared/turn-diff.ts l7, l9, l11, l17, l39, l41 | constants as fns | `turn_diff_known_max` 1000, `turn_diff_text_max` 128, `turn_diff_sig_length` 22, `record_diff_known_max` 5000, `snapshot_known_sessions_max` 5000, `snapshot_known_text_max` 64 |
| shared l36 `SNAPSHOT_DIFF_FIELDS` | field count; the host passes the fields in that order (0 engines, 1 engine, 2 worktrees) | `snapshot_diff_field_count() -> i64` |
| backend l15-30 `checkedKnown`, l52-64 one `checkedRecords` column | count cap, value kinds, UTF-16 unit caps | `known_ok(kinds: Vec<i64>, keys: Vec<String>, values: Vec<String>, max_count, max_text) -> bool` |
| l36-50 `diffSessionState` | local map, indexes of the turns sent | `diff_sent(ids, sigs, known_keys, known_values) -> Vec<i64>` |
| l67-81 `diffRecordArray` | status head: `[0]` = null (whole array), `[1, sent..]` | `record_diff(id_is_text: Vec<bool>, ids, sigs, known_keys, known_values) -> Vec<i64>` |
| l87-100 `diffSessionRecords` | host composition of `known_ok` + `record_diff` per column | (host) |
| l103-112 `applyKnownDiff`, the turns / records part of `diffSnapshot` (l189-199) | plan code 0 unchanged, 1 turn diff, 2 turn + record diff | `apply_plan(known_given, has_session, records_given) -> i64` |
| l122-124 `isSignatureText` | | `sig_text_ok(is_text: bool, s: str) -> bool` |
| l127-157 `checkedSnapshotKnown` | kind codes (0 absent, 1 array / text / plain object, 2 other); false = the empty known | `snapshot_known_ok(sessions_kind, session_kinds, sessions, order_kind, order, fields_kind, field_kinds, fields) -> bool` |
| l170-180 the sessions loop of `diffSnapshot` | local set, indexes sent | `snapshot_sent(sigs, have) -> Vec<i64>` |
| l184-188 the omitted fields | | `fields_omitted(present: Vec<bool>, sigs, known_present: Vec<bool>, known) -> Vec<i64>` |
| l200 `sessionOrder` sent | | `order_sent(known_given, known: str, sig: str) -> bool` |

Private helpers (same in hand): `units_over` (UTF-16 units counted from UTF-8 bytes), `own` (owned copy of a borrowed
text; hand keeps it for the structure, the hand tables borrow).

Not ported (host): `turnSignature` (sha1 / base64url: the host gives one sig per item and the order sig), the `SigFn`
cache and `try / finally` `finish`, `Object.getPrototypeOf` / `typeof` / `Array.isArray` checks (as kind codes),
the spreads, `Object.fromEntries`, `delete out[name]` and the result objects (index columns, assembled by the host).
harness.rs carries these host halves (`checked!`, `column!`, `dpart!`, `dcase!`, `scase!`) so the cases compare the
whole result of `applyKnownDiff` and `diffSnapshot` (turns sent, record columns kept / diffed with the elements sent,
sessions sent, omitted fields, `sessionOrder` sent).

Files: `hand/turndiff.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## How to run

```
python3 bench/l3/turndiff/run.py                      # structure, cases, mutants, perf
python3 bench/l3/turndiff/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/turndiff/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show d4ba65e3:<file>`), or `--lair-copy DIR` holding
`src/backend/turn-diff.ts` and `src/shared/turn-diff.ts`. The ranges (backend l9-202, shared l7, l9, l11, l17, l36,
l39, l41; 201 lines) are asserted by line number, first line and sha256 before `lair.ts` is written. The imports
(backend l1-7) are replaced by a stub: `type X = any` for the imported types and a fake `createHash` whose digest is
the item's `sig` field (the order sig: `O` + ids joined by `/`), so the judge sees the decision, not sha1. Perf runs on
the Mac.

## Design

- Unit choice: `key.length > 128` / `value.length <= 64` count UTF-16 units. `units_over` counts them from the UTF-8
  bytes once (a non-continuation byte is one unit, a 4-byte lead one more) with a fast path when the byte length is at
  most the cap. Lone surrogates cannot reach a `str` and are not generated. The cases put texts of exactly the cap and
  the cap + 1 in ASCII, Korean, emoji (2 units), a trailing emoji and `ÿ` (C3 BF, the last continuation byte).
- Tables: a local `HashMap<String, String>` (hand `HashMap<&str, &str>`) and `HashSet<String>` (hand `HashSet<&str>`);
  Pruv's map / set take owned keys and a `Vec<String>` element is only a borrowed `str` argument, so the port copies
  through `own` (LMAPDO-G1, LMAPEX-P1; perf below).
- `diff_sent` / `record_diff` do not recheck the table: the host passes the empty table when `known_ok` is false.
- Old contract workarounds (LG-CONTRACT-F not on this base): `Vec<i64>` / `Vec<bool>` reads use `vec_get` (LMAPEI-C1 /
  C2); the "empty known => every index sent" ensures of `diff_sent`, `record_diff` and `snapshot_sent` are not provable
  on an empty map / set here (LMAPDK-C1 / LMAPEI-C3), so they are pinned by the cases and the mutants
  `diff_sig_ignored`, `record_none_kept`, `snapshot_sent_inverted`.

## Contracts

- Constants: exact values. `apply_plan`: 0 iff no known or no session, 1 iff that and no records, else 2 (exact).
- `units_over`: false when the byte length is at most the cap; true implies it is over. `known_ok`: false when over
  the count cap; true implies every kind is 0; an empty table passes.
- `diff_sent` / `snapshot_sent`: at most len(ids) indexes, in range, strictly increasing. `record_diff`: head 0 iff an
  id is not a text (then length 1), else head 1 and at most len(ids) indexes, in range, increasing.
- `sig_text_ok`: false when not a text, true for a text of at most 64 bytes. `snapshot_known_ok`: false for any kind 2
  part or over 5,000 sessions; true implies text session entries and no kind 2 field; true for an all-absent known.
- `fields_omitted`: increasing field numbers, each present on both sides. `order_sent`: true when not given or the
  lengths differ.

## Intent / bug / accident

| behaviour | class | port |
|---|---|---|
| a known / records table that breaks a cap or has a non-text value is ignored (everything sent) | intent | same |
| `null` known means no known (state as is); `null` records means an empty records known (both arrays kept whole) | intent | same |
| a record array with an element whose `id` is not a text is sent whole (no order / sigs) | intent | same |
| a snapshot known that breaks any check becomes the empty known (sessions, fields, order, turns, records all sent) | intent | same |
| `checkedKnown`'s `table[key] = value` with key `__proto__` sets the prototype instead of an entry, so a turn with id `__proto__` is always sent (records use `Object.fromEntries`, not affected) | accident, not kept (KD-1) | compared like any key |

## Known differences

| id | TS | port / spec | judge |
|---|---|---|---|
| KD-1 | turn id `__proto__` always sent (prototype set, not an entry) | sent only when its sig differs | `ts|spec`: the spec column reruns each case with `__proto__` written `__proto_x` |

## Results (2026-12-05)

PC Linux lane (linuxrun.sh) and Mac, default `--random 3000`: 6,404 cases (K 1 / D 3,224 / S 3,179), 44 where the spec
column differs from the TS (KD-1), rs/rust 0 and rs/llvm 0 unexplained differences (hand and Pruv).
Mutants 23 / 23 killed: 10 detected by the cases, 13 rejected by the verifier (ensures 10, invariant_preserved 3).
Structure: 18 fns, same names in the same order.

Perf (smoke, loaded; Mac, load average 40, 11 rounds, median, Pruv / hand):

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand, rs/rust) |
|---|---|---|---|
| diff_sent L (100,000 turns vs 100,000 known) | 2.497 | 1.712 | 200,031 / 31 |
| known_ok L (1,000 entries x 1,000 calls) | 1.143 | 0.722 | 0 / 0 |
| snapshot_sent M (5,000 sessions x 200 calls) | 1.495 | 1.534 | 1,004,600 / 4,600 |

diff_sent and snapshot_sent: the `own` copies of every known key and value / every known sig before the map / set
insert (owned-key tables, GAPS LMAPDO-G1 / LMAPEX-P1), both back ends. known_ok rs/rust: smoke only, owed to REMEAS-n.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | diff cell=L | 2.302 (2.237-2.322) | over hand in every run |
| rs/rust | knownok cell=L | 1.000 (0.948-1.011) | noise band (under median) |
| rs/rust | snap cell=M | 1.968 (1.741-1.994) | over hand in every run |
| rs/llvm | diff cell=L | 3.127 (2.930-3.257) | over hand in every run |
| rs/llvm | knownok cell=L | 0.998 (0.995-1.033) | noise band (under median) |
| rs/llvm | snap cell=M | 3.193 (3.170-3.198) | over hand in every run |
