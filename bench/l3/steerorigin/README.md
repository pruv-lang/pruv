# LMAP-DA — steer origin rules (Lair `steer-steps.ts`, `app-actions.ts`)

Lair commit `a5814a70`.

| Piece | Lair file:line | Here |
|---|---|---|
| `APPROVAL_RANK` | `src/shared/core-types.ts:4` | `fn approval_rank(code: i64) -> i64` (table fn; codes 0 ask, 1 workspace, 2 full) |
| `sameSentFrom` | `src/backend/app-actions.ts:298` | `pub fn same_sent_from` (+ `fn same_opt` for the optional title) |
| `narrowerApproval` | `src/backend/app-actions.ts:320` | `pub fn narrower_approval(a: i64, b: i64) -> i64` |
| `adoptableOrigin` | `src/backend/steer-steps.ts:22` | `pub fn adoptable_origin` |
| `steerableOrigin` | `src/backend/steer-steps.ts:34` | `pub fn steerable_origin` |
| `claimOrigin` | `src/backend/steer-steps.ts:48` | `pub fn claim_origin` (returns the new claim count) |
| `releaseClaim` | `src/backend/steer-steps.ts:55` | `pub fn release_claim` (returns the new claim count) |

Not ported: `markSteerStart` (Date) and `restoreSteer` (uuid, Set, queue splice).

Files: `hand/steerorigin.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/steerorigin/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at a5814a70)
python3 bench/l3/steerorigin/run.py --only cases       # or mutants / perf
python3 bench/l3/steerorigin/run.py --random 4000      # random cases on top of the edge matrix (default)
python3 bench/l3/steerorigin/run.py --lair-copy DIR    # DIR holds the three files below as they are at a5814a70
```

