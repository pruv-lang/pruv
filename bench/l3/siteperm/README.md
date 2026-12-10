# LMAP-ACU — site permissions, decision half (Lair `site-permissions.ts`)

Lair commit `dc75b4738`. First ported as LMAP-EM; re-pinned and re-ported in Rust shape (enums, records, `Option`,
`usize`). `SP` = `src/desktop/browser/site-permissions.ts`, `PT` = `src/shared/preview-tab.ts`.

| Piece | Lair file:line | Here |
|---|---|---|
| `WAITING_LIMIT` | `SP:15` | `waiting_limit() -> usize` (20) |
| the kind table, `isKind` | `PT:177`, `SP:20` | `enum PermKind`, `kind_of_name(&str) -> Option<PermKind>` |
| `kindsOfRequest` | `SP:23-37` | `kinds_of_request(permission, media) -> Vec<PermKind>` (empty = `null`) |
| `kindOfCheck` | `SP:40-43` | `kind_of_check(permission, media: Option<String>) -> Option<PermKind>` |
| the store load filter | `SP:67-73` | `load_ok(version_is_1, entries_is_array) -> bool`, `row_value(partition, origin, kind, value) -> Option<StoredValue>` |
| broker (`createPermissionBroker`) `decide` | `SP:161-170` | private `decide(kinds: Vec<KindState>, at: usize) -> Decision { Allow, Block, Ask(Vec<PermKind>) }`; Pruv entry `decide_entry -> Decided { verdict, ask }` |
| `askKey` equality | `SP:171` | private `ask_matches(...)` (field compares, KD-1) |
| `settle` | `SP:182-204` | `settle_plan(waiters: Vec<Waiter>, prompt: Option<Prompt>) -> Settle { steps: Vec<WaiterStep>, prompt: PromptStep }` |
| `request` | `SP:208-218` | `request_step(..) -> RequestStep { Granted, Denied, Refused, Enqueue }` |
| `answer` | `SP:219-243` | `answer_check(..) -> Result<(), AnswerError>`, `answer_of(&str) -> Answer`, `dismiss_plan(waiters, prompt) -> Vec<usize>` |
| `invalidate` | `SP:252-264` | `invalidate_plan(..) -> Invalidate { refused: Vec<usize>, prompt: PromptFate }` |
| `remove`'s once-mark test | `SP:272-275` | `once_key_drop(key, partition, origin, kind) -> bool` (compares the key bytes, no built prefix / suffix) |

Judged source ranges (run.py `RANGES`, each asserted by line number and sha256): `PT` 177; `SP` 14-43, 64, 67-73,
119-280, 158, 160-170, 272-273, 275.

**One output change since 590e20c4:** an `answer` for a stale target (no prompt, wrong id, old partition generation)
now throws the wire error with code `stale` instead of returning false: `Err(AnswerError::Stale)` here, `Nstale` in the
case log on every lane.

**One shape difference from the hand Rust:** the hand's `decide` and `Decision` are public; in `root.pruv` they are
private and shaped like the hand (`settle_plan` and `dismiss_plan` match on them), because Pruv refuses a
`Vec<FieldlessEnum>` payload in an entry-result enum (GAPS LMAPPLAN177-G1, entry part). The host calls `decide_entry`,
which turns the `Decision` into `Decided { verdict, ask }` (moving the list), and gives `request_step` the `Verdict`
(the hand one takes `&Decision`).

Not ported (host): the store (`Map` rows, file read / write, `keyOf`), the `once` / `queues` / `generations` Maps,
waiter callbacks and `callOnce`, `randomUUID`, `deps.changed` / `deps.log`, `reset` (no decision left once the maps are
host state: refuse every waiter, `changed` iff a prompt), `prompt(tabId)`, `allowed` (verdict is allow). The host passes
looked-up values in: per request kind a `KindState { kind, stored, once }`, per waiter the partition generation.

