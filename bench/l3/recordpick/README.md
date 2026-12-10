# LMAP-DQ / LMAP-ZC / LMAP-AAA — session view record pick (Lair `session-record-view.ts`)

Lair commit `dc75b4738` (LMAP-ZC; first ported at `74dc1179`, where every judged block sat one line higher with the same
text, so the output is unchanged).

| Piece | Lair file:line | Here |
|---|---|---|
| `timeOf` | `src/backend/session-record-view.ts:16` | `pub fn time_of(at: Option<String>) -> Option<i64>` (`ms_from_iso` of `bench/l3/lib/isotime.pruv`, LG-TIME-F) |
| `pickDelegations` | `src/backend/session-record-view.ts:23` | `pub fn pick_delegations(shown_turn_ids, all_turn_ids, range: Option<Span>, items: Vec<Deleg>, queue_delivery, shown_ptrs, turn_ptrs: Vec<Vec<String>>) -> Vec<usize>` (builds the `pointed` set, TS lines 25-31) |
| `pickCompactions` | `src/backend/session-record-view.ts:51` | `pub fn pick_compactions(shown_turn_ids, all_turn_ids, range: Option<Span>, items: Vec<Comp>) -> Vec<usize>` |
| `readRecordScope` (anchor check) | `src/backend/session-record-view.ts:72` | `pub fn anchor_ok(a: str, b: str) -> bool` + `fn anchor_item_ok`, `fn utf16_len -> usize` |
| `pickRecords` (anchor lookup, `from <= to`, shown + range) | `src/backend/session-record-view.ts:86` | `pub fn anchor_range(all_turn_ids, a, b) -> Option<Span>` + `fn find_index -> Option<usize>`; the range is the `range` param of both picks |
| `RECORD_VIEW_RECENT_RESULTS` | `src/shared/turn-diff.ts:31` | `pub fn recent_results() -> usize` (3) |
| `RESULT_AREA_MODES` | `src/shared/turn-diff.ts:33` | `pub fn recent_mode(m: Mode) -> bool` (research, generate, check) |

Types: `enum Status { Running, Completed, Other }`, `enum Mode { Research, Generate, Check, Other }`,
`enum CompKind { Summary, Other }` (the host maps any status / mode / kind text outside these to `Other`),
`struct Span { from: usize, to: usize }`, and the records `Deleg` and `Comp`.

Not ported: `slimDelegations`, `slimCompactions`, `recordsOfTurns` (copies / deletes / text slicing on host records), the
`hasPendingApproval` callback (the host passes its answer per delegation), the join of a turn's pointer ids into one row
(its `delivery.delegationIds` then each steer's `delivery`: three levels of `Vec` are refused, R-6e-6, and the hand takes
the same rows), the `unknown` shape checks of
`readRecordScope` and the `{ delegations, compactions, counts }` record (the host builds it from the index lists; counts
are their lengths).

