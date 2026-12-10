# bench/l3/enginesrc (LMAP-BH, re-ported in Rust shape by LMAP-ADJ)

Engine source helpers: how Lair compares host paths (`norm` / `inside` / `contains` / `same` / `unsetOr`), finds the
npm package root and the Homebrew Caskroom cask an engine binary resolves into (`npmRoot`, `brewCask`), quotes a path for
a shell line (`quoteForCommand`) and reads the `[cli]` part of a Grok `config.toml` (`parseGrokCli`). This piece ports
the pure parts of Lair `src/backend/engine-source.ts` at commit **dc75b4738**, hand Rust first, then Pruv in the same
structure.

| file | what |
|---|---|
| `hand/enginesrc.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 31 fns and 5 types in the same order |
| `judge.mjs` | Node judge: runs the Lair lines and the KD copies (`lair.ts`, `kd3.ts`, `kd1.ts`, `spec.ts`) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv (`@SOL@`, `@HAND@`, `@BY@` slots) |
| `run.py` | structure check, source ranges, cases (rs/rust + rs/llvm), mutants, perf |

## Pieces (Lair dc75b4738, `src/backend/engine-source.ts`)

93 lines in 10 ranges, cut by number by run.py (full sha256 of each range asserted in `RANGES`) into the judge's
`lair.ts`. No Lair text is stored in this folder.

| lines | sha256 (first 16) | TS | Pruv entry | result |
|---|---|---|---|---|
| 65-76 | `c62d535b13d74185` | `NPM_PACKAGES` | `npm_scope` / `npm_name` (private, `EngineId`) | str |
| 84-88 | `20fc8531b0de1838` | `norm` | `norm(path, win)` | String |
| 90-92 | `d215702f6259ae81` | `inside` | `inside(path, folder, win)` | bool |
| 94-96 | `384fd09fd5bdc464` | `contains` | `contains(path, piece, win)` | bool |
| 98-100 | `3cf596f8540b1648` | `same` | `same(a, b, win)` | bool |
| 102-106 | `561ed59a1642275e` | `unsetOr` | `unset_or(Option<String>, fallback, win)` | bool |
| 117-134 | `b9e23f4205c18355` | `npmRoot` | `npm_root(real, EngineId, win)` | `Option<NpmRoot>` |
| 136-145 | `4c1852bece5f1626` | `brewCask` | `brew_cask(real, EngineId, win)` | `Option<BrewCask>` |
| 147-151 | `47b5c17c0688fce4` | `quoteForCommand` | `quote_for_command(text, win)` | String |
| 180-208 | `835a647b02bcd700` | `parseGrokCli` | `parse_grok_cli(text)` | `GrokCli { installer, channel, ambiguous }` |

- `EngineId` is a fieldless enum in `NPM_PACKAGES` order; only the harness maps the judge's numbers to it.
- `NPM_PACKAGES` and the cask names are fns with a `match` (no `[str]` / `Option<str>` tables: LMAPCB-G1 / LMAPAAE-G1).
- Absent `installer` / `channel` are `None`; an absent `ambiguous` is `false`.
- Not ported (host IO or out of scope): `pathWith` (string-keyed env map, LG-16), the `guide` / `officialCommand` text,
  the Grok record readers, `classify` / `resolve` and every fs / which / spawn call.

Every text entry requires `len(text) < 2^30` (MAX_TEXT). Contracts pin the boundaries: `norm` never grows the text,
`quote_for_command` keeps a plain text as is and otherwise opens with the quote of the platform, `npm_root` /
`brew_cask` give slices of the input when present (`modules` at least 5 bytes shorter than `root`), `unset_or(None)` is
true, and the byte helpers (`lower`, `key`, `trim_*`, `index_of`, `word_at`, `plain_byte`, ...) are pinned exactly.
Per-engine contracts use `is_variant(engine, EngineId::X)`: which engines have an npm scope / name, the cask count of
each, and that `npm_root` / `brew_cask` give `None` for an engine without a package / cask.

Spellings that differ from the hand because of the language (structure check: 0 differences over fns, types and loop
counts): `take rec` where the hand has `mut rec`; `str` where the hand reads `&[u8]`; body guards the hand does not need
(`is_char_boundary` before `subview` in `unset_or` / `npm_root` / `brew_cask` / `cli_line`, `at < len(real)` in
`brew_cask`, `e > hi` in `cli_line`, `end < start || end > n` in `parse_grok_cli`); `is_set` is a fn in both because a
`match` on a record's `Option<String>` field would move it.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --cells ...
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/engine-source.ts at dc75b4738
# PC Linux lane (the copy must sit inside the tree, untracked):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'python3 bench/l3/enginesrc/run.py --only perf --lair-copy <copy inside the tree>'
```

