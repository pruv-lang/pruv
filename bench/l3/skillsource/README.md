# LMAP-BZ: official skill source: `isOfficialSkillSource` and the name pick of `catalogTranslation` (Lair @ 653ace14)

Two pure parts of Lair's skill catalog (`src/backend/skill-catalog.ts`):
- `isOfficialSkillSource`: whether a skill path is one of an engine's official (bundled) skill folders;
- the entry pick of `catalogTranslation`: the first catalog entry whose name is asked for, else the first entry, else none.

Hand Rust came first (`hand/skillsource.rs`). Pruv follows with the same 15 fns in the same order (`root.pruv`). The judge is Node running the Lair lines themselves.

## Pieces (Lair commit 653ace14, `src/backend/skill-catalog.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 31-40 | `isOfficialSkillSource(engine, kind, path?)` | `is_official_skill_source(engine: i64, kind: i64, has_path: bool, path: str) -> bool` |
| 32 | `(path ?? '').replace(/\\/g, '/')` | `has_path` (false = `undefined`, the path is then ignored) and `key` (byte 92 read as 47; no new text is built) |
| 34 | claude: `kind === 'plugin' && /\/plugins\/(cache\|marketplaces)\/claude-plugins-official\//` | `official_plugin` (the regex in one pass) on `word_at` |
| 35, 37, 38 | codex / grok / agy `includes` and plain regex tests | `has` on `word_at` |
| — | the engine and kind strings | the codes `engine_claude` 0, `engine_codex` 1, `engine_grok` 2, `engine_agy` 3, `engine_other` 4; `kind_plugin` 0, `kind_system` 1, `kind_other` 2 |
| 22-23 | `if (!list?.length) return undefined;` and `list.find(item => names.includes(item.name)) ?? list[0]!` | `pick_catalog_entry(names: Vec<String>, entry_names: Vec<String>) -> i64`: the entry index, -1 for an empty list; `listed` is `names.includes` |

The host keeps:
- the engine / kind string → code mapping: `claude`, `codex`, `grok`, `agy` and `plugin`, `system` are their codes; every other string (`''`, `Claude`, `kiro`, `system `, ...) maps to the "other" code. The strict `===` of the TS is exactly this map;
- `byHash` (the `Map` from `engine|hash` to the entry list) and `skillDescriptionHash` (sha256 of the text);
- the language field `entry[language]` and the `|| undefined` after it. The port gives the host an entry index, and the host reads the entry.

Port notes:
- Bytes and units: the path is UTF-8 `str`, walked as bytes. Every needle is ASCII and the `\` → `/` replace is per byte, so the byte walk finds what the UTF-16 test finds. No UTF-16 buffer is used. Names are compared whole (`string_eq`), which is the same as `===` on the UTF-16 texts.
- The TS is case-sensitive, also for Windows paths (`C:\Users\Dev\.Claude\...` stays as written). The port keeps that (accident, see the behaviour rows).
- `word_at` and `has` require `len(w) <= 64` (the longest needle is 40 bytes). Hand has no such bound.

## Run

```
python3 bench/l3/skillsource/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/skillsource/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/skillsource/run.py --only perf               # M and L cells vs hand (11 rounds)
```

`cases` needs Node 26 and the Lair checkout (`git show 653ace14:src/backend/skill-catalog.ts`), or `--lair-copy DIR` holding that file at that commit. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc` (via `bench/l3/supervisor/common.py`). Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 12 lines in 2 ranges (22-23 and 31-40). Each range is asserted against the file at 653ace14 by line number, first line and sha256 prefix. One glue fn gives l22-23 their free names: `pickGlue(names, entryNames)` builds `list` as `{ name }` items and returns `list.indexOf(entry)` (`undefined` → -1). `byHash`, `node:crypto` and the catalog JSON are never loaded.

Case kinds: C (the codes), S (engine, kind, has_path, path → 0 / 1; the path is passed to the port even when has_path is 0), N (names, entry names → index).