Files: `hand/recordpick.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied unchanged from
`bench/l3/isotime/hand/isotime.rs`), `root.pruv` (the port, same structure; `mod isotime` from `../lib`), `harness.rs`
(cases + perf), `judge.mjs` (Node judge on the pinned Lair lines), `run.py` (runner), `pruv.json`.

## Entries

The picks take one record per delegation / compaction in the session's order and return their indices, increasing.

- `range`: `anchor_range(all_turn_ids, a, b)` = `Some(Span)` of the first index of each id (`findIndex`), `None` when an
  id is missing or `from > to`; the host passes `None` when there is no anchor. The picks add `all_turn_ids[from..=to]`
  to the visible set from the borrowed list (no concatenated `[...shown, ...slice]`).
- Pointer rows (`Vec<Vec<String>>` read params, LG7-8 5d5c5573): `queue_delivery[q]` is queue entry q's `delivery`
  (empty when absent); `shown_ptrs[k]` is the pointer row of shown turn k (`len == len(shown_turn_ids)`);
  `turn_ptrs[t]` is the row of turn t of `all_turn_ids` (`len == len(all_turn_ids)`), read only for t in `range`.
- `Deleg`: `turn_id`, `id`, `direct` (`origin === 'direct'`), `status`, `mode`, `completed_ms`
  (= `time_of(completedAt)`), `has_result` (`result !== undefined || archived?.result`), `undelivered`
  (`!deliveredTurnId`), `correction_pending` (`Boolean(correctedAt) && !correctionDeliveredTurnId`), `apply_scheduled`
  (`mainApply?.state === 'scheduled'`), `pending_approval` (the host's `hasPendingApproval(id)`).
- `Comp`: `after_turn_id: Option<String>`, `covers_turn_id: Option<String>`, `status`, `kind`, `restart` (truthy),
  `completed_ms`.
- `anchor_ok(a, b)`: true when both are non-empty and at most 200 UTF-16 units (counted from UTF-8 bytes: one unit per
  non-continuation byte, two for a 4-byte lead).

Local sets / maps: `visible`, `pointed` are `HashSet<String>` (LG-SET-1), `position` is a `HashMap<String, i64>` read
by `map_get` only, keys owned copies (`own()` = hand's `to_owned()`). The 3 recent results are three `Option<usize>`
slots (with their times) filled in one walk (strict `>` = the stable sort's tie order), and a delegation is kept when its
id equals one of theirs (the TS `recent` is a Set of ids, so a duplicate id is kept too).

Pruv alone puts each `pointed` insert under `if len(pointed) < 1099511627776`: the rows of an entry param carry no
length fact for the verifier (GAPS LMAPPLAN163-G1). No host input reaches the bound.

One type differs from the hand: the position map's value and `restart_at` are `i64` (hand `usize`), because a `usize`
map value is refused (`type/small_int_unsupported`, P11; GAPS LMAPZC-G1).

Contracts: results increasing, in range, at most n; every direct / running / undelivered / correction / apply / pending
delegation is in the result; for compactions the last index is always in a non-empty result and every running or
after-less one is in it (an always-empty result fails all of these). `time_of` pins missing -> `None`; `anchor_ok` pins
empty -> false and short (<= 100 bytes) -> true; `anchor_range` pins `from <= to < len` and `None` for no turns. The
picks require lengths under 1,000,000,000 and a `range` inside `all_turn_ids` (`pick_delegations` also one pointer row
per shown turn and per turn); `utf16_len` and the anchor check require
texts under 10^12 bytes.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse` accepts non-ISO texts (`Jan 1 2026`, RFC 2822, `2026-01-01 00:00:02Z`, `+002026-…`, one-digit fractions, no seconds) | only the ISO forms `toISOString` writes (+ date-only / offset forms): `ms_from_iso`; spec judge `isoParse` = the isotime regex gate before `Date.parse` | intent (stored stamps are `toISOString`) |
| KD-2 | `item.completedAt &&` truthiness: a present but unparseable stamp counts as present — it can take a top-3 recent slot at -Infinity, and in `pickCompactions` the first such record becomes `latest` when no stamp parses | the host passes only `completed_ms`; unparseable = missing = `None` (`timeOf(..) !== -Infinity` in the spec judge) | accident |

`spec_1.ts` is the Lair copy with KD-1, `spec.ts` with KD-1 and KD-2; run.py counts the cases where `ts != spec_1`
(KD-1) and `spec_1 != spec` (KD-2) and compares both lanes against `spec`. Input domain: no lone surrogates (UTF-8
strings); `shown` is a subset of `allTurns` (given as indices).

## How to run

```
python3 bench/l3/recordpick/run.py                    # cases, mutants, structure, perf
python3 bench/l3/recordpick/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/recordpick/run.py --lair-copy DIR    # DIR/src/backend/session-record-view.ts, DIR/src/shared/turn-diff.ts
```

The Lair lines are read with `git -C $LAIR_REPO show dc75b4738:<path>` (default `~/Projects/lair`) or from `--lair-copy`.
`run.py` keeps no Lair text: `RANGES` names each judged line range by file, line numbers and sha256, asserts it, and
writes `work/lair/record.ts` from those lines plus an export of `timeOf`. `spec_1.ts` and `spec.ts` are that copy with
the KD patches (short (old, new) replacements asserted once each: they are the spec, not a copy of the source).
`judge.mjs` runs with `TZ=UTC` and every case line is compared on rs/rust and rs/llvm. The compiler is `PRUVC_RS` or the
repo `pruvc-rs/target/release/pruvc`; `--lib ../lib` for `isotime`. PC Linux:
`bash work/gate/linuxrun.sh -C <worktree> -- '<cmd>'`.

## Results at `dc75b4738` (LMAP-AAA; 2026-12-10, main 5d150359 + LMAP-ZZ + LMAP-AAA)

- Cases (Mac): 4,976 (4,558 generated + 359 fixed + 59 fixed pointer-row cases; 460 `T`, 316 `A`, 4,200 `R`),
  0 unexplained differences on rs/rust and rs/llvm; judged by spec: KD-1 43 T + 27 R, KD-2 190 R.
- Mutants (Mac, rs/rust): 26, all killed (18 by cases, 8 rejected by the verifier: `mode_check`, `anchor_rev`,
  `time_missing`, `other_mode_recent`, `ties_later` ensures; `no_last`, `no_after_dropped`, `pending_off` invariant).
- Structure vs hand: 0 (same types and 12 fns in the same order; same loops, set / map inserts, output pushes). The three
  bound guards on the `pointed` inserts are the one listed difference.