`--lair-copy DIR` reads `DIR/src/backend/steer-steps.ts`, `DIR/src/backend/app-actions.ts` and
`DIR/src/shared/core-types.ts` instead of `git show a5814a70:...` (lanes without the Lair repo). On the PC Linux lane:
`bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/steerorigin/run.py --only cases --lair-copy <copy>'`
(exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`; rs/llvm
needs LG-OPT-STR-L (`Option<String>` entry params).

`run.py` asserts each TS block (LMAP-O form: the exact source lines) occurs exactly once in its file, writes them to
`work/lair/steer.ts` and the same text as `spec_steer.ts` (no known difference needs a spec edit), builds both back ends,
and compares every case line against the judge.

## Sender group

A `SentFrom` (`via: 'local' | 'remote' | 'ai'`, optional) is one flat group of 10 params:
`via: i64` (-1 none, 0 local, 1 remote, 2 ai, 3 = any other string), `rvia: i64` (an ai sender's root via),
`sched: bool` (`scheduled === true`), `dev: str` (remote deviceId), `rai: bool` (remote has `ai`), `title: Option<String>`
(remote `ai.sessionTitle`), `sess`, `turn`, `chain: str` and `count: i64` (ai sessionId / turnId / chainId / chainCount).
For an ai sender `sched` / `dev` / `rai` / `title` are its root's fields (the root flattened one level). Fields the rules
never read (`deviceName`, `remoteRun`, `senderApproval`, ...) are not passed; the judge still feeds them.

A turn is `turn: bool` + its sender group + `t_approval` (`execution?.approval`, -1 = absent → ask) + its budget as two
`Option<String>`. A claim is `claim: bool` (adoptable / steerable) or `live: i64` (claim / release, 0 = no claim) + the
claimed sender group. `claimOrigin` / `releaseClaim` mutate `chain.claim`; here they return the new count and the host
keeps the sender (no `structuredClone`), count 0 = `delete chain.claim`.

## Callbacks

`steerableOrigin(turn, claim, from, approvalOf, budgetOf)` calls `approvalOf()` / `budgetOf()` lazily. In the host they
are pure reads (`service.ts` `approvalFor` → `approvalWithSender(...)`, `budget-wiring.ts:429` `callerBudget` →
`senderRef`), so the port takes their values (`approval`, `budget_session`, `budget_id`) and the judge passes closures that
return the same values.

## Structure vs hand Rust

Structure diff 0: the same 8 functions with the same 22 `if`s, the same nested `match` in `same_opt`, the same
`let mut` defaults for `turn?.sentFrom` and `?? 'ask'`. The only differences are syntax: `string_eq(a, b)` vs `a == b`
on text, and `return x;` vs a tail expression.

## Contracts (all verified on rs/rust)

None is also true for an always-false / always-zero / always-`live` result: each function has a positive pin.

- `approval_rank`: exact value for 0, 1, other. `narrower_approval`: exact `result == a` / `result == b` split.
- `same_opt`: both None → true; one Some → false.
- `same_sent_from`: none pin (`result == both none`), different vias → false, local → `result == (a_sched == b_sched)`,
  remote `rai` mismatch → false, remote both-ai title presence mismatch → false, ai count mismatch → false,
  other equal via → true.
- `adoptable_origin`: negative pins (no turn, turn has a sender, from none / ai / remote-ai), positive pin with no claim,
  local claim pin `result == (c_sched == f_sched)`, claim via mismatch → false.
- `steerable_origin`: no turn → `result == from none`; local/local pin; remote `rai` mismatch → false; ai turn with a local
  root: approval ask → `result == (t_approval <= 0)`, approval full → true, sched mismatch → false; ai from with
  `count != 1` against a first-step turn → false.
- `claim_origin` (`requires 0 <= live < i64::MAX`): `result ∈ {live, live + 1}`, non-adoptable → `live`, first claim → 1,
  local claim match → `live + 1`, mismatch → `live`.
- `release_claim` (`requires live >= 0`): `live == 0` → 0, no step sender → `live`, `result ∈ {live, live - 1}`, local
  match → `live - 1`, via mismatch → `live`.

A deliberately false ensures (`via > 2 ⇒ !result`) is rejected with a counterexample.

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | remote compares deviceId, the `ai` flag and (only when both have `ai`) the session title; local compares `scheduled === true`; ai compares session/turn/chain/count | ported |
| intent | — | `turn.execution?.approval ?? 'ask'`; ai follow-up from a new chain is steerable only from the same session, count 1, same root, same budget, and not wider approval | ported |
| intent | — | claim counts up on re-adoption by the same sender, release counts down and deletes at 0 | ported (returned count) |
| A1 | accident (kept) | an unknown `via` string equals itself (`sameSentFrom` falls through to `true`) | ported: via code 3 → true |
| A2 | accident (kept) | `scheduled: false` and absent are the same (`=== true`) | `sched: bool` = `scheduled === true` |
| A3 | accident (kept) | `chainCount` compared as a JS number | `i64`; judged on safe integers (0, -1, 6, 2^31, 2^53-1) |
| A4 | accident (kept) | ai `sameSentFrom` ignores the root fields | ported: root fields not compared for via 2 |
| A5 | host invariant | a claim with `live <= 0` is never stored | `live == 0` = no claim; `requires live >= 0` |

No bug rows, so no KD rows: `spec_steer.ts` is the TS text, and the judge reports 0 cells judged by spec.

## Gaps

None blocks a function. rs/llvm needs LG-OPT-STR-L (merged from `lair/read-then-read-and-do-19b9`) for the
`Option<String>` params. rs/llvm text compares go through `string_eq` (perf debt LMAPBZ-P1), see Results.

## Results (2026-12-05, seed 1, 4000 random cases on top of the edge matrix)

- Cases: 4273 judged (N 9, S 1166, A 488, C 435, R 429, T 1746; non-zero results N 4, S 588, C 312, R 208, A 89,
  T 666). rs/rust 0 unexplained differences, rs/llvm 0 unexplained, 0 judged by spec. Run on the Mac and again on the PC
  Linux lane with `--lair-copy` (rc 0).
- Mutants: 9/9 killed. Rejected by the verifier (ensures): rank_ws, remote_title, remote_ai_human, chain_first,
  ask_default, claim_any, release_other. Detected by cases: ai_turn (37), budget_id (11).
- Perf, **smoke, loaded** (Mac, load averages 11/21/27; the PC lane was busy). Median of 9 rounds, ratio Pruv / hand,
  allocs 0/0 in every cell:

| backend | lane | n | ratio |
|---|---|---|---|
| rs/rust | same | 10 000 | 1.008 |
| rs/rust | steer | 10 000 | 0.979 |
| rs/rust | same | 1 000 000 | 0.975 |
| rs/rust | steer | 1 000 000 | 0.914 |
| rs/llvm | same | 10 000 | 1.351 |
| rs/llvm | steer | 10 000 | 1.305 |
| rs/llvm | same | 1 000 000 | 1.267 |
| rs/llvm | steer | 1 000 000 | 1.304 |

Every cell is under 1.5x: smoke only, counted in REMEAS-n. A first run under heavier load had rs/rust same 1M at 1.437
(the second run 0.975; noise) and rs/llvm 0.98–1.33. The rs/llvm cells carry the open string-compare debt (LMAPBZ-P1
`string_eq`, LGLLVM7-O1 / LG-LLVM-DEBT-1) and stay off the gate.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.2-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | same n=10000 | 1.054 (0.998-1.064) | noise band (over median) |
| rs/rust | steer n=10000 | 0.826 (0.455-0.857) | at or under hand |
| rs/rust | same n=1000000 | 1.027 (0.530-1.112) | noise band (over median) |
| rs/rust | steer n=1000000 | 0.852 (0.814-0.858) | at or under hand |
| rs/llvm | same n=10000 | 1.154 (1.133-1.236) | over hand in every run |
| rs/llvm | steer n=10000 | 0.861 (0.797-1.472) | noise band (under median) |
| rs/llvm | same n=1000000 | 1.126 (1.086-1.147) | over hand in every run |
| rs/llvm | steer n=1000000 | 0.887 (0.850-0.887) | at or under hand |
