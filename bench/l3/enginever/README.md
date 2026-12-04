# bench/l3/enginever (LMAP-BQ)

Engine version compare: how Lair reads a semver (`parseSemver`), orders two versions (`compareVersions`), takes the
latest version out of a registry answer (`pick`), decides the Claude update channel (`readChannelFile` after the host
`JSON.parse`, the managed settings path of `claudeChannel`), finds the Claude config folder (`claudeConfigDir`) and
titles an imported markdown file (`titleOf`). This piece ports the pure parts of Lair `src/backend/engine-latest.ts` and
`src/backend/migrate/markdown-file.ts` at commit **62c32494**, hand Rust first, then Pruv in the same structure.

| file | what |
|---|---|
| `hand/enginever.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 40 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines and the KD copies (`lair.ts`, `kd4.ts`, `kd1.ts`, `kd2.ts`, `spec.ts`) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv alternating per round (`@SOL@`, `@HAND@`, `@BY@` slots) |
| `run.py` | structure check, source pieces, cases (rs/rust + rs/llvm), mutants, perf |

## Pieces (Lair 62c32494)

67 lines in 8 pieces, asserted once each by run.py (and copied into the judge's `lair.ts` line by line):

| file, lines | TS | Pruv entry | result |
|---|---|---|---|
| engine-latest.ts 43-46 | `parseSemver(text)` | `parse_semver_ok` / `_major` / `_minor` / `_patch` / `_pre_has` / `_pre` (has, text) | bool / i64 / String |
| engine-latest.ts 48-68 | `compareVersions(a, b)` | `compare_versions_has` / `compare_versions` (a_has, a, b_has, b) | bool / i64 |
| engine-latest.ts 70-83 | `readChannelFile(path)` after `JSON.parse` | `channel_code(has, value)`: 0 none, 1 latest, 2 stable, 3 unknown | i64 |
| engine-latest.ts 85-89 | `claudeConfigDir(home, env)` | `claude_config_dir(dir_has, dir, home, platform)` | String |
| engine-latest.ts 93-95 | the `managed` path of `claudeChannel` | `managed_settings_path(platform)` | str |
| engine-latest.ts 133-137 | `pick(value)` | `pick_ok` / `pick_text(is_string, value)` (ok false where the TS throws) | bool / String |
| markdown-file.ts 8 | `TITLE_MAX` | `title_max()` (LMAPAL-G2) | i64 |
| markdown-file.ts 21-34 | `titleOf(text, name)` | `title_of(text, name)` | String |

- `string | undefined` params are `(has, text)` pairs (LMAPAS-G1): `parseSemver(undefined)` reads `''`, `compareVersions`
  gives `undefined` (`has = false`, value 0) when either side is absent or unreadable, `CLAUDE_CONFIG_DIR` unset is
  `dir_has = false`.
- `pick`'s `typeof value === 'string'` stays on the host and crosses as `is_string`; the `autoUpdatesChannel` value
  crosses as `(has, text)`, a value that is not a string as `(true, '')` (unknown either way).
- Struct results are one entry per field (LMAPAH-G1); each entry reparses.
- Platform codes: 0 darwin, 1 win32, 2 linux, 3 freebsd (any code other than 0 / 1 is posix, as in the TS).
- `join` is Node v26.4.0 `path.posix.join` / `path.win32.join` (`normalizeString` ported). **win32 scope**: homes with
  no `:` except a drive `X:` at the start, and no UNC start (exactly two separators then a name). Other win32 homes
  (`\\server\share`, `C:a:b`, ...) are **not ported**; run.py only generates in-scope win32 homes.
- Not ported (host IO or out of scope): `fetchEngineLatest`, `planFor`, `body`, `json`, `httpError`, the caches
  (`fetch`, `Map`, `WireText`), `readMarkdownFile`, the file reads of `readChannelFile` / `claudeChannel`, `homedir()`.

Contracts pin the boundaries: a plain `d.d.d` text parses with exactly its digits and no prerelease, two plain versions
compare by their digits (and are equal when the digits are), absent sides give `has = false` / 0 / empty, `pick_text` of
a plain version keeps all 5 bytes, `latest` / `stable` give 1 / 2 and other lengths 3, the managed path length per
platform, a trimmed `CLAUDE_CONFIG_DIR` returns as is, `title_cut` keeps short texts whole and is a prefix of the input,
`title_of("# x", _)` is `x`, and the byte helpers (`is_space`, `is_digit`, `trim_*`, `digits_end`, `read_num`, ...) are
pinned exactly.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --cells ...
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/... at 62c32494
```

