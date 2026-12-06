# Editor open plan: route ladder, spawn argv, JetBrains id, first-existing pick

This LMAP-OF piece ports the pure parts of Lair `src/desktop/editors.ts` at commit `33d3e35c` (read only via `git show`).
Pinned lines 1-174 (sha256 `67d9dd2d…`): the `MAC_EDITORS` JetBrains id (25), the mac line flag (35-36), the first-existing
picks (52 / 59) and `openInEditor` (154-174). The Node judge runs the real file (imports dropped, types stripped, no other
edit) with fake `existsSync`, `spawn` / `execFile`, `dialog`, `shell`, electron `app` and `t`, and observes which route the
TypeScript took and which argv it spawned.

Host (not ported): `existsSync`, `join` / `homedir`, the `process.platform` branches, `spawn` / `execFile` / `launch`,
`dialog`, `BrowserWindow`, `t(...)` texts, `shell.*`, `listEditors`, the integer test of `line` (`line_given`).

## Encoding (style: goto 0, colon 1, jetbrains 2)

| Entry | Result |
| --- | --- |
| `editor_kind(id)` | 0 look up, 1 reveal, 2 choose, 3 browser, 4 default |
| `open_route(kind, found, has_exe, has_app, style, line_given, line_value)` | kind 1-4 as is, 5 not found, 6 `open -na app --args --line N abs`, 7 `open -a app abs`, 8 exe `-g abs:N`, 9 exe `abs:N`, 10 exe `abs` (0 unreachable) |
| `open_argv(route, app, abs, line_value)` | the argv list of routes 6-10 (host passes `line_value` only for 6 / 8 / 9) |
| `mac_line_flag(style, cli_exists)` | 1 when jetbrains or the cli exists |
| `jetbrains_id(name)` | `jetbrains-` + ASCII-lowercased name, each ASCII whitespace run one `-` |
| `first_existing(flags)` | index of the first existing path, -1 none |

## Known differences (KD)

- KD-1: a line above 2^53 prints in exponent form in TS (from 1e21) and is outside the Rust range; the judge never passes it.
- KD-2: TS `toLowerCase()` folds non-ASCII case and `\s` is Unicode whitespace (NBSP, U+2003, U+3000, U+2028, U+FEFF); the
  Rust id is ASCII only. The judge expects the ASCII-only spec and asserts the TS result differs for those fixtures.
- KD-3: route 0 (an editor with neither exe nor app) cannot be produced by the real tables; it is covered only by the
  contract, not by an oracle.

## Gaps cited

LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1 (bool-arg tiny cross-object entry: `open_route_tiny`), LMAPKF-C1 (Vec<String> result of
`open_argv`), LMAPHE-S1 (Pruv `jetbrains_id` walks `i64` indices because the `is_char_boundary` facts are stated on `i64`
positions; hand Rust walks `usize` / `u8`). Entry requires are the code ranges only; no per-element `forall`.

## Run

`python3 run.py --lair-copy <dir with src/desktop/editors.ts> [--perf --rounds 7]` (the PC has no Lair checkout; without
`--lair-copy` the file is read from `/Users/spica4345/Projects/lair` at `33d3e35c`). Files: `hand/editorplan.rs`,
`root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`.

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 1.2-24.6 at run start (loaded: up to 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | open_argv_M | 0.899 (0.885-1.120) | noise band (under median) |
| rs/rust | jetbrains_id_L | 0.915 (0.876-2.914) | noise band (under median) |
| rs/rust | open_route_tiny | 0.995 (0.878-2.908) | noise band (under median) |
| rs/llvm | open_argv_M | 1.103 (1.079-1.293) | over hand in every run |
| rs/llvm | jetbrains_id_L | 1.170 (1.107-1.209) | over hand in every run |
| rs/llvm | open_route_tiny | 1.892 (1.532-2.369) | over hand in every run |