Perf cells:
- source: `is_official_skill_source` over rows of (engine, kind, path). The paths come from 4 homes (one Windows, written with `\`) and 16 folders over every engine: the official folders and near misses one byte off (`claude-plugins-officia1`, `.systen`, `bundled/skill/`, `builtin/skill/`, ...). M is 100 paths ×2000, L is 100,000 paths ×2.
- pick: `pick_catalog_entry` with n names and n entry names of the same length that differ in the last byte, and the one match at the last entry (n² name compares). M is 5 × 5 ×100,000, L is 1000 × 1000 ×2.

## TS behaviour rows (no known differences)

There is no KD. The port matches the TS on every case, and there is no spec copy.

| row | kind | what | kept as |
|---|---|---|---|
| B-1 | intent | `path` missing (`undefined`) counts as `''`: only codex + `system` is then official | `has_path` false |
| B-2 | intent | `\` is read as `/`, so Windows paths match | `key` |
| B-3 | accident | the tests are case-sensitive, also on Windows (`\.Claude\`, `\Bundled\`) | kept: byte compare |
| B-4 | accident | grok needs `/bundled/skills/` and (`/.grok/` or `/engine-homes/grok/`) anywhere in the path, in any order (`/bundled/skills/.grok/` passes) | kept: two independent `has` |
| B-5 | intent | codex with kind `system` is official whatever the path | kept |
| B-6 | intent | an empty entry list gives `undefined`; with no asked name in the list the first entry is used | -1 / 0 |
| B-7 | accident | a name given twice, or an entry name given twice: the first entry wins | kept: first index |

## Results (2026-12-04)

- Source: 12 lines in 2 ranges match 653ace14 (number, first line, hash).
- Cases (Mac): 8752 in total: S 7936, N 815, C 1. They are boundary pins plus 4000 random cases (seed 1). The judge gives S=1 540 times and S=0 7396 times. N covers -1, 0 and indexes 1-5.
  - The pins cover: every engine and the near-miss engine and kind strings (`Claude`, `CODEX`, `grok `, `''`, `system `, `Plugin`); `has_path` 0 and 1 for each; every official folder with `/`, with `\` and mixed; near misses (a missing first or last `/`, one letter off, the wrong case, an extra folder in between, `//`); homes with Korean, emoji and UNC paths; empty and duplicate name lists, Korean and emoji names.
  - rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust): 18 of 18 killed (see `run.py` MUTANTS).
  - Rejected by `ensures`: key_none, has_last, plugin_cache, has_path_off, claude_kind, codex_kind, codex_dir, grok_and, agy_dir, other_true, pick_empty, pick_fallback. Rejected by `index_oob`: word_short. Rejected by `invariant_entry`: plugin_skip_first.
  - Detected by the cases: plugin_market (34), grok_or (29), pick_skip_first (26), listed_first (64).
  - `at + 9 < hi` in `official_plugin` is an equivalent mutant (at `at + 9 == hi` the word after `/plugins/` cannot fit), so the start offset is mutated instead.
- Structure: 15 fns in root.pruv and 15 in hand, with the same names in the same order. Diff 0.

### Perf (PC Linux lane, `work/gate/linuxrun.sh`, 60% cap; 11 rounds; median; ratio = Pruv / hand)

Hand and Pruv are timed in alternation, round by round. Allocations are 0 per round in every cell, for both.

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| source | 0.616 | 0.768 | 0.490 | 0.693 |
| pick | **1.131** | **1.103** | **1.220** | **1.058** |

- source: Pruv is faster than hand. The cause was not looked into (likely the bounds checks on hand's `&[u8]` index in `word_at`).
- pick over 1.05 on both back ends: `listed` compares through `string_eq(vec_get::<String>(names, i), name)`, while hand compares `names[i] == name`. Open; one run only (the perf ran before the helper contracts were added, and contracts do not change the code).

## Gaps

- LMAPAL-G2: the codes as fns.
- `string_eq` cannot be used in a contract, so `listed` and `pick_catalog_entry` cannot pin a match (only the empty list, the range and the no-names case). The cases cover it (listed_first and pick_skip_first are detected).
- An i64 fn with an `if` cannot be expanded in a contract, so `word_at`'s contract spells `key` out.
- The pick ratio above (string_eq through `vec_get`).

## Contracts

- Codes: exact.
- `key`: exact (92 → 47, every other byte kept).
- `word_at`: exact both ways: true iff `at + len(w) <= hi` and every byte of `w` equals the path byte read through `key`.
- `has`: a match needs `len(w) <= hi`; an empty `w` gives true. `official_plugin`: a match needs at least 39 bytes.
- `is_official_skill_source`: an engine outside 0-3 gives false; codex + system gives true; without a path the result is exactly codex + system; claude with a kind other than plugin gives false; a true result needs at least 39 (claude), 16 (codex without system), 16 (grok) or 40 (agy) path bytes.
- `listed`: an empty list gives false.
- `pick_catalog_entry`: -1 exactly for an empty entry list; else 0 ≤ result < len; with no names, 0.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick cell=L | 0.901 (0.857-0.917) | at or under hand |
| rs/rust | source cell=L | 0.765 (0.718-0.772) | at or under hand |
| rs/rust | pick cell=M | 0.931 (0.885-0.946) | at or under hand |
| rs/rust | source cell=M | 0.548 (0.516-0.554) | at or under hand |
| rs/llvm | pick cell=L | 1.001 (0.977-1.094) | noise band (over median) |
| rs/llvm | source cell=L | 0.732 (0.700-0.743) | at or under hand |
| rs/llvm | pick cell=M | 1.080 (1.054-1.141) | over hand in every run |
| rs/llvm | source cell=M | 0.495 (0.491-0.501) | at or under hand |