Cases (seed 1, `--random 4000`): pinned boundaries (versions with `v` / `V`, leading zeros, 15 / 16 / 20 digit cores,
cores past 2^53, empty / numeric / long prerelease ids, build tags, ASCII and Unicode spaces; prerelease ids past 2^53 in
both orders; every channel JSON shape; posix and in-scope win32 homes with `.`, `..`, separator runs, drives, with
`CLAUDE_CONFIG_DIR` unset / blank / Unicode-spaced; titles with blank lines, `#` without space, `\r`, headings of
0-600 units ending in ASCII / Hangul / emoji around the 300-unit cut, names with `/`, `\` and dots) plus random texts:
10259 cases (V 4227, D 3444, T 1403, P 691, K 466, H 24, M 4).

## Intent, bugs, accidents

- Intent (ported as is): optional `v`; a missing prerelease is greater; numeric ids sort before alphanumeric ones;
  a shorter equal prefix is lower; build tags are ignored; `latest` / `stable` exact (case and spaces matter); a
  blank `CLAUDE_CONFIG_DIR` falls back to `home/.claude`; the first non-blank line titles only if it starts `# `.
- Accidents kept (the port gives the TS answer): `V1.2.3` is unreadable (lower `v` only); leading zeros and empty
  prerelease ids (`01.02.03`, `1.2.3-a..b`) are readable; ids `01` and `1` are different texts with the same number, so
  `compareVersions` gives 1 in both orders; `#\tx` is not a heading; a name `.md` keeps its dot.
- Bugs and chosen accidents (spec judge, below).

## Known differences (judged by the spec column)

The judge runs five columns. `lair.ts` is the exact source; each next column fixes one row, and a case where two columns
differ is judged by the row between them. The port follows `spec.ts`.

| row | TS | port | cells |
|---|---|---|---|
| KD-4 | `slice(0, 300)` cuts UTF-16 units, so an emoji across unit 300 leaves a lone high surrogate (a bug: bad text in the title) | the cut backs off to before the pair (299 units) | T 10 |
| KD-1 | `trim()` takes Unicode white space (NBSP, BOM, U+2028, U+3000, ...) | ASCII white space only (`\t \n \v \f \r` and space) | D 1228, V 499, P 123, T 116, K 70 |
| KD-2 | `(\d+)` with `Number()`: a core past 2^53 loses precision (and past i64 cannot be held) | a core of more than 15 digits is unreadable (`\d{1,15}`; never f64, LG-26) | V 311, P 55, K 40 |
| KD-3 | `Number(x) < Number(y)`: numeric prerelease ids past 2^53 compare as equal, so the result is 1 in both orders (a bug) | exact value (leading zeros skipped, then length, then bytes) | V 6 |

## Results (2026-12-04, Mac)

- Structure: 40 fns in root.pruv and hand, same names in the same order (diff 0). Both use `push_text` to append a
  built `String` (R-6d-3 / R-6d-3b); the hand writes the drive prefix as one `push_str` of `joined[0..2]`, Pruv as two
  `string_push_char` (no `subview` of a `String`), same allocation spots.
- Source: 67 lines in 8 pieces match 62c32494 once each.
- Cases: 10259 on rs/rust and rs/llvm: **0 unexplained differences**; TS != spec cells all judged by KD rows (counts
  above, the same on both back ends).
- Mutants (rs/rust): **29/29** — 18 detected by cases, 11 rejected by the verifier (ensures, call_requires,
  invariant_preserved). Two equivalent edits were replaced: win32 `root = 3` -> `2` after `X:\` (the separator run is
  skipped anyway) and dropping the `\r$` strip (`\r` is in the trim set, both trims remove it).

Perf (**Mac only, PC remeasure owed**: the PC Linux lane is off by user order; 15 rounds, hand and Pruv alternating
inside every round; median ns per call, ratio = Pruv / hand, allocations equal in every cell; every cell's hand and Pruv
round times overlap, so the differences are within noise). `compare:n` = n pairs over 12 versions (plain, prerelease,
long dotted ids) through `compare_versions_has` + `compare_versions`; `title:n` = a markdown text of n bytes.

| cell | rs/rust | rs/llvm |
|---|---|---|
| compareVersions M (1 pair) | 0.782 | 0.862 |
| compareVersions L (10,000 pairs) | 0.789 | 0.927 |
| titleOf M (4 KB) | 0.569 | 0.845 |
| titleOf L (1 MB) | 0.691 | 0.886 |

## Gaps

- LMAPBH-G1: `managed_settings_path` (`-> str` returning literals) needed `! alloc` (`static_text`); BH saw this for
  `""` only, here non-empty literals of a pub entry needed it too. The hand returns `&'static str`. STR-LIT-1 /
  LMAPBJ-A1: the fn is not called in a loop; `title_max()` returns an i64.
- LMAPAH-G1: per-field entries for `parseSemver`, `compareVersions` and `pick`.
- LMAPAL-G2: `TITLE_MAX` as a fn.
- LMAPAS-G1: `(has, text)` pairs for `string | undefined`.
- Not hit: LMAPBD-P1 / PERF-RS-1, LG-LLVM-8 (no cell over 1.0), LMAPAR-G2 (no same-named static text `let`).
- Contract-side rules met while porting (no row): a fn with `str` params cannot be called in a contract
  (`call_in_contract`, so the pins spell the `d.d.d` byte shape), `string_byte` cannot appear in a contract
  (`foreign_contract`, use `t[i]`), a pub fn's contract cannot name a private fn (`public_interface`).
