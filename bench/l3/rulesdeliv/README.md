# LMAP-DE — app rules delivery decisions (Lair `app-rules-delivery.ts`)

Lair commit `0db0d8f2`.

| Piece | Lair file:line | Here |
|---|---|---|
| `lastRequestDelivered` | `src/backend/app-rules-delivery.ts:81` | `pub fn last_request_delivered` (+ `fn find`, `fn find_turn` for `turns.find(...)`) |
| `narrationDelivered` | `src/backend/app-rules-delivery.ts:90` | `pub fn narration_delivered` (+ `fn has_thread` for `binding?.threadId`) |
| `appRulesPending` | `src/backend/app-rules-delivery.ts:104` | `pub fn app_rules_pending -> i64` (1 true, 0 false, -1 undefined) |
| `appInstructionsInfo` omitted list | `src/backend/app-rules-delivery.ts:73` | `pub fn omitted_mask(memory, web) -> i64` (bit 1 memory, bit 2 web; 0 = no `base` / `omitted`) |
| `rulesOf` cache key | `src/backend/app-rules-delivery.ts:27` | `pub fn rules_key(language, app_actions, memory, web, codex) -> String` |

Not ported (stay in the host): the `appInstructions` text, the sha256 `version`, `chars`, the cache `Map`,
`ensureRulesFile`, `appRulesText`.

Codes: delivery 0 other (`'system'`), 1 `'thread-start'`, 2 `'prefix'`, 3 `'resume-inject'` (`AppRulesDelivery`,
`engine-contract.ts:247`); language 0 `'ko'`, 1 `'en'` (`INSTRUCTION_LANGUAGES`, `engine-text.ts:21`); `sections.memory`
/ `web` -1 absent, 0 false, 1 true; `codex` = `sections?.engine === 'codex'`. `Binding | undefined` is
`has_binding` + `thread_id: Option<String>` + `last_turn_id: Option<String>`. The recorded turns are per-field params,
not a Vec of records (LMAPAM-P1): `turn_ids: Vec<String>`, `turn_status: [i64]` (0 completed, 1 failed, 2 other /
absent), `turn_narration: [i64]` (1 `true`, 0 `false`, -1 absent / other), `turn_version: Vec<String>` +
`turn_has_version: Vec<bool>`.

Files: `hand/rulesdeliv.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/rulesdeliv/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 0db0d8f2)
python3 bench/l3/rulesdeliv/run.py --only cases       # or mutants / perf
python3 bench/l3/rulesdeliv/run.py --random 4000      # random cases on top of the edge matrix (default)
python3 bench/l3/rulesdeliv/run.py --lair-copy DIR    # DIR holds the three files below as they are at 0db0d8f2
```

`--lair-copy DIR` reads `DIR/src/backend/app-rules-delivery.ts`, `DIR/src/backend/engine-contract.ts` and
`DIR/src/shared/engine-text.ts` instead of `git show 0db0d8f2:...` (lanes without the Lair repo). On the PC Linux lane:
`bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/rulesdeliv/run.py --only cases --lair-copy <copy>'`
(the copy must be an untracked, non-ignored folder in the tree; `work/` is not sent).

The judge (`judge.mjs`) loads `work/lair/rules.ts`: a judge prelude (the real `createHash`, a `cache` whose `get` records
the key it is asked for and never hits, an `appInstructions` stub) and then the exact Lair lines (`DELIVERY_GENERATION`,
`rulesOf`, `appInstructionsInfo`, the `Binding` / `RecordedTurns` types, `lastRequestDelivered`, `narrationDelivered`,
`appRulesPending`), each asserted to appear exactly once in the source, plus the `AppRulesDelivery` and
`INSTRUCTION_LANGUAGES` lines the codes come from. The key is read from the cache calls, so `rulesOf` runs as written.
`spec_rules.ts` is the same text (no KD row).

