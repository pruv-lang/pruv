# bench/l3/senspaths — LMAP-DC: sensitive paths

Lair's sensitive-path checks, ported from the Lair source at commit **0db0d8f2** (`/Users/spica4345/Projects/lair`,
read only), `src/backend/sensitive-paths.ts`. Hand Rust came first (`hand/paths.rs`, `hand/check.rs`, `hand/list.rs`);
the Pruv ports (`paths.pruv`, `check.pruv`, `list.pruv`) keep its structure. Node only judges the output.

| Lair source `src/backend/sensitive-paths.ts` (0db0d8f2) | Port | What it does |
|---|---|---|
| tables `HOME_RELATIVE` … `DATA_RELATIVE` (11-25) | `list.pruv` table fns `home_relative(i)` + `home_relative_count()` etc.; hand `const` arrays in `hand/list.rs` | the 21 + 6 + 3 + 3 + 4 + 5 + 3 names |
| `folded` (32) | `paths::folded`; entry `check::fold(path, platform) -> String` | ASCII lower case on darwin / win32, the path as given elsewhere |
| `sensitiveTargets` (46), up to the joined targets | `list::joined`, `joined3`, `add`, `add_home`, `add_data`; entry `list::target_list(home, home_real, data_dir, data_real) -> Vec<String>` | the home tables under `home` and (if different) `realOr(home)`, then the data tables under `dataDir` and (if different) `realOr(dataDir)`, Set order, no duplicates |
| `isToolResultFile` (73) | `check::image_name`, `tool_result_rel`; entry `check::is_tool_result_file(real_path, data_dir, rel_a, rel_b, platform) -> bool` | image extension, then `engine-homes/<home>/…/tool-results/…/<file>` without `..`, under `dataDir` or `realOr(dataDir)` |
| `sensitivePath` (83) | entry `check::sensitive_path(keys, subject_key, platform) -> bool` | some key is the subject or holds it (`withinKey(key, subject, true)`) |
| `sensitiveFolderCheck` (96) | entry `check::sensitive_folder(keys, subject_key, platform) -> bool` | as `sensitivePath`, or the subject holds a key |
| `withinKey` (`path-compare.ts` 98), `PathPlatform` | `paths::within_key`, `PathPlatform`: **copied unchanged** from `bench/l3/pathcmp/form.pruv` / `hand/form.rs` | equal → `allowSame`; else prefix plus one separator |

Not ported (host work, brief): `realOr` (realpathSync + try/catch), the `homedir()` / `process.platform` defaults,
`insideKey`, the TTL `targetCache` (Date.now), `SENSITIVE_MESSAGE`, and the realOr / `folded` / `insideKey` pass over
the joined targets. The host passes `home_real = realOr(home)`, `data_real = realOr(dataDir)`, the subject key
(`insideKey(folded(path))`; a null key is `false` before the entry) and the key list, and for `isToolResultFile`
`rel_a = relative(dataDir, realPath)` whenever a `dataDir` is given (`''` included) and `rel_b = relative(realOr(dataDir),
realPath)` when that real path differs.

Only posix join is ported: homes are posix-normalized (one trailing `/` allowed), so join is concatenation with one `/`
(none after a trailing `/`, none before the name when the base is `''`). **win32 join is out of scope**: the TS joins with
the host's path module, and the `platform` option only changes folding and the separators of the checks.

Platform codes at the entries: 0 darwin, 1 win32, 2 linux, 3 (anything else) other.

