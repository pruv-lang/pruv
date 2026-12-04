# bench/l3/enginesrc (LMAP-BH)

Engine source helpers: how Lair compares host paths (`norm` / `inside` / `contains` / `same` / `unsetOr`), finds the
npm package root and the Homebrew Caskroom cask an engine binary resolves into (`npmRoot`, `brewCask`), quotes a path for
a shell line (`quoteForCommand`) and reads the `[cli]` part of a Grok `config.toml` (`parseGrokCli`). This piece ports
the pure parts of Lair `src/backend/engine-source.ts` at commit **7afd7290**, hand Rust first, then Pruv in the same
structure.

| file | what |
|---|---|
| `hand/enginesrc.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 43 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines and the KD copies (`lair.ts`, `kd3.ts`, `kd1.ts`, `spec.ts`) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv (`@SOL@`, `@HAND@`, `@BY@` slots) |
| `run.py` | structure check, source pieces, cases (rs/rust + rs/llvm), mutants, perf |

## Pieces (Lair 7afd7290, `src/backend/engine-source.ts`)

93 lines in 10 pieces, asserted once each by run.py (and copied into the judge's `lair.ts` line by line):

| lines | TS | Pruv entry | result |
|---|---|---|---|
| 65-76 | `NPM_PACKAGES` | `npm_package` / `npm_scoped` / `npm_scope` / `npm_name` (private, engine code 0..9) | bool / str |
| 84-88 | `norm(path, win)` | `norm(path, win)` | String |
| 90-92 | `inside(path, folder, win)` | `inside(...)` | bool |
| 94-96 | `contains(path, piece, win)` | `contains(...)` | bool |
| 98-100 | `same(a, b, win)` | `same(...)` | bool |
| 102-106 | `unsetOr(value, fallback, win)` | `unset_or(value, fallback, win)` | bool |
| 117-134 | `npmRoot(real, engine, win)` | `npm_root_has` / `npm_root_root` / `npm_root_modules` | bool / String / String |
| 136-145 | `brewCask(real, engine, win)` | `brew_cask_has` / `brew_cask_prefix` / `brew_cask_cask` | bool / String / String |
| 147-151 | `quoteForCommand(text, win)` | `quote_for_command(text, win)` | String |
| 180-208 | `parseGrokCli(text)` | `parse_grok_cli_has_installer` / `_installer` / `_has_channel` / `_channel` / `_ambiguous` | bool / String |

- Engine ids are i64 codes: 0 claude, 1 codex, 2 grok, 3 opencode, 4 agy, 5 qwen, 6 kiro, 7 gemini, 8 copilot, 9 cursor.
- `unsetOr` takes `value?: string`; `undefined`, `''` and a blank text all give `true` through `?.trim()` and `!text`,
  so the entry takes a plain `str` (LMAPAS-G1: no `Option<String>` entry param; the judge's `U` cases with `a = u` run
  the TS with `undefined` and the port with `''`).
- `npmRoot` / `brewCask` / `parseGrokCli` return records with `String` fields: one entry per field (LMAPAH-G1); absent
  `undefined` is `has = false` with empty texts, and an absent `ambiguous` is `false`.
- `NPM_PACKAGES` is a table of constants: given as fns (LMAPAL-G2, `pub const` is not exported).
- Not ported (host IO or out of scope): `pathWith` (string-keyed env map, LG-16), the `guide` / `officialCommand` text,
  the Grok record readers, `classify` / `resolve` and every fs / which / spawn call.

Every entry requires `len(text) < 2^30` (MAX_TEXT; `contains` takes `len(piece) < 2^30 - 2`). Contracts pin the
boundaries: `norm` never grows the text, `quote_for_command` keeps a plain text as is and otherwise opens with the quote
of the platform (`"` win, `'` else), `npm_root` / `brew_cask` give empty fields when absent and slices of the input when
present (`modules` at least 5 bytes shorter than `root`), the npm table and cask names are pinned per engine code, and
the byte helpers (`lower`, `key`, `trim_*`, `index_of`, `word_at`, `plain_byte`, ...) are pinned exactly.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --cells ...
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/engine-source.ts at 7afd7290
# PC Linux lane (the copy must sit inside the tree, untracked):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'python3 bench/l3/enginesrc/run.py --only perf --lair-copy <copy inside the tree>'
```

Cases (seed 1, `--random 4000`): pinned boundaries (paths with `/` runs, `\`, drive letters, upper case, `İ` / `K` /
NBSP / U+2028; npm and Caskroom paths for every engine; quote texts with `'` / `"` / `\`; Grok configs with headers,
quoted keys, comments, `cli.channel`, `cli = {`, `\r`, unreadable values) plus random texts, each on Linux and Windows:
33624 cases (R 25301, C 2186, B 1233, G 1222, I 1178, S 1173, U 549, Q 432, N 350).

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

