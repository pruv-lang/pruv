# LMAP-DE / LMAP-YV — app rules delivery decisions (Lair `app-rules-delivery.ts`)

Lair commit `dc75b4738` (full sha `dc75b47387aa08588e86098859d61bbf3e1d59a4`).

| Piece | Lair file:line | Here |
|---|---|---|
| `lastRequestDelivered` | `src/backend/app-rules-delivery.ts:88` | `pub fn last_request_delivered` (+ `fn find_turn`, `fn last_index` for `turns.find(...)`) |
| `narrationDelivered` | `src/backend/app-rules-delivery.ts:97` | `pub fn narration_delivered` (+ `fn has_thread` for `binding?.threadId`) |
| `appRulesPending` | `src/backend/app-rules-delivery.ts:111` | `pub fn app_rules_pending -> Option<bool>` (`None` is `undefined`) |
| `appInstructionsInfo` base / omitted | `src/backend/app-rules-delivery.ts:76` | `pub fn info_base -> Option<Omitted>` (`None` = no `base`; both flags false = the full version, no `omitted`), `pub fn base_key` for the base lookup |
| `rulesOf` cache key | `src/backend/app-rules-delivery.ts:26` | `pub fn rules_key(language, app_actions, sections) -> String` |

Not ported (stay in the host): the `appInstructions` text, the sha256 `version`, `chars`, the cache `Map`,
`ensureRulesFile`, `appRulesText`.