Files: `hand/siteperm.rs` (hand Rust, written first), `root.pruv` (the port, same fns and types in the same order),
`harness.rs` (cases + perf; plays the broker host in Lair's order), `judge.mjs` (Node judge on the Lair ranges),
`run.py` (runner), `pruv.json`. No callees from other pieces.

Contracts pin: `waiting_limit` = 20; which names are kinds; `decide` / `decide_entry` ask at most `len(kinds)` kinds,
the answer is ask exactly when that list is non-empty, no kinds -> allow, a leading block -> block; `settle_plan` one step per waiter,
a stale waiter (`at != part_gen`) -> `Stale`, an empty queue -> `Clear`; `request_step` its cases at 20;
`answer_check` no prompt -> `Err(Stale)`; the plan fns' lengths; `once_key_drop` false when the key is too short.
`root.pruv` has the full list.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `askKey` joins partition, origin and kinds with `\n`, so a partition or origin holding `\n` collides (`a` + `b\no1` vs `a\nb` + `o1`): dismiss refuses the other waiter, and settle keeps a prompt of the other request | field equality (partition, origin, undecided kinds) as hand Rust compares a prompt struct; spec judge `askKey` = `JSON.stringify([partition, origin, kinds])` | accident |

`spec.ts` is the Lair copy with KD-1; run.py counts the cases where `ts != spec` and compares both lanes against `spec`.
Store keys (`keyOf`) and once keys collide the same way; they are host maps here (the harness keys by tuple, the judge's
fake store by JSON), and `once_key_drop` keeps the TS prefix / suffix test byte for byte. Input domain: UTF-8 strings.

## How to run

```
python3 bench/l3/siteperm/run.py                    # cases, mutants, structure, perf (Lair repo: LAIR_REPO or ~/Projects/lair)
python3 bench/l3/siteperm/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/siteperm/run.py --lair-copy DIR    # DIR/src/desktop/browser/site-permissions.ts and DIR/src/shared/preview-tab.ts at dc75b4738
```

The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`. `run.py` asserts every range, writes
`work/lair/perm.ts` (the ranges plus type stubs, stand-ins for `randomUUID` and the wire error, and wrappers
`loadRows`, `makeDecide`, `onceKeyDrop`) and `spec.ts`, runs `judge.mjs` and compares every case line on rs/rust and
rs/llvm.

## Entries

Case lines (`x<hex>` = UTF-8 hex, `-` = not a string): `K` kindsOfRequest, `H` kindOfCheck, `L` the load filter over
raw JSON (the two flags computed in Python), `O` once_key_drop, `D` decide over 0..6 kinds, `W` a broker op stream
(`q` request, `c` allowed, `a` answer, `r` reset, `i` invalidate, `I` invalidate with an answer made from inside the
store clear (the only way to reach "right id, old generation" through Lair's own code), `x` remove, `p` prompt) logged
as `Q-`, `R<op>:<0|1>`, `H-`, `A<0|1>`, `N1` / `Nstale`, `X<0|1>`, `P_` / `P<id>:<origin hex>:<kinds>`, `G<tab>`.

## Results (FOLLOW-33, 2026-12-11, Mac; private `Decision` restored after GAPFIX-33)

- Cases: the same 7,470 on rs/rust and rs/llvm, 0 unexplained differences; KD-1 3 W cases.
- Mutants: 26, all killed (the new one, `entry_block_allow`, is rejected by the verifier).
- Structure vs hand: 0 over 17 fns and 14 types, apart from `Verdict`, `Decided` and `decide_entry`.
- Perf smoke, before / after on the same Mac, 5 alternating runs x 15 rounds, median of the time ratios (Pruv / hand);
  allocations, peak heap and max RSS are unchanged:

| back end | cell | before | after |
|---|---|---|---|
| rs/rust | decide n=10000 | 0.908 | 0.938 |
| rs/rust | decide n=100000 | 0.979 | 0.957 |
| rs/rust | settle n=10000 | 0.959 | 1.017 |
| rs/rust | settle n=100000 | 0.968 | 1.008 |
| rs/llvm | decide n=10000 | 1.614 | 1.584 |
| rs/llvm | decide n=100000 | 1.510 | 1.511 |
| rs/llvm | settle n=10000 | 2.558 | 2.393 |
| rs/llvm | settle n=100000 | 2.413 | 2.514 |

  rs/rust `settle_plan` went from about 0.96x to about 1.01x of the hand (perf debt); the rs/llvm cells over 1.0x are
  the same LMAPACU rows as before.

## Results (LMAP-ACU, 2026-12-11, Mac)

- Cases: 7,470 (740 K, 105 H, 509 L, 1,580 O, 1,508 D, 3,028 W; 24 of them fixed boundary cases), 0 unexplained
  differences on rs/rust and rs/llvm; KD-1 3 W cases.
- Mutants: 25, all killed (16 by cases, 9 rejected by the verifier).
- Structure vs hand: 0 over 17 fns and 14 types, apart from the `Decision` / `Decided` spot above.

Perf, smoke only (PC Linux, main e4464830 + LMAP-ACU, 2026-12-11, 9 alternating rounds; Pruv / hand):

| back end | cell | time ratio | allocs | peak heap B | max RSS KB |
|---|---|---|---|---|---|
| rs/rust | kinds n=10000 | 0.928 | 6858/6858 | 8/8 | 21440/21440 |
| rs/rust | decide n=10000 | 0.895 | 7795/7795 | 8/8 | 21440/21440 |
| rs/rust | settle n=10000 | 0.854 | 19538/19538 | 28/28 | 21440/21440 |
| rs/rust | oncekey n=10000 | 0.382 | 0/0 | 0/0 | 21440/21440 |
| rs/rust | kinds n=100000 | 0.929 | 67549/67549 | 8/8 | 197120/197120 |
| rs/rust | decide n=100000 | 0.742 | 77364/77364 | 8/8 | 197120/197120 |
| rs/rust | settle n=100000 | 0.859 | 195346/195346 | 28/28 | 197120/197120 |
| rs/rust | oncekey n=100000 | 0.554 | 0/0 | 0/0 | 197120/197120 |
| rs/llvm | kinds n=10000 | 1.452 | 13418/6858 | 34/8 | 21440/21600 |
| rs/llvm | decide n=10000 | 1.333 | 15583/7795 | 70/8 | 21440/21600 |
| rs/llvm | settle n=10000 | 1.691 | 44538/19538 | 2024/28 | 21440/21440 |
| rs/llvm | oncekey n=10000 | 0.341 | 0/0 | 0/0 | 21600/21440 |
| rs/llvm | kinds n=100000 | 1.361 | 132193/67549 | 34/8 | 196960/197280 |
| rs/llvm | decide n=100000 | 1.024 | 154585/77364 | 70/8 | 197120/197120 |
| rs/llvm | settle n=100000 | 1.661 | 445346/195346 | 2104/28 | 197120/197280 |
| rs/llvm | oncekey n=100000 | 0.524 | 0/0 | 0/0 | 197120/197120 |

rs/rust is at or under 1.0x in every cell. The rs/llvm cells over 1.0x are GAPS LMAPACU-P1..P7: the `Vec<PermKind>`
results are re-collected from 8-byte into 1-byte elements, and `settle_plan` rebuilds each waiter's nested `Vec` per call.

## Old shape: results and perf (LMAP-EM, Lair 590e20c4; kept for history, not this code)

### Results (2026-12-05, Mac)

- Cases: 7,446 (735 K, 105 H, 509 L, 1,580 O, 1,501 D, 3,016 W incl. the edge streams: 19–22 waiters, once then
  invalidate, remove across `\n` partitions, KD-1 collisions, stale / wrong ids, reset), 0 unexplained differences on
  rs/rust and rs/llvm; KD-1 3 W cases.
- Mutants: 22, all killed (15 by cases, 7 rejected by the verifier: `limit_21`, `request_limit_gt`, `answer_gen_off`,
  `invalidate_untouched_off` ensures; `media_keep_bad`, `decide_block_skip`, `settle_stale_off` invariants).
- Structure vs hand: 0.

Perf, smoke, loaded (Mac 1-min load 58; 9 rounds, median ns; ratio Pruv / hand):

| Cell | rs/rust ratio | rs/llvm ratio | allocs Pruv / hand |
|---|---|---|---|
| `kinds_of_request` L 100,000 | 0.534 | 1.045 | 67,549 / 67,549 |
| `decide` L 100,000 (up to 6 kinds) | 1.305 | 0.947 | 0 / 0 |
| `settle_plan` M 1,000 tabs × 20 waiters | 1.040 | 1.054 | 1,000 / 1,000 |
| `settle_plan` L 10,000 tabs × 20 waiters | 0.925 | 0.682 | 10,000 / 10,000 |
| `once_key_drop` L 100,000 keys (≤ 200 bytes) | 0.575 | 0.763 | 0 / 0 |

Every cell under 1.5x: smoke only, counted in REMEAS-n.

### Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.0-2.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | decide n=10000 | 1.007 (0.889-1.013) | noise band (over median) |
| rs/rust | decide n=100000 | 1.073 (1.036-1.086) | over hand in every run |
| rs/rust | kinds n=10000 | 0.805 (0.716-0.899) | at or under hand |
| rs/rust | kinds n=100000 | 0.884 (0.874-0.939) | at or under hand |
| rs/rust | oncekey n=10000 | 0.471 (0.448-0.503) | at or under hand |
| rs/rust | oncekey n=100000 | 0.727 (0.712-0.737) | at or under hand |
| rs/rust | settle n=1000 | 0.899 (0.820-1.104) | noise band (under median) |
| rs/rust | settle n=10000 | 1.037 (1.021-1.050) | over hand in every run |
| rs/llvm | decide n=10000 | 0.953 (0.898-1.001) | noise band (under median) |
| rs/llvm | decide n=100000 | 1.041 (1.028-1.076) | over hand in every run |
| rs/llvm | kinds n=10000 | 0.755 (0.713-0.796) | at or under hand |
| rs/llvm | kinds n=100000 | 0.842 (0.821-0.853) | at or under hand |
| rs/llvm | oncekey n=10000 | 0.572 (0.511-0.655) | at or under hand |
| rs/llvm | oncekey n=100000 | 0.782 (0.744-0.813) | at or under hand |
| rs/llvm | settle n=1000 | 0.922 (0.811-0.998) | at or under hand |
| rs/llvm | settle n=10000 | 1.044 (1.012-1.066) | over hand in every run |
