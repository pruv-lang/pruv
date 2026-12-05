# LMAP-EM — site permissions, decision half (Lair `site-permissions.ts`)

Lair commit `590e20c4`.

| Piece | Lair file:line | Here |
|---|---|---|
| `WAITING_LIMIT` | `src/desktop/browser/site-permissions.ts:14` | `pub fn waiting_limit() -> i64` (20) |
| the kind table, `isKind` | `src/shared/preview-tab.ts:172`, `site-permissions.ts:19` | `pub fn kind_of_name(name: str) -> i64` (codes 0..5 in table order, -1 = not a kind) |
| `kindsOfRequest` | `site-permissions.ts:22-36` | `pub fn kinds_of_request(permission: str, media: Vec<String>) -> Vec<i64>` (empty = `null`) |
| `kindOfCheck` | `site-permissions.ts:39-42` | `pub fn kind_of_check(permission: str, media: str, has_media: bool) -> i64` (-1 = `null`) |
| the store load filter | `site-permissions.ts:66-72` | `pub fn load_ok(version_is_1, entries_is_array) -> bool`, `pub fn row_ok(partition_is_str, origin_is_str, kind: str, value: str) -> i64` (0 drop, 1 allow, 2 block) |
| broker `decide` | `site-permissions.ts:159-169` | `pub fn decide(stored: [i64], once_gen: [i64], at_gen: i64) -> i64` (0 allow, -1 block, > 0 ask: bit i = kinds[i] undecided) |
| `askKey` equality | `site-permissions.ts:170` | private `ask_matches(...)` (field compares, KD-1) |
| `settle` | `site-permissions.ts:181-203` | `pub fn settle_plan(...) -> Vec<i64>` (per waiter -2 stale or its decide code; last = 0 clear, 1 keep, 2 new prompt for the head) |
| `request` | `site-permissions.ts:207-217` | `pub fn request_code(decision, waiting) -> i64` (0 false, 1 true, 2 refused at the limit, 3 enqueue + settle) |
| `answer` | `site-permissions.ts:218-240` | `pub fn answer_code(...) -> i64` (0 stale / wrong id, 1 allow, 2 block, 3 once, 4 dismiss), `pub fn dismiss_plan(...) -> Vec<i64>` (per waiter 1 refuse / 0 keep) |
| `invalidate` | `site-permissions.ts:249-261` | `pub fn invalidate_plan(partitions, partition, has_prompt, prompt_partition) -> Vec<i64>` (per waiter 1 refuse / 0 keep; last = -1 untouched, 0 prompt kept, 1 prompt dropped) |
| `remove`'s once-mark test | `site-permissions.ts:269-272` | `pub fn once_key_drop(key, partition, origin, kind) -> bool` (`eq_range` on the key, no built prefix / suffix) |

Not ported (host): the store (`Map` rows, file read / write, `keyOf`), the `once` / `queues` / `generations` Maps,
waiter and prompt objects, callbacks and `callOnce`, `randomUUID`, `deps.changed` / `deps.log`, `reset` (no decision
left once the maps are host state: refuse every waiter, `changed` iff a prompt), `prompt(tabId)`, `allowed` (`decide == 0`).
The host passes looked-up values in: per request kind the stored value (0 none / 1 allow / 2 block) and the once mark
(-1 none, else its generation), per waiter the partition generation, kinds flattened with `starts` offsets.

Files: `hand/siteperm.rs` (hand Rust, written first), `root.pruv` (the port, same fns in the same order and the same
loops / ifs / pushes), `harness.rs` (cases + perf; plays the broker host in Lair's order), `judge.mjs` (Node judge on
the exact Lair lines), `run.py` (runner), `pruv.json`. No callees from other pieces.

Contracts pin: `waiting_limit` = 20; the code ranges of `kind_of_name` / `media_kind` / `request_kind` /
`kind_of_check` / `row_ok` / `answer_code`; `kinds_of_request` at most `len(media) + 1` kinds, each 0..5;
`decide` empty -> 0, a leading block -> -1, never below -1; `settle_plan` / `dismiss_plan` / `invalidate_plan` lengths
and code ranges, a stale waiter (`waiter_gen != part_gen`) -> -2, an empty queue -> -1 untouched; `request_code` all
four cases at 20; `answer_code` no prompt or an old generation -> 0; `once_key_drop` false when the key is too short.
`decide`'s mask bound (`mask < 2^len`) is not in the contract (the solver gives up on the shift); cases and mutants pin it.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `askKey` joins partition, origin and kinds with `\n`, so a partition or origin holding `\n` collides (`a` + `b\no1` vs `a\nb` + `o1`): dismiss refuses the other waiter, and settle keeps a prompt of the other request | field equality (partition, origin, undecided kinds) as hand Rust compares a prompt struct; spec judge `askKey` = `JSON.stringify([partition, origin, kinds])` | accident |

`spec.ts` is the Lair copy with KD-1; run.py counts the cases where `ts != spec` and compares both lanes against `spec`.
Store keys (`keyOf`) and once keys collide the same way; they are host maps here (the harness keys by tuple, the judge's
fake store by JSON), and `once_key_drop` keeps the TS prefix / suffix test byte for byte. Input domain: UTF-8 strings.

## How to run

```
python3 bench/l3/siteperm/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at 590e20c4)
python3 bench/l3/siteperm/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/siteperm/run.py --lair-copy DIR    # DIR/src/desktop/browser/site-permissions.ts and DIR/src/shared/preview-tab.ts at 590e20c4
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/siteperm/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. `run.py` asserts each Lair block occurs exactly once, writes `work/lair/perm.ts`
(the blocks plus type aliases, a counting `randomUUID` and wrappers `loadRows`, `makeDecide`, `onceKeyDrop`) and
`spec.ts`, runs `judge.mjs` and compares every case line on rs/rust and rs/llvm.

## Entries

Case lines (`x<hex>` = UTF-8 hex): `K` kindsOfRequest, `H` kindOfCheck, `L` the load filter over raw JSON (flags
computed in Python), `O` once_key_drop, `D` decide over 0..6 kinds, `W` a broker op stream (`q` request, `c` allowed,
`a` answer, `r` reset, `i` invalidate, `x` remove, `p` prompt) logged as `Q-`, `R<op>:<0|1>`, `H-`, `A<0|1>`,
`N<0|1>`, `X<0|1>`, `P_` / `P<id>:<origin hex>:<kinds>`, `G<tab>`.

## Results (2026-12-05, Mac)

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

## Perf (PC Linux, REMEAS-3, K=5)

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