Types: `Delivery { System, ThreadStart, Prefix, ResumeInject }` (`AppRulesDelivery`, `engine-contract.ts:254`; a string
outside the union is the host's `System`), `Language { Ko, En }` (`INSTRUCTION_LANGUAGES`, `engine-text.ts:21`),
`Status { Completed, Failed, Other }`, `Turn { id, status, narration: Option<bool>, version: Option<String> }` in a
`Vec<Turn>`, `Binding { thread_id, last_turn_id }` as `Option<Binding>`, `Sections { memory, web, guides:
Option<bool>, codex: bool }` (`codex` = `engine === 'codex'`, from the host), `Omitted { memory, web }`.

Files: `hand/rulesdeliv.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf, one file for both back ends), `judge.mjs` (Node judge on the pinned Lair ranges), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/rulesdeliv/run.py                    # cases, mutants, perf (Lair repo at $LAIR_REPO, default ~/Projects/lair)
python3 bench/l3/rulesdeliv/run.py --only cases       # or mutants / perf
python3 bench/l3/rulesdeliv/run.py --random 4000      # random cases on top of the fixed and edge cases (default)
python3 bench/l3/rulesdeliv/run.py --lair-copy DIR    # DIR/src/... holds the three files as they are at dc75b4738
```

Without `--lair-copy` the runner reads `git -C $LAIR_REPO show dc75b4738:<path>`. `--compiler` (or `PRUVC_RS`) picks the
compiler; the default is this checkout's `pruvc-rs/target/release/pruvc`.

No Lair source is kept in this folder: `run.py` `RANGES` names each judged range by path, line numbers and sha256, and
asserts all of them. The judge (`judge.mjs`) loads `work/lair/rules.ts`: a judge prelude (the real `createHash`, a
`cache` whose `get` records the key it is asked for and never hits, an `appInstructions` stub) and then those ranges.
The key is read from the cache calls, so `rulesOf` runs as written. `spec_rules.ts` is the same text (no KD row).

Cases: every language × appActions × memory × web × guides (absent / false / true) × engine combination for the key and
the info (K / I); the binding edges over an empty list, a 3-turn list with a delivering last turn and the same list with
that turn's version `''`, for every delivery (and an unknown one) and three current versions; random lists of 0..200
UUID turns; fixed cases with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029, U+FEFF and the empty text in the thread
id, the last id, a turn id and both versions, empty lists, flag-only records and the guides / appActions edges.

## Structure vs hand Rust

Structure diff 0: the same types and the same 9 functions in the same order (`has_thread`, `find_turn`, `last_index`,
`last_request_delivered`, `narration_delivered`, `app_rules_pending`, `rules_key`, `base_key`, `info_base`) with the
same `if` / `match` / `while` shape. The only differences are syntax: `string_eq` / `vec_get::<Turn>` + `ref Turn` vs
`==` / `&turns[i]`, `out = string_push_str(move out, ..)` vs `out.push_str(..)`, `return x;` vs a tail expression, and
hand params written as `&Option<Binding>` / `&[Turn]` (the generated Pruv signatures borrow the same way).

## Contracts (verified on both back ends)

- `has_thread`: exact (a binding with a present, non-empty thread id).
- `find_turn` / `last_index`: a result is `< len(turns)`; no turns (or no binding) → `None`.
- `last_request_delivered`: no binding or no turns → false.
- `narration_delivered`: delivery ≠ thread-start → true; no binding → true.
- `app_rules_pending`: `is_some(result)` exactly for prefix / resume-inject; without a thread resume-inject →
  `Some(false)` and prefix → `Some(true)`; prefix with no turns → `Some(true)`.
- `rules_key`: all on + codex → length 32; all off + plain + base → 33; `29 <= len <= 36`; bytes 0-1 `ko` / `en`;
  byte 2 `:`. `base_key`: `29 <= len <= 36`.
- `info_base`: exact — `is_some` iff memory off, web off or the full version with app actions; the two fields are exact.

A deliberately false ensures (`web == Some(true) ==> !is_some(result)` on `info_base`, without the memory / full
guard) is rejected with the counterexample app_actions true, memory `Some(false)`, web `Some(true)`, guides
`Some(false)`.

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | thread-start is delivered unless a bound thread continues and its last turn did not record `narration === true`; the other deliveries always count as delivered | ported |
| intent | — | prefix re-sends on no thread, no recorded narration, a `failed` last turn or a version change; resume-inject only judges a bound thread and re-sends unless the last turn is `completed` with a non-empty equal version; other deliveries → `undefined` | ported (`None`) |
| intent | — | only an explicit `false` turns memory / web off; the core version needs app actions and `guides !== false`; `base` is the key with no section named and the same engine, set when something is omitted or the version is full; `omitted` lists memory before web and is absent when empty | ported |
| intent | — | `narration` must be the boolean `true`; `engine` must be exactly `'codex'` | `narration: None` for a non-boolean; `codex: bool` from the host |
| D1 | accident (kept) | an empty `threadId` is falsy, so it is "no thread" | `has_thread` checks `len > 0` |
| D2 | accident (kept) | an empty `lastTurnId` matches a recorded turn whose id is `''`; duplicate ids take the first | `find_turn` is a first-match loop |
| D3 | accident (kept) | prefix compares the version only by `!==` (a `''` version equals a `''` current), while resume-inject treats `''` as missing | `Some("")` is kept apart from `None` |
| D4 | accident (kept) | prefix only re-sends on status `failed`; running / cancelled / absent count as done | `Status::Other` |
| D5 | accident (kept) | a delivery string outside the union behaves like `system` | the harness maps it to `Delivery::System` |

No bug rows, so no KD rows: `spec_rules.ts` is the TS text, and the judge reports 0 cells judged by spec.

## Gaps

None blocks a function. `turns` is a `Vec<Turn>` at the entry (the old per-field split, LMAPAM-P1, is gone); on rs/llvm
that builds a per-call view of the record Vec (LMAPYH-P1..P3 / LMAPYL-P6..P8 family). A `String` result is `PruvText` on
rs/llvm (K14G2-S1); the harness reads it with `.as_str()`.

## Results (LMAP-YV, Lair dc75b4738)

- Cases: 6319 judged (K 528, I 524, L 706, N 1208, P 3353; of them 1096 fixed, 4000 random, seed 1). rs/rust and rs/llvm
  0 unexplained differences, 0 judged by spec (Mac).
- Mutants: 16/16 killed. Rejected by the verifier: empty_thread, prefix_no_thread, other_delivery, key_memory,
  omitted_web, full_no_base, omitted_stale. Detected by cases: the other 9.
- Perf, **smoke** (PC Linux, load 19-22, tree 62493837 + LMAP-YV, median of 9 alternating processes, ratio Pruv /
  hand). Allocations, peak heap and max RSS are equal to hand in every cell.

| cell | n | rs/rust time | rs/llvm time |
|---|---|---|---|
| pending | 10 000 | 2.535 | 3.080 |
| pending | 1 000 000 | 2.352 | 2.540 |
| key | 10 000 | 0.877 | 0.620 |
| key | 1 000 000 | 0.870 | 0.629 |
| info | 10 000 | 1.048 | 1.061 |
| info | 1 000 000 | 1.048 | 1.099 |

`pending` is over 1.5x because the generated public entry checks the string lengths of every `Turn` on each call before
the body runs (the body is the hand loop and stops at the first match); removing that one loop from the generated
rs/rust brings the cell to hand or under. GAPS LMAPYV-P1..P4; `info` rows LMAPYV-P5..P8.

## History: results at Lair 0db0d8f2 (i64 codes, per-field turn params)

The numbers below are for the old shape and are not comparable.

### Results (2026-12-05, seed 1, 4000 random cases on top of the edge matrix)

- Cases: 4791 judged (K 305, I 302, L 401, N 932, P 2851; results L 0/1 305/96, N 1/0 697/235, P u/1/0 946/1503/402,
  I with an omitted section 140). rs/rust 0 unexplained differences, rs/llvm 0 unexplained, 0 judged by spec. Run on the
  Mac, again on the Mac with `--lair-copy` (rc 0); the PC Linux lane exited 91 (PC memory busy).
- Mutants: 11/11 killed. Rejected by the verifier (ensures): empty_thread, narration_false, resume_status,
  prefix_no_thread, other_delivery, key_memory, mask_web. Detected by cases: find_last (287), prefix_failed (21),
  key_codex (152), resume_empty_version (1; the empty-version edge list was added for it after it first survived).
- Perf, **smoke, loaded** (Mac, load averages about 22/20/21; the PC lane was busy). Median of 9 rounds, ratio Pruv /
  hand; pending: 256 pooled calls over 0..200 UUID turns, delivery prefix / resume-inject; key: 64 key combinations.

| backend | lane | n | ratio | allocs Pruv / hand |
|---|---|---|---|---|
| rs/rust | pending | 10 000 | 1.038 | 0 / 0 |
| rs/rust | key | 10 000 | 1.089 | 10 000 / 10 000 |
| rs/rust | pending | 1 000 000 | 1.111 | 0 / 0 |
| rs/rust | key | 1 000 000 | 0.986 | 1 000 000 / 1 000 000 |
| rs/llvm | pending | 10 000 | 1.699 | 0 / 0 |
| rs/llvm | key | 10 000 | 1.156 | 10 000 / 10 000 |
| rs/llvm | pending | 1 000 000 | 1.502 | 0 / 0 |
| rs/llvm | key | 1 000 000 | 1.201 | 1 000 000 / 1 000 000 |

rs/rust and rs/llvm key: under 1.5x, smoke only, counted in REMEAS-n. rs/llvm pending (1.70 / 1.50): the same source is
1.04 / 1.11 on rs/rust, hand and Pruv run the same first-match loop, and the time is the per-turn `string_eq` of a
36-byte UUID against the last id — the open rs/llvm string-compare debt LMAPBZ-P1 (LGLLVM7-O1 / LG-LLVM-DEBT-1). That
cell stays off the gate.

### Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | key n=10000 | 1.005 (0.995-1.028) | noise band (over median) |
| rs/rust | pending n=10000 | 0.935 (0.771-0.977) | at or under hand |
| rs/rust | key n=1000000 | 1.006 (0.934-1.030) | noise band (over median) |
| rs/rust | pending n=1000000 | 0.996 (0.972-1.048) | noise band (under median) |
| rs/llvm | key n=10000 | 0.746 (0.707-0.756) | at or under hand |
| rs/llvm | pending n=10000 | 1.087 (1.008-1.154) | over hand in every run |
| rs/llvm | key n=1000000 | 0.751 (0.729-0.781) | at or under hand |
| rs/llvm | pending n=1000000 | 1.145 (1.012-1.248) | over hand in every run |