Cases (seed 1, `--random 4000`): pinned boundaries (paths with `/` runs, `\`, drive letters, upper case, `İ` / `K` /
NBSP / U+2028; npm and Caskroom paths for every engine; quote texts with `'` / `"` / `\`; Grok configs with headers,
quoted keys, comments, `cli.channel`, `cli = {`, `\r`, unreadable values) plus random texts, each on Linux and Windows:
33624 generated cases, plus 165 fixed ones (`fixed_cases` in run.py: empty and root paths, path equal to the folder,
`undefined` / empty / blank values, every engine, no / two `node_modules`, small Grok configs and one of exactly 1 MiB).

## Known differences (judged by the spec column)

The judge runs four columns. `lair.ts` is the exact source; each next column fixes one row, and a case where two columns
differ is judged by the row between them. The port follows `spec.ts`.

| row | TS | port | where |
|---|---|---|---|
| KD-3 | `toLowerCase()` of `İ` (U+0130) gives 2 UTF-16 units (`i̇`), so `npmRoot` / `brewCask` read offsets in the lowered text and slice the original at them: the slice shifts by one unit per `İ` before the match (a Lair bug) | lower case keeps every offset, the slice is at the match | R 236, N 25, B 12 |
| KD-1 | `trim()` and `\s` take Unicode white space (NBSP, U+2028, U+3000, BOM, ...) | ASCII white space only (`\t \n \v \f \r` and space) | G 75, U 71 |
| KD-2 | `toLowerCase()` folds every script (`K` Kelvin sign -> `k`, `Ä` -> `ä`, ...) | A-Z only | R 32, N 31, B 5, C 4, S 3 |

The judge's tests of `parseGrokCli` assert the exact Lair results for `a b  # c`, `"x" # y`, `'x'trail` and `channel =`
inside `[cli]` (ambiguous where the value does not read).

## Results (LMAP-ADJ, 2026-12-11)

- Structure: 31 fns and 5 types, 0 differences.
- Source: 93 lines in 10 ranges at dc75b4738; `lair.ts`, `kd3.ts`, `kd1.ts`, `spec.ts` are byte-equal to the ones the
  7afd7290 pin made.
- Cases: 33789 (33624 generated + 165 fixed) on rs/rust and rs/llvm (Mac): **0 unexplained differences**; TS != spec
  cells all judged by the KD rows (counts above include the fixed cases).
- Mutants (rs/rust, Mac): **47/47** — 29 detected by cases, 18 rejected by the verifier. New in LMAP-ADJ: `scope_swap`, `chan_twice`.
- Perf smoke (PC Linux WSL, 41 rounds; ratio = Pruv / hand): every time cell under 1.0x on both back ends; allocations
  and peak heap equal in every cell; max RSS within 8 KB of hand (rows LMAPADJ-P1 in the main tree's GAPS list).
  LMAPBH-P1 (rs/llvm `npmRoot`) and LMAPBH-P2 (rs/rust `contains`) no longer show.

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| norm (10 / 10,000 paths) | 0.765 | 0.778 | 0.876 | 0.881 |
| inside | 0.777 | 0.790 | 0.886 | 0.874 |
| contains | 0.815 | 0.822 | 0.835 | 0.836 |
| same | 0.755 | 0.773 | 0.839 | 0.823 |
| npmRoot (200 B / 64 KB) | 0.869 | 0.741 | 0.711 | 0.719 |
| brewCask (200 B / 64 KB) | 0.911 | 0.897 | 0.680 | 0.596 |
| parseGrokCli (4 KB / 1 MB) | 0.797 | 0.788 | 0.932 | 0.909 |

## Gaps

- LMAPAH-G1 / LMAPK-N1 lifted (PLAN-207): the record results are returned as `Option<NpmRoot>`, `Option<BrewCask>` and
  `GrokCli`; the 13 per-field entries are gone.
- LMAPCB-G1 / LMAPAAE-G1: `NPM_PACKAGES` and the cask names as fns.
- LMAPAAS-L1: `is_some` is contract-only, so the code uses `match`.
- LG-11: not hit; LMAPAU-P1: not hit (no `Vec<String>` param).
- Contract-side rules met: indexing a `str` gives i64 in a contract and u8 in code (`u8(t[q])` / `i64(b)` in contracts).
