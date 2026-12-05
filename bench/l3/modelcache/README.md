# LMAP-DY — engine model cache decisions (Lair `engine-model-cache.ts`)

Lair commit `b64726c5`.

| Piece | Lair file:line | Here |
|---|---|---|
| `modelKey` | `src/backend/engine-model-cache.ts:18` | `pub fn model_key(engine: str, account: Option<String>) -> String` |
| `key.indexOf(':')` / `key.slice(at + 1)` (`load`, `forgetAccount`) | `:70`, `:90` | `pub fn account_start(key: str) -> i64` |
| `readSaved` (accept test) | `:22` | `pub fn row_ok(n_models: i64, id_text: [i64], label_text: [i64]) -> bool` |
| `load` (remove / keep / skip per stored row) | `:60` | `pub fn load_plan(keys: Vec<String>, row_ok: [i64], known: Vec<String>) -> Vec<i64>` + `fn key_plan`, `fn known_id` |
| `forgetAccount` | `:88` | `pub fn forget_plan(keys: Vec<String>, account: str) -> Vec<i64>` + `fn of_account`, `fn same_account` |
| `remember` (same-list skip) | `:41` | `pub fn same_list(before: str, after: str) -> bool` |
| `aiSource` `modelsSource` | `:104` | `pub fn ai_source(engine: str, models_len: i64, showing: Vec<String>) -> i64` |
| `aiSource` `savedAccounts` | `:103` | `pub fn saved_accounts(engine: str, showing: Vec<String>) -> Vec<String>` + `fn engine_account`, `fn engine_part` |

Code fns: `plan_remove()` 0, `plan_keep()` 1, `plan_skip()` 2; `source_reported()` 0, `source_saved()` 1,
`source_fallback()` 2.

Not ported (host): the `saved` Map and `showingSaved` Set themselves, the store calls and their `try / catch`, the `loaded`
flag, `checkedAt` (`new Date().toISOString()`), `version` / `checkedAt` read-back of `readSaved`, the `EngineInfo`
spreads of `withSaved` / `applied`, and `JSON.stringify` (the host already builds the stored text).

