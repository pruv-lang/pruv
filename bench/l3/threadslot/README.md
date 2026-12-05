# LMAP-DF: thread slot and origin names (Lair @ 0db0d8f2)

The record helpers of Lair's `src/logic/records.ts` (`copiedTurn`, `threadSlot`, `summarizesThread`) and the name
helpers of `src/backend/engine-names.ts` (`MODE_BLOCK_KEYS`, the key choice of `modeBlockTitle`, `originLabel`), with
the `src/shared/contracts.ts` tables they read as fns (LMAPAL-G2) and `isRetiredEngine` from `src/logic/engines.ts`.
Hand Rust first (`hand/threadslot.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs
the Lair lines as the judge.

## Pieces (Lair commit 0db0d8f2)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | 472 | `engine_id(k) -> String`, `engine_count()` (copied from bench/l3/mcpusable) |
| same file, `RETIRED_ENGINE_IDS` (empty today) | 475 | `retired_engine_count()` (copied) |
| `src/logic/engines.ts` `isRetiredEngine` | 4-6 | `retired_index(is_string, value) -> i64` (copied unchanged) |
| `src/shared/contracts.ts` `ENGINE_LABELS` | 480 | `engine_label(k) -> String` |
| `src/logic/records.ts` `copiedTurn` | 4 | `copied_turn(has_copied_from, has_imported) -> bool` |
| same file, `threadSlot` | 7-9 | `thread_slot(engine, account: Option<String>) -> String` |
| same file, `summarizesThread` | 15-17 | `summarizes_thread(engine) -> bool` |
| `src/backend/engine-names.ts` `MODE_BLOCK_KEYS` | 10-29 | `mode_block_key_name(key) -> String` (14 keys, key = mode * 7 + slot) |
| same file, `modeBlockTitle` (key choice) | 31-35 | `mode_block_key(mode, tool: Option<String>, kind) -> i64` |
| `src/shared/engine-text.ts` `names.*.retired` | 1229-1230 | `retired_label(name, language) -> String` |
| `src/backend/engine-names.ts` `originLabel`, with `RETIRED_ENGINE_LABELS` (contracts.ts 478), `LAIR_ORIGIN` (482), `names.*.lairOrigin` (engine-text.ts 1229-1230) | 37-40 | `origin_label(id, language) -> String` |

`engine_id`, `engine_count`, `retired_engine_count` and `retired_index` come from bench/l3/mcpusable (LMAP-CB) and are
not ported again; `engine_id` in root.pruv adds one ensures (`len(result) <= 8`), which bounds the pushes in
`thread_slot`. The judge runs 53 lines in 12 pieces, each asserted once against its file at 0db0d8f2, plus two glue
lines (not Lair source): `MODE_NAMES_KO/EN` stubs and the `ENGINE_TEXT = { names: {` wrapper around engine-text.ts
1229-1230 (the table holds 1200 lines of other texts), and `wire` / `wireKo` stubs that keep the key and the params as
given, so the judge reads which key `modeBlockTitle` picked and what it passed (`engineText` 54-58 is a piece).

Port notes:
- Codes: engine = the `ENGINE_IDS` position (codex 0 .. cursor 9); language 0 = `'ko'`, 1 = `'en'`; mode 0 = research,
  1 = plan; kind -1 = undefined, else the `ModeBlockKind` position (checkDelegation 0, writeDelegation 1,
  commandDelegation 2, fileChange 3, commandRun 4, mcpTool 5).
- `copiedTurn` reads two `unknown` fields: the host passes the JS truthiness of each (the cases try absent, undefined,
  null, `''`, a text, 0, 1, an object, false and true).
- `threadSlot`: `account` is `Option<String>`; `Some("")` is falsy in TS and adds no suffix. One owned builder:
  `engine_id(engine)`, then `':'` and the account pushed in place.
- `modeBlockTitle(mode, tool, kind, redact)` returns `{ title, titleI18n }` built by `wire` / `wireKo` with a host
  `redact` callback. The port keeps only the key choice: `mode_block_key` returns the key code and
  `mode_block_key_name(key)` its text. How the host reads it: the tool text is used when the key is a tool key
  (`key % 7 == 0`) and the tool is non-empty; then the params are `{ tool: redact(tool) }`. A tool key with an empty or
  absent tool takes `{ tool: '' }`; a kind key takes no params. The harness rebuilds that and the judge's `redact`
  (`<tool>`) marks it, so the cases check the params too.
- `originLabel`: one walk over a local id table, the label from `engine_label(k)`; then `retired_index` with a local
  `RETIRED_ENGINE_LABELS` table (`'none'` -> `''`) and `retired_label`; then `'lair'` -> the per-language literal;
  else the id unchanged. The retired branch is unreachable today (`retired_index` is always -1), so `retired_label`
  is a pub fn and the `R` cases judge it directly against `N.retired(name)`.
- `REQUEST_MODE_LABELS` and the rest of `engineText` are host text tables, not ported.
- No known differences (no KD rows): every comparison is exact string equality and the texts are concatenations, so
  the port matches the TS byte for byte.

Contracts (z3): `engine_label` length >= 4 and agy's 11; `copied_turn` is the `||`; `thread_slot` length >= 3, <= 8
without a (non-empty) account, else the account's length + 4 or more, `':'` before the suffix and the suffix equal to
the account byte for byte; `summarizes_thread` is `engine == 1`; `mode_block_key` pinned exactly for a non-empty tool,
an empty tool with a kind and an empty tool without one; `retired_label` length is name + 12 (ko) / + 10 (en) with the
name as the prefix; `origin_label` returns ids longer than 8 or shorter than 3 unchanged, `'lair'` -> length 11 (ko) /
17 (en), `'agy'` -> length 11.

## Run

```
python3 bench/l3/threadslot/run.py                  # structure + cases + mutants + perf
python3 bench/l3/threadslot/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/threadslot/run.py --only mutants
python3 bench/l3/threadslot/run.py --only perf [--rounds 21] [--cells 10000,1000000]
```

`cases` needs Node 26 and the Lair checkout (`git show 0db0d8f2:...`), or `--lair-copy DIR` holding the five `src/`
files at 0db0d8f2. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/threadslot/run.py --only cases --lair-copy <copy>'`.

## Results (2026-12-05)

- Structure: 12 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane, seed 1, 4000 random): 4437 cases (C 1, T 538, S 1116, Z 213, M 886, O 1255, R 428), 0
  unexplained differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 15/15 killed (Mac, PC busy): 7 rejected by the verifier (`slot_colon`, `slot_empty`, `copied_or`,
  `kind_plus_one`, `tool_empty`, `lair_literal`, `origin_language`), 8 by cases (`id_name` 112, `label_table` 21,
  `origin_table` 20, `claude_code` 51, `keys_per_mode` runner stop on the entry requires, `key_table` 10,
  `origin_en_text` 13, `retired_suffix` 215).

## Perf (smoke, loaded; smoke only, counted in REMEAS-n)

Mac, load 21-24, 5 rounds, hand and Pruv alternating; ratio = Pruv / hand median. M = 10,000 calls, L = 1,000,000
(origin_label over every id, `'lair'`, `'none'` and unknown ids, both languages; thread_slot over every engine with
none / `''` / two accounts).

| cell | rs/rust | rs/llvm |
|---|---|---|
| origin_label M | 0.923 | 1.251 |
| origin_label L | 0.909 | 1.252 |
| thread_slot M | 1.436 | 1.129 |
| thread_slot L | 1.445 | 1.085 |

All under 1.5x. rs/rust thread_slot allocates more than hand (27972 vs 18132 per M round): the generated entry's
runtime `requires` check on the account length calls `account.clone()` (twice) per call; the body itself is the same
in-place push as hand. Allocations are equal everywhere else.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.6-1.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | origin_label n=10000 | 0.952 (0.946-0.980) | at or under hand |
| rs/rust | thread_slot n=10000 | 1.164 (1.149-1.206) | over hand in every run |
| rs/rust | origin_label n=1000000 | 0.963 (0.934-0.971) | at or under hand |
| rs/rust | thread_slot n=1000000 | 1.167 (1.117-1.206) | over hand in every run |
| rs/llvm | origin_label n=10000 | 1.058 (1.025-1.089) | over hand in every run |
| rs/llvm | thread_slot n=10000 | 0.783 (0.779-0.789) | at or under hand |
| rs/llvm | origin_label n=1000000 | 1.073 (1.020-1.082) | over hand in every run |
| rs/llvm | thread_slot n=1000000 | 0.783 (0.780-0.793) | at or under hand |