Perf, smoke (PC Linux, 11 rounds, median ns; ratio Pruv / hand; allocs and peak heap bytes Pruv / hand):

| back end | cell | time | allocs | peak heap | max RSS |
|---|---|---|---|---|---|
| rs/rust | `pick_compactions` M 1,000 | 1.006 | 320 / 320 | 36,892 / 36,892 | 1.000 |
| rs/rust | `pick_delegations` M 1,000 | 1.072 | 122 / 122 | 11,072 / 11,072 | 1.000 |
| rs/rust | `pick_compactions` L 100,000 | 1.067 | 25,080 / 25,080 | 2,141,596 / 2,141,596 | 1.000 |
| rs/rust | `pick_delegations` L 100,000 | 1.103 | 5,027 / 5,027 | 517,396 / 517,396 | 1.000 |
| rs/llvm | `pick_compactions` M 1,000 | 0.922 | 322 / 320 | 181,468 / 36,892 | 1.000 |
| rs/llvm | `pick_delegations` M 1,000 | 1.075 | 125 / 122 | 121,088 / 11,072 | 1.000 |
| rs/llvm | `pick_compactions` L 100,000 | 0.986 | 25,082 / 25,080 | 14,856,220 / 2,141,596 | 1.026 |
| rs/llvm | `pick_delegations` L 100,000 | 1.349 | 5,031 / 5,027 | 11,379,404 / 517,396 | 1.000 |

Cells over 1.0x are GAPS rows LMAPAAA-P1..P8. The rs/llvm peak heap comes from the generated bindings: one `Vec` of
record views for `items` on every call, and for each pointer param over 32 rows one block of row headers, 24 B per row
(LMAPLG78-G2).

## History: results at `74dc1179` (per-field lists; 2026-12-05, Mac, PC lane busy)

- Cases: 4,558 (348 `T`, 196 `A`, 4,014 `R` incl. edge records), 0 unexplained differences on rs/rust and rs/llvm;
  KD-1 42 T + 27 R cases, KD-2 79 R cases.
- Mutants: 18, all killed (14 by cases, 4 rejected by the verifier: `pending_off`, `no_last` invariant; `anchor_rev`,
  `time_present` ensures).
- Structure vs hand: 0 (same fns in the same order; per pick the same loops, set / map inserts, output pushes).
- rs/llvm: verifies and runs for both picks; the `position` map is a local `HashMap<String, i64>` read by `map_get`, so
  LG16-L1 (entry param / result, `map_contains`) is not hit. The `pick_compactions` rs/llvm cell stays off the gate as
  the brief says.

Perf, smoke, loaded (Mac 1-min load 11; 9 rounds, median ns; ratio Pruv / hand; allocs per round Pruv / hand):

| Cell | rs/rust ratio | rs/llvm ratio | rs/llvm allocs |
|---|---|---|---|
| `pick_delegations` M 1,000 | 0.942 | 1.619 | 208 / 122 |
| `pick_delegations` L 100,000 | 0.984 | 2.166 | 10,005 / 5,027 |
| `pick_compactions` M 1,000 | 0.965 | 1.799 | 600 / 320 |
| `pick_compactions` L 100,000 | 1.001 | 1.667 | 50,111 / 25,080 |

rs/rust: smoke only, counted in REMEAS-n (allocs equal to hand). rs/llvm >= 1.5x in every cell: the same source is at
hand speed on rs/rust, so hand and Pruv split only on rs/llvm, where the String sets / map are the native string table
(`pruv_str_map_*`), a chained table: `pruv_str_map_insert` takes the `own()` key without a copy but allocates a 48-byte
node per new entry (`pruv_raw_alloc_v3(6, 8, 8)`), where hand's std `HashSet` / `HashMap` store entries inline; so every
new key costs two allocations instead of one, plus the chain walk on lookups. Row LMAPDJ-M1 (rs/llvm set / list runtime allocs); the rs/llvm cells stay off the gate.

## History: perf at `74dc1179` (PC Linux, REMEAS-2, K=5; not re-counted for the record shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | comp n=1000 | 0.989 (0.939-1.034) | noise band (under median) |
| rs/rust | dele n=1000 | 0.976 (0.927-1.007) | noise band (under median) |
| rs/rust | comp n=100000 | 0.969 (0.950-1.006) | noise band (under median) |
| rs/rust | dele n=100000 | 0.971 (0.924-1.035) | noise band (under median) |
| rs/llvm | comp n=1000 | 0.647 (0.577-0.686) | at or under hand |
| rs/llvm | dele n=1000 | 0.568 (0.517-0.657) | at or under hand |
| rs/llvm | comp n=100000 | 0.835 (0.823-0.899) | at or under hand |
| rs/llvm | dele n=100000 | 1.009 (0.969-1.070) | noise band (over median) |
