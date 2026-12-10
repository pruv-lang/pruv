# LMAP-DF: thread slot and origin names (Lair @ dc75b4738)

The record helpers of Lair's `src/logic/records.ts` (`copiedTurn`, `threadSlot`, `summarizesThread`) and the name
helpers of `src/backend/engine-names.ts` (`MODE_BLOCK_KEYS`, the key choice of `modeBlockTitle`, `originLabel`), with
the `src/shared/contracts.ts` tables they read as fns and `isRetiredEngine` from `src/logic/engines.ts`.
Hand Rust first (`hand/threadslot.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs
the Lair lines as the judge. LMAP-AAF (2026-12-10) re-pinned from 0db0d8f2 to dc75b47387aa08588e86098859d61bbf3e1d59a4 (no output change) and
re-shaped the port with enums.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | 466 | `enum Engine`, `engine_id(e) -> str` (static view) |
| `src/logic/engines.ts` `isRetiredEngine`, with `RETIRED_ENGINE_IDS` (contracts.ts 469, empty today) | 4-6 | `retired_index(id: Option<String>) -> Option<usize>` over `retired_position(value: str)` |
| `src/shared/contracts.ts` `ENGINE_LABELS` | 474 | `engine_label(e) -> str` (static view) |
| `src/backend/engine-names.ts` `originLabel` (id test) | 39 | `engine_of(id: str) -> Option<Engine>` |
| `src/logic/records.ts` `copiedTurn` | 4 | `copied_turn(has_copied_from, has_imported) -> bool` |
| same file, `threadSlot` | 7-9 | `thread_slot(engine: Engine, account: Option<String>) -> String` |
| same file, `summarizesThread` | 15-17 | `summarizes_thread(engine: Engine) -> bool` |
| `src/backend/engine-names.ts` `MODE_BLOCK_KEYS` | 10-29 | `enum ModeBlockKey`, `mode_block_key_name(key) -> str` |
| same file, `modeBlockTitle` (key choice) | 31-35 | `mode_block_key(mode: Mode, tool: Option<String>, kind: Option<BlockKind>) -> ModeBlockKey` |
| `src/shared/engine-text.ts` `names.*.retired` | 1368-1369 | `retired_label(name, language: Language) -> String` |
| `src/backend/engine-names.ts` `originLabel`, with `RETIRED_ENGINE_LABELS` (contracts.ts 472), `LAIR_ORIGIN` (476), `names.*.lairOrigin` (engine-text.ts 1368-1369) | 37-40 | `origin_label(id: str, language: Language) -> String` |

The folder no longer copies `engine_id` / `retired_index` from bench/l3/mcpusable (LMAP-CB): its own enum fns replace
them. The judge runs 53 lines in 12 ranges, each cut from the pinned file by line number after a sha256 check
(`RANGES` in run.py; no Lair text is committed here), plus two glue strings (not Lair source): `MODE_NAMES_KO/EN`
stubs with the `ENGINE_TEXT = { names: {` wrapper around engine-text.ts 1368-1369, and `wire` / `wireKo` stubs that
keep the key and the params as given, so the judge reads which key `modeBlockTitle` picked and what it passed
(`engineText` 54-58 is a range).

Port notes:
- Types: `Engine` (the `ENGINE_IDS` order), `Language { Ko, En }`, `Mode { Research, Plan }`, `BlockKind` (the
  `ModeBlockKind` order), `ModeBlockKey` (per mode the tool key and the six kind keys). An absent `kind`, `account` or
  `tool` is `None`. Integer codes exist only in the case lines and are decoded in harness.rs.
- `copiedTurn` reads two `unknown` fields: the host passes the JS truthiness of each (the cases try absent, undefined,
  null, `''`, a text, 0, 1, an object, false and true).
- `threadSlot`: `account` is `Option<String>` (`&Option<String>` in the binding on both back ends, and in hand);
  `Some("")` is falsy in TS and adds no suffix.
- `modeBlockTitle(mode, tool, kind, redact)` returns `{ title, titleI18n }` built by `wire` / `wireKo` with a host
  `redact` callback. The port keeps only the key choice. How the host reads it: for `ResearchTool` / `PlanTool` the
  params are `{ tool: redact(tool) }` when the tool is non-empty, else `{ tool: '' }`; a kind key takes no params.
  The harness rebuilds that and the judge's `redact` (`<tool>`) marks it, so the cases check the params too.
- `originLabel`: `engine_of` then `engine_label`; then `retired_position` (the walk of `retired_index`, split out so
  that a borrowed id needs no `String`) with an empty `RETIRED_ENGINE_LABELS` table and `retired_label`; then `'lair'`;
  else the id unchanged. The retired branch is unreachable today, so the `R` cases judge `retired_label` directly and
  check that `retired_index` returns `None` for the name.
- `engine_of` is the one language-forced difference from hand: Pruv has no `match` on text (SPEC R-6u-8), so hand's
  `match id` is a `string_eq` chain with the same pairs in the same order (the structure check compares them).
- `REQUEST_MODE_LABELS` and the rest of `engineText` are host text tables, not ported.
- No known differences (no KD rows).

Contracts (z3): `engine_id` length 3..8; `engine_label` length 4..14 and agy's 11; `engine_of` is `None` outside
lengths 3..8 and for `'lair'`, `Agy` for `'agy'`; `retired_index` is `None`; `copied_turn` is the `||`; `thread_slot`
length >= 3, <= 8 without a (non-empty) account, else the account's length + 4 or more, `':'` before the suffix and the
suffix equal to the account byte for byte; `summarizes_thread` is `engine == Engine::Claude`; `mode_block_key` pinned
for every mode, tool and kind; `retired_label` length is name + 12 (ko) / + 10 (en) with the name as the prefix;
`origin_label` returns ids longer than 8 or shorter than 3 unchanged, `'lair'` -> length 11 (ko) / 17 (en), `'agy'` ->
length 11.

## Run

```
python3 bench/l3/threadslot/run.py                    # structure + cases + mutants + perf
python3 bench/l3/threadslot/run.py --only structure
python3 bench/l3/threadslot/run.py --only cases       # judged cases on rs/rust and rs/llvm
python3 bench/l3/threadslot/run.py --only mutants
python3 bench/l3/threadslot/run.py --only perf [--rounds 21] [--cells 10000,1000000]
```

`cases` needs Node 26 and the Lair checkout (`$LAIR_REPO`, default `~/Projects/lair`; `git show dc75b4738:...`), or
`--lair-copy DIR` holding the five `src/` files at dc75b4738.

## Results (2026-12-10, LMAP-AAF, tree based on main 7e6fc6ef)

- Structure: 5 types and 12 fns in root.pruv and hand, same names, variants and order, same loop / owned-text / push
  counts per fn (diff 0). One language-forced difference: `engine_of` (GAPS LMAPAAF-G1).
- Cases (seed 1, 4000 random; Mac and PC WSL): 5051 = 4437 boundary + random + 614 fixed (C 1, T 538, S 1222, Z 213,
  M 1038, O 1509, R 530), 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv. No KD rows.
- Mutants 18/18 killed (PC WSL): 11 rejected by the verifier (`slot_colon`, `slot_empty`, `claude_code`, `copied_or`,
  `keys_per_mode`, `kind_plus_one`, `tool_empty`, `lair_literal`, `origin_language`, `retired_none`, `tool_present`),
  7 by cases (`id_name` 122, `label_table` 21, `origin_table` 21, `key_table` 13, `origin_en_text` 13,
  `retired_suffix` 266, `engine_of_swap` 39).

## Perf (smoke, PC WSL, main 7e6fc6ef, 11 rounds; counted perf is REMEAS-n's job)

Hand and Pruv alternating, ratio = Pruv / hand median. Allocations are equal in every cell (origin_label 9565 per M
round, thread_slot 18132) and so is the peak heap (256 bytes).

| cell | rs/rust | rs/llvm |
|---|---|---|
| origin_label M | 0.963 | 1.077 |
| origin_label L | 0.962 | 1.035 |
| thread_slot M | 0.976 | 0.979 |
| thread_slot L | 1.009 | 0.996 |

The extra `account.clone()` of the old rs/rust entry (LMAPDF-M1) is gone: the generated entry checks the `requires`
through `account.as_ref()`.

## Perf history: 0db0d8f2, i64-code shape (smoke, loaded)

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

## Perf history: 0db0d8f2, i64-code shape (PC Linux, REMEAS-3, K=5)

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