Three Pruv files, two roots: `paths.pruv` is the shared child; `check.pruv` holds `fold` and the checks, `list.pruv` the
bare `Vec<String>` result (kept apart in case rs/llvm waits on it, LG-27; this branch's pruvc builds it there).

## Run

```
python3 bench/l3/senspaths/run.py --only cases     # 16510 generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/senspaths/run.py --only mutants   # 18 string mutants of paths / check / list .pruv (rs/rust)
python3 bench/l3/senspaths/run.py --only perf --rounds 9 --sizes 10000,1000000   # M/L smoke vs hand
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 0db0d8f2:src/backend/…`), or `--lair-copy DIR`
holding `src/backend/sensitive-paths.ts` and `path-compare.ts` at that commit (the PC Linux lane has no Lair repo).
`judge.mjs` copies `sensitive-paths.ts` with line edits that each must hit once: `realpathSync` answers from a queue
(home, then dataDir) and throws after it, so `realOr` is the identity on the targets; the `path-compare` import gets
`.ts`; `folded` and `sensitiveTargets` are exported; one copy uses `node:path` posix, one win32 (darwin / linux / other
→ posix); two more answer `relative()` from a queue for case kind Q (crafted relative paths with `..` inside or
`tool-results` as the last part, which Node's `relative()` never yields). It prints two columns per case: the TS as
written and the TS with ASCII `toLowerCase()` (spec judge of KD-1). Outputs go to `work/` (ignored).

Two rs/llvm modules cannot share one binary (each defines the host allocator symbols), so rs/llvm links one runner per
root and merges their lines.

## Intent / bug / accident

- Intent, kept: the tables; both the given home / dataDir and its real path; the Set's first-insert order and no
  duplicates; `sensitivePath` allows the target itself; `sensitiveFolderCheck` also blocks a folder holding a target;
  only image files under `engine-homes/<home>/…/tool-results/` are let through, never with `..`.
- Accidents, kept as the TS does them (no row): an empty `dataDir` counts as none (`!dataDir`, `if (options.dataDir)`);
  the `tool-results` part may sit anywhere from the third part to the one before the file name, more than once;
  `\` is a separator only on win32; the extension test is ASCII case-insensitive (`/i` without `u`).
- Known differences (spec judge = second judge column):

| Row | TS | Port | Why | Cases reached |
|---|---|---|---|---|
| KD-1 | `folded` uses `toLowerCase()`, Unicode (`É` → `é`, `İ`, Kelvin sign `K` → `k`, `Σ`) | ASCII lower case only | accident: the TS meant "case-insensitive file systems", neither rule is APFS's / NTFS's own table; ASCII is what the port states exactly (as pathcmp KD-1) | 307 (rs/rust and rs/llvm) |

## Results (2026-12-05)

- rs/rust and rs/llvm, Mac and PC Linux lane (same counts): 16510 cases (T 126, F 1556, P 5638, D 5679, R 3000,
  Q 511), 0 unexplained differences; KD-1 307 judged by spec. No generated subject had a null key, so the
  host's null-key path is not exercised here (it is host work).
- Mutants 18/18 killed by cases (rs/rust): folding (win32 code, `@` bound), `sensitivePath` same-key, folder reverse
  direction, darwin separator, last part `tool-results`, part count, `..`, `rel_b`, `.jpeg`, extension case, empty
  `dataDir` (both entries), dedupe, root separator, `realOr(home)`, `realOr(dataDir)`, a table name. `index >= 3`
  would be an equivalent mutant (an inner `tool-results` already needs four parts); `index >= 5` is tested instead.
- Perf, **smoke, loaded** (Mac, load average 19, 9 rounds, median ns, ratio Pruv / hand, allocations 0 / 0 in every
  cell). Inputs: 80 keys from `target_list` of a darwin home (folded, not timed); n subjects inside a key, a key itself,
  outside, and prefix-only (`<key>x/file`); n tool-result candidates under the data dir. All cells under 1.5x: **smoke
  only, counted in REMEAS-2**.

| Back end | Cell | n | Pruv ns | hand ns | ratio |
|---|---|---|---|---|---|
| rs/rust | sensitive_path | 10,000 | 1,339,750 | 1,341,167 | 0.999 |
| rs/rust | sensitive_folder | 10,000 | 3,248,833 | 3,621,875 | 0.897 |
| rs/rust | is_tool_result_file | 10,000 | 197,458 | 250,333 | 0.789 |
| rs/rust | sensitive_path | 1,000,000 | 337,199,958 | 253,586,125 | 1.330 |
| rs/rust | sensitive_folder | 1,000,000 | 261,909,625 | 619,408,833 | 0.423 |
| rs/rust | is_tool_result_file | 1,000,000 | 29,472,541 | 32,100,166 | 0.918 |
| rs/llvm | sensitive_path | 10,000 | 1,303,708 | 1,248,625 | 1.044 |
| rs/llvm | sensitive_folder | 10,000 | 6,740,083 | 5,480,083 | 1.230 |
| rs/llvm | is_tool_result_file | 10,000 | 225,750 | 457,125 | 0.494 |
| rs/llvm | sensitive_path | 1,000,000 | 472,525,417 | 619,164,042 | 0.763 |
| rs/llvm | sensitive_folder | 1,000,000 | 322,073,917 | 486,532,667 | 0.662 |
| rs/llvm | is_tool_result_file | 1,000,000 | 36,044,167 | 48,532,000 | 0.743 |

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `within_key`, `PathPlatform` | copied from pathcmp: `&str`, `&str`, `bool`, enum → `bool` | Pruv `eq_range`, hand `starts_with` | none |
| `platform_of` | code → enum | none | none |
| `folded`, `fold` | `&str`, code → `String` | hand std `to_ascii_lowercase`; Pruv the same byte loop (runs copied between upper-case bytes) | one `String` of n bytes (darwin / win32), one copy elsewhere |
| `sensitive_path`, `sensitive_folder` | `&Vec<String>` keys, `&str` key, code → `bool` | one key loop, early return | none |
| `image_name`, `ends_ci` | `&str` → `bool` | suffix byte loop | none |
| `tool_result_rel` | `&str`, separator byte → `bool` | one scan counting parts (no split array) | none |
| `is_tool_result_file` | `&str`, `&Option<String>`, `&str`, `&Option<String>`, code → `bool` | none | none |
| `joined`, `joined3` | `&str` parts → `String` | none | one `String::with_capacity(sum + 1 / + 2)` |
| `add` | list + owned target | contains loop, early return | push only when new |
| `add_home`, `add_data` | list + `&str` base | one loop per table, nested `APP_DATA_PARENTS × BROWSERS` | one `joined` per target |
| `target_list` | `&str`, `&str`, `&Option<String>`, `&str` → `Vec<String>` | none | one `Vec` with capacity 108 |

Spellings forced by the language, same structure: the tables are table fns + count fns in Pruv (`pub const` arrays are
not exported, LMAPAL-G2; hand keeps `const` arrays next to their only user, `list.rs`); the list helpers take the list
by value and return it in Pruv (`take prev` → `return move out`; `old()` is not allowed on an `inout Vec<String>`),
`&mut Vec<String>` in hand; each static `str` binder of a table fn has its own name in its fn (codegen static-text rule).

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.1-1.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | folder n=10000 | 1.111 (1.062-1.132) | over hand in every run |
| rs/rust | path n=10000 | 0.987 (0.979-0.998) | at or under hand |
| rs/rust | toolres n=10000 | 0.815 (0.763-0.825) | at or under hand |
| rs/rust | folder n=1000000 | 1.124 (1.107-1.129) | over hand in every run |
| rs/rust | path n=1000000 | 0.989 (0.985-1.002) | noise band (under median) |
| rs/rust | toolres n=1000000 | 0.841 (0.828-0.845) | at or under hand |
| rs/llvm | folder n=10000 | 1.071 (1.044-1.090) | over hand in every run |
| rs/llvm | path n=10000 | 1.018 (0.988-1.069) | noise band (over median) |
| rs/llvm | toolres n=10000 | 0.937 (0.907-0.958) | at or under hand |
| rs/llvm | folder n=1000000 | 1.073 (1.050-1.075) | over hand in every run |
| rs/llvm | path n=1000000 | 1.017 (0.996-1.025) | noise band (over median) |
| rs/llvm | toolres n=1000000 | 0.956 (0.948-0.961) | at or under hand |