Files: `hand/modelcache.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases + perf),
`judge.mjs` (Node judge on the Lair file), `run.py` (runner), `pruv.json`.

## Entries

- `model_key(engine, account)`: `engine:account`, or a copy of `engine` when the account is `None` or empty (the TS falsy
  test). Rust surface `&Option<String>`.
- `account_start(key)`: the byte after the first `:` (where the account part starts), or -1. `:` is ASCII, so the byte
  cut is the same text as the UTF-16 `slice`.
- `row_ok(n_models, id_text, label_text)`: the host reads the stored `unknown` value: `n_models` = the length of
  `value.models` when it is an array (0 otherwise), and per model 1 when it is a non-null object with a string `id` /
  `label`. True when `n_models > 0` and every flag is 1.
- `load_plan(keys, row_ok, known)`: keys in the Map order; per key 0 remove (an account part that is not a known id), 1
  keep (the row is accepted), 2 skip (not accepted). `known` goes into a local `HashSet<String>` of owned copies
  (LG-SET-1); membership by the borrowed cut.
- `forget_plan(keys, account)`: the indices of the keys whose account part equals `account`, increasing.
- `same_list(before, after)`: byte equality of the two JSON texts.
- `ai_source(engine, models_len, showing)`: `models_len` = `models?.length` (0 for undefined); `showing` is the
  showing-saved set in its order. 2 when `models_len <= 0`, 1 when `engine` itself is in `showing`, else 0.
- `saved_accounts(engine, showing)`: the account parts of the `engine:`-prefixed entries, in order (the host leaves the
  field out when the list is empty).

Contracts pin: `model_key` length and every byte (both branches); `account_start` -1 iff no `:`, else the first `:`;
`row_ok` exactly; `load_plan` length = keys, codes 0..2, keep only for accepted rows and skip only for rejected ones;
`same_list` = equal length and bytes; `engine_account` exactly (length, prefix bytes, `:`); `engine_part` length and
bytes; `ai_source` fallback iff `models_len <= 0`, reported for an empty `showing`. `forget_plan` / `saved_accounts`
pin length, range and order only: `Vec<String>` elements cannot be read in a contract (LMAPDK-C1), so their always-empty
mutants (`forget_empty`, `saved_empty`) are killed by cases.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| I-1 | `accountId ? .. : engine`: an empty account id is the default account key | same | intent |
| I-2 | the first `:` splits the account part (`a:b:c` -> account `b:c`) | same | intent |
| I-3 | `load` removes a row with an unknown account part before reading it, so a bad row with an unknown account is removed, not skipped | same (remove checked first) | intent |
| A-1 | a stored `engine:` key (empty account) yields `""` in `savedAccounts`, and `forgetAccount('')` removes it | same | accident, kept (no difference) |
| A-2 | texts are JS strings; lone surrogates are possible in TS | UTF-8 `str` at the host boundary | input domain: no lone surrogates |

No known difference: `spec.ts` is the same text as `cache.ts` (the Lair file without its `import type` line); run.py
still counts `ts != spec` per kind (0).

## How to run

```
python3 bench/l3/modelcache/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at b64726c5)
python3 bench/l3/modelcache/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/modelcache/run.py --lair-copy DIR    # DIR/src/backend/engine-model-cache.ts as it is at b64726c5
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/modelcache/run.py --only cases
--lair-copy <copy inside the tree>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS`. run.py asserts
the `import type` line occurs once, writes `work/lair/cache.ts` and `spec.ts`, runs `judge.mjs` with `TZ=UTC` and
compares every case line on rs/rust and rs/llvm.

## Results (2026-12-05)

- Cases (PC Linux lane and Mac): 3,311 (497 K, 578 S, 445 O, 412 L, 440 F, 423 Q, 516 A; 1,229 removed keys in L, 169 F
  with a removal, 268 A with saved accounts), 0 unexplained differences on rs/rust and rs/llvm; no known difference.
- Mutants (PC Linux lane): 15, all killed (6 by cases: `load_known_flip`, `load_no_ids`, `forget_empty`,
  `forget_any_account`, `source_prefix`, `saved_empty`; 9 rejected by the verifier: `key_empty_account`,
  `start_at_colon`, `row_zero_models`, `load_ok_nonzero`, `same_list_len`, `engine_no_colon`, `source_zero`,
  `saved_keep_colon` ensures; `row_and` invariant).
- Structure vs hand: 0 (same fns in the same order; per fn the same loops, set inserts, output pushes).

Perf, smoke, loaded (Mac 1-min load 47; 9 rounds, median ns; ratio Pruv / hand; allocs per round Pruv / hand):

| Cell | rs/rust ratio | rs/llvm ratio | rs/rust allocs | rs/llvm allocs |
|---|---|---|---|---|
| `load_plan` M 1,000 | 0.963 | 1.039 | 1,011 / 1,011 | 1,996 / 1,011 |
| `load_plan` L 100,000 | 1.015 | 1.028 | 1,011 / 1,011 | 1,996 / 1,011 |
| `saved_accounts` M 1,000 | 0.980 | 1.124 | 262 / 262 | 262 / 262 |
| `saved_accounts` L 100,000 | 0.995 | 0.609 | 24,923 / 24,923 | 24,923 / 24,923 |

Every cell is under 1.5x: smoke only, counted in REMEAS-2. On rs/llvm `load_plan` makes about one extra allocation per
known id: the `HashSet<String>` is the native string table, one node per new key (LMAPDJ-M1); the time stays near hand.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 0.9-0.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | load n=1000 | 0.977 (0.965-0.982) | at or under hand |
| rs/rust | saved n=1000 | 0.909 (0.880-0.968) | at or under hand |
| rs/rust | load n=100000 | 0.968 (0.962-0.989) | at or under hand |
| rs/rust | saved n=100000 | 0.963 (0.939-0.985) | at or under hand |
| rs/llvm | load n=1000 | 1.432 (1.389-1.500) | over hand in every run |
| rs/llvm | saved n=1000 | 1.088 (1.021-1.320) | over hand in every run |
| rs/llvm | load n=100000 | 0.838 (0.838-0.881) | at or under hand |
| rs/llvm | saved n=100000 | 1.103 (1.089-1.133) | over hand in every run |
