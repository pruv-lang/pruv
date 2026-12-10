# LMAP-ACR (re-port of LMAP-DA) — steer origin rules (Lair `steer-steps.ts`, `app-actions.ts`)

Lair commit `dc75b4738`.

| Piece | Lair file:line | Here |
|---|---|---|
| `APPROVAL_RANK` | `src/shared/core-types.ts:4` | `fn approval_rank(a: Approval) -> i64` |
| `sameSentFrom` | `src/backend/app-actions.ts:353` | `pub fn same_sent_from` (+ `fn same_ai`, `fn same_root`, `fn same_as_root` for `sameSentFrom(from, origin.root)`) |
| `narrowerApproval` | `src/backend/app-actions.ts:375` | `pub fn narrower_approval(a: Approval, b: Approval) -> Approval` |
| `adoptableOrigin` | `src/backend/steer-steps.ts:22` | `pub fn adoptable_origin` |
| `steerableOrigin` | `src/backend/steer-steps.ts:34` | `pub fn steerable_origin` (+ `fn same_budget`) |
| `claimOrigin` | `src/backend/steer-steps.ts:48` | `pub fn claim_origin` (`SteerChain.claim` in, the new claim count out) |
| `releaseClaim` | `src/backend/steer-steps.ts:55` | `pub fn release_claim` (`SteerChain.claim` and the `SteerStep` sender in, the new count out) |

Not ported: `markSteerStart` (Date) and `restoreSteer` (uuid, Set, queue splice).