## Results (2026-12-04)

- Structure: 43 fns in root.pruv and hand, same names in the same order (diff 0).
- Source: 93 lines in 10 pieces match 7afd7290 once each.
- Cases: 33624 on rs/rust and rs/llvm (Mac): **0 unexplained differences**; TS != spec cells all judged by KD rows
  (counts above, the same on both backends).
- Mutants (rs/rust): **44/44** — 22 detected by cases, 22 rejected by the verifier (ensures, invariants, index bounds,
  UTF-8 boundary, decreases). `from = at + len(needle)` in `npm_root` is an equivalent mutant (the needle starts with
  `/node_modules/` and has it nowhere else, so matches cannot overlap); it was replaced by `from = at` (no progress,
  rejected by `decreases`).
- Fixed in both hand and Pruv while porting: `contains` pushed each lowered byte of the piece as a char, which re-encodes
  a non-ASCII byte; the needle is now built by the same run copier as `norm` (`push_slash_lower(.., slash = false)`).
- Perf (PC Linux lane): 26 of 28 cells at or under hand; two new rows, LMAPBH-P1 / P2, below.

Perf (PC Linux lane, 2026-12-04; median ns per call, ratio = Pruv / hand; allocations equal in every cell). First run
9 rounds for all cells; the paths L and npm cells were rerun with 31 rounds and gave the same ratios (second number).
Inputs: `paths` = n Unix / Windows paths (folders, trailing `\` / `/`, `engine-source.ts`) for norm / inside (against a
project folder) / contains (`node_modules`) / same; `npm` / `brew` = one path of n bytes (deep folders with Hangul and
spaces, the package or the cask near the end), codex, Linux and Windows alternating; `grok` = a config of n bytes with the
`[cli]` table at the end.

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| norm (10 / 10,000 paths) | 0.774 | 0.741 / 0.771 | 0.954 | 0.991 / 0.984 |
| inside | 0.750 | 0.757 / 0.762 | 1.004 | 0.958 / 0.971 |
| contains | 1.137 | 1.141 / 1.145 | 0.874 | 0.817 / 0.863 |
| same | 0.846 | 0.800 / 0.791 | 0.879 | 0.841 / 0.859 |
| npmRoot (200 B / 64 KB) | 0.932 / 0.937 | 0.989 / 0.950 | 1.130 / 1.178 | 1.277 / 1.276 |
| brewCask (200 B / 64 KB) | 0.939 | 0.907 | 0.916 | 0.857 |
| parseGrokCli (4 KB / 1 MB) | 0.830 | 0.830 | 0.810 | 0.893 |

Two cells are over hand, not fixed here (the source matches hand line for line; both are compiler-side):
- **LMAPBH-P1 (new)**: rs/llvm `npmRoot` 1.13-1.28 (rs/rust 0.93-0.99 on the same source). The time is the byte search
  `find` (`key(t[at + q], slash, fold) == needle[q]`, `slash` / `fold` runtime bools) over the whole path; the rs/llvm
  code of that loop is slower than rustc's. `brewCask` uses the same `find` and is 0.86-0.92; why the npm
  needle measures slower is not known yet. Off the perf gate until looked at.
- **LMAPBH-P2 (new)**: rs/rust `contains` 1.14 (rs/llvm 0.82-0.87). The generated body is the hand one with i64 bytes
  (`key` / `lower` on i64, `#[inline]` `find`); the other users of `find` are under 1.0. Not investigated further.

## Gaps

- **LMAPBH-G1 (new)**: returning the empty literal `""` from a `-> str` fn needs `! alloc` (non-empty literals do not).
  `NPM_PACKAGES` has an empty scope for opencode and no entry for agy / kiro / cursor, so the table is split into
  `npm_package` / `npm_scoped` (bools) and `npm_scope` / `npm_name` that require them and only return non-empty
  literals. The hand Rust has the same split.
- LMAPAH-G1: record results with `String` fields as one entry per field (`npm_root_*`, `brew_cask_*`,
  `parse_grok_cli_*`); each entry recomputes the record.
- LMAPAL-G2: `NPM_PACKAGES` and the cask names as fns.
- LMAPAS-G1: `unsetOr`'s `value?: string` as a plain `str` (undefined, `''` and blank are the same in the TS).
- LMAPBH-P1 / LMAPBH-P2 (new, perf): see Results.
- LG-11: not hit (no `Option<Vec<String>>`); LMAPAU-P1: not hit (no `Vec<String>` param).
- Contract-side rules met while porting (no row; noted for the next port): `str` indexing only in contracts
  (`string_byte` in code); a private fn cannot appear in a pub fn's contract (`public_interface`); a value `if` is not
  allowed in contracts (use `==>`).