Cases: every language × appActions × memory × web × engine combination for the key and the info (K / I); the binding
edges (absent, `{}`, empty / present `threadId`, `lastTurnId` absent / empty / not found / found) over an empty list, a
3-turn list with a delivering last turn and the same list with that turn's version `''`, for every delivery (and an
unknown one) and current versions `0123456789ab` / `''` / other; then random lists of 0..200 UUID turns with empty and
duplicate ids, statuses completed / failed / running / cancelled / `Completed` / `''` / absent, narration `true` /
`false` / `'true'` / absent, versions equal / other / `''` / case-changed / short / non-ASCII / absent, deliveries
outside the union (`''`, `Prefix`, `'thread-start '`, `other`).

## Structure vs hand Rust

Structure diff 0: the same 8 functions in the same order with the same 18 `if`s, the same 2 `match`es on the optional
ids, the same `while` id loop in `find`, the same local `["ko", "en"]` table and push sequence in `rules_key`. The only
differences are syntax: `string_eq` / `vec_get::<T>` vs `==` / indexing, `out = string_push_str(move out, ..)` vs
`out.push_str(..)`, and `return x;` vs a tail expression.

## Contracts (all verified on rs/rust)

- `has_thread`: exact, `result == (has_binding && is_some(thread_id) && len(some_val(thread_id)) > 0)`.
- `find` / `find_turn`: `-1 <= result < len(ids)`; empty list, absent binding or absent id → -1.
- `last_request_delivered` (`requires` equal lengths): no binding / no id / no turns → false; no narration `1` anywhere
  → false.
- `narration_delivered`: delivery ≠ thread-start → true; no thread → true; thread-start with a thread but no last id
  or no turns → false.
- `app_rules_pending`: delivery not prefix / resume-inject → -1 exactly; prefix / resume-inject → 0 or 1;
  resume-inject without a thread → 0; resume-inject with a thread but no last id / no turns → 1; resume-inject with no
  completed turn → `(result == 1) == has thread`; prefix with no last id / no turns → 1; prefix with no narration `1` → 1.
- `rules_key` (`requires 0 <= language <= 1`): all on + codex → length 27; all off + plain + base → 28; `24 <= len <= 31`;
  the first two bytes are `ko` / `en`; byte 2 is `:`.
- `omitted_mask`: the four memory / web cases pinned exactly.

A deliberately false ensures (`web == 0 ==> result == 2` on `omitted_mask`) is rejected with the counterexample
memory 0, web 0, mask 3.

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | thread-start is delivered unless a bound thread continues and its last turn did not record `narration === true`; system / prefix / resume-inject always count as delivered | ported |
| intent | — | prefix re-sends on no thread, no recorded narration, a `failed` last turn or a version change; resume-inject only judges a bound thread and re-sends unless the last turn is `completed` with a non-empty equal version; other deliveries → `undefined` | ported (-1) |
| intent | — | only an explicit `false` turns memory / web off; `base` is the key with no section removed and the same engine; omitted lists memory before web | ported |
| intent | — | `narration` must be the boolean `true` (`'true'` does not count); `engine` must be exactly `'codex'` | narration code -1 for anything else; `codex: bool` from the host |
| D1 | accident (kept) | an empty `threadId` is falsy, so it is "no thread" | `has_thread` checks `len > 0` |
| D2 | accident (kept) | an empty `lastTurnId` matches a recorded turn whose id is `''`; duplicate ids take the first | ported: `find` is a first-match `string_eq` loop |
| D3 | accident (kept) | prefix compares the version only by `!==` (a `''` version equals a `''` current), while resume-inject treats `''` as missing | ported both ways; the host's current version is a 12-hex sha slice, never `''` |
| D4 | accident (kept) | prefix only re-sends on status `failed`; running / cancelled / absent count as done | ported: `turn_status == FAILED` |
| D5 | accident (kept) | a delivery string outside the union behaves like `system` | code 0 (other) |

No bug rows, so no KD rows: `spec_rules.ts` is the TS text, and the judge reports 0 cells judged by spec.

## Gaps

None blocks a function. rs/llvm needs LG-OPT-STR-L (on main via the e53 merge) for the `Option<String>` params. The
rs/llvm id loop goes through `string_eq` (perf debt LMAPBZ-P1), see Results.

## Results (2026-12-05, seed 1, 4000 random cases on top of the edge matrix)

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

## Perf (PC Linux, REMEAS-2, K=5)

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