Files: `hand/steerorigin.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the pinned Lair lines), `run.py` (runner), `pruv.json`.

## How to run

```
python3 bench/l3/steerorigin/run.py                    # structure check, cases, mutants, perf
python3 bench/l3/steerorigin/run.py --only cases       # or mutants / perf
python3 bench/l3/steerorigin/run.py --random 4000      # random cases on top of the edge matrix (default)
python3 bench/l3/steerorigin/run.py --lair-copy DIR    # DIR holds the three source files as they are at dc75b4738
```

The Lair checkout is `LAIR_REPO` (default `~/Projects/lair`). `--lair-copy DIR` reads `DIR/src/backend/steer-steps.ts`,
`DIR/src/backend/app-actions.ts` and `DIR/src/shared/core-types.ts` instead of `git show dc75b4738:...`. The compiler is
`PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`.

`run.py` asserts each judged line range by number and sha256, writes the ranges to `work/lair/steer.ts` and the same text
as `spec_steer.ts` (no known difference needs a spec edit), builds both back ends, and compares every case line against
the judge.

## Shapes

| TS | hand Rust and Pruv |
|---|---|
| `ApprovalMode` | `enum Approval { Ask, Workspace, Full }` |
| remote `ai?: { sessionTitle?: string }` | `enum RemoteAi { Human, Ai, AiTitled(String) }` |
| `SentFromRoot` | `enum Root { Local(bool), Remote(String, RemoteAi) }` (the bool is `scheduled === true`) |
| `SentFrom` | `enum SentFrom { Local(bool), Remote(String, RemoteAi), Ai(String, String, String, usize, Root) }` (ai: sessionId, turnId, chainId, chainCount, root) |
| `BudgetRef` | `struct BudgetRef { session_id, budget_id }`, optional as `Option<BudgetRef>` |
| `Turn` (judged part) | `struct Turn { sent_from, approval: Option<Approval>, budget: Option<BudgetRef> }` |
| `SteerChain['claim']` | `struct Claim { from: SentFrom, live: usize }` |

Fields the rules never read (`deviceName`, `remoteRun`, `senderApproval`, the ai sender's `sessionTitle`) are not part of
the types; the judge still feeds them. `claimOrigin` / `releaseClaim` mutate `chain.claim`; here they return the new count
and the host keeps the sender (no `structuredClone`), count 0 = `delete chain.claim`.

Language-forced differences from the hand Rust (all of them):

| Hand | Pruv | Why |
|---|---|---|
| `Option<&SentFrom>`, `Turn.sent_from: Option<SentFrom>` | a first variant `SentFrom::Absent` | `Option<E>` is refused when `E` has a nested payload enum holding a `String` (LMAPPLAN198-G1) |
| `Option<&Turn>`, `Option<&Claim>` | `turn: bool, t: Turn` and `claimed: bool, claim: Claim` | the records hold a `SentFrom`, the same refusal |
| `&SentFrom` parameters | by-value enum parameters (the generated Rust signature takes `&SentFrom`) | no `ref` enum parameter on this tree (LMAPPLAN176-G1) |
| `a == b` on text, tail expressions | `string_eq(a, b)`, `return` | `==` is refused on `String` values |

The structure check in `run.py` compares fns and types in file order and loops / reservations / pushes per fn. It
removes the listed `Absent` variant, then reports 0 differences (11 fns, 7 types).

## Callbacks

`steerableOrigin(turn, claim, from, approvalOf, budgetOf)` calls `approvalOf()` / `budgetOf()` lazily. In the host they
are pure reads (`service.ts` `approvalFor` → `approvalWithSender(...)`, `budget-wiring.ts` `callerBudget` →
`senderRef`), so the port takes their values (`approval`, `budget`) and the judge passes closures that
return the same values.

## Contracts

Each function has a positive and a negative pin, written with `is_variant` / `variant_field` on the payload enums.

- `approval_rank`: exact value per variant. `narrower_approval`: exact `result == a` / `result == b` split.
- `same_ai`, `same_root`, `same_sent_from`, `same_as_root`: variant mismatch → false, `scheduled` equality for local pairs,
  chain count mismatch → false.
- `adoptable_origin`: negative pins (no turn, turn has a sender, from absent / ai / remote-ai), positive pin with no claim,
  local claim `result == (claim scheduled == from scheduled)`.
- `same_budget`: one side absent → false, both absent → true.
- `steerable_origin`: no turn → `result == from absent`; local/local pin; ai turn with a local root: approval ask →
  `result == (turn approval absent or ask)`, approval full → true, scheduled mismatch → false; ai sender with
  `chain_count != 1` against a first-step turn → false.
- `claim_origin` (`requires claim.live <= 2^53 - 1`): the result is the old count or one more; first claim → at most 1;
  absent / ai sender → unchanged.
- `release_claim` (`requires !claimed || claim.live >= 1`): no claim → 0, no step sender → unchanged, the result is the
  old count or one less.

## TS behaviour: intent / bug / accident

| Row | Kind | What | Pruv / hand |
|---|---|---|---|
| intent | — | remote compares deviceId and the `ai` form (with the session title); local compares `scheduled === true`; ai compares session/turn/chain/count | ported |
| intent | — | `turn.execution?.approval ?? 'ask'`; an ai follow-up from a new chain is steerable only from the same session, count 1, same root, same budget, and not wider approval | ported |
| intent | — | claim counts up on re-adoption by the same sender, release counts down and deletes at 0 | ported (returned count) |
| A1 | accident | an unknown `via` string equals itself (`sameSentFrom` falls through to `true`) | outside the typed domain (enum): those cases are dropped and counted |
| A2 | accident (kept) | `scheduled: false` and absent are the same (`=== true`) | the bool is `scheduled === true` |
| A3 | accident | `chainCount` is a JS number | `usize`; judged on 0, 1-6, 2^31, 2^53-1; negative counts are outside the typed domain and dropped |
| A4 | accident (kept) | ai `sameSentFrom` ignores the root | ported: the root is not compared for two ai senders |
| A5 | host invariant | a claim with `live <= 0` is never stored | `requires !claimed || claim.live >= 1` |

No bug rows, so no KD rows: `spec_steer.ts` is the TS text, and the judge reports 0 cells judged by spec.

## Results (2026-12-11, seed 1, 4000 random cases on top of the edge matrix)

- Cases: 4181 judged (N 9, S 1173, A 473, C 423, R 423, T 1680), 106 of them fixed boundary cases; 198 generated cases
  dropped as outside the typed domain. rs/rust and rs/llvm: 0 unexplained differences, 0 judged by spec.
- Mutants: 12/12 killed. Rejected by the verifier (ensures): rank_ws, remote_ai_human, chain_first, ask_default, claim_any,
  release_other, titled-equals-untitled, missing-approval-full, adopt-ai-sender. Detected by cases: remote_title (16),
  ai_turn (36), budget_id (10).

## Perf (smoke)

PC Linux, 2026-12-11, `run.py --only perf --rounds 15`, main `0f9bd08f` plus this port. Median, ratio Pruv / hand. Every
cell has 0 allocations per round and the same peak heap and max RSS in both lanes. M = 10,000 calls, L = 1,000,000 calls
over 1,024 inputs.

| back end | fn | M | L |
|---|---|---|---|
| rs/rust | `same_sent_from` | 1.583 | 1.568 |
| rs/rust | `steerable_origin` | 1.469 | 1.489 |
| rs/llvm | `same_sent_from` | 4.327 | 4.440 |
| rs/llvm | `steerable_origin` | 6.164 | 7.213 |

All eight cells are over hand (GAPS LMAPACR-P1..P8). The old flat-parameter shape measured 0.83-1.15x (REMEAS-3).

- rs/rust: the generated public entry checks the length of every `String` inside each enum / record argument before the
  body. With those lines deleted from the generated Rust (Mac, loaded, best of 8 runs, M cells) the ratios went from
  1.415 / 1.341 to 0.941 / 0.889.
- rs/llvm: the bindings rebuild a `repr(C)` view of every enum / record argument on each call. Found by reading the
  generated bindings; not measured separately.
