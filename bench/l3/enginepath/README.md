# LMAP-BY: Lair `engine-path.ts` (PATH assembly, npm/codex candidates) in Pruv

This is a port of Lair `src/backend/engine-path.ts` lines 9-109 at commit **653ace14**, in the LMAP-O judge form. `run.py` takes the exact Lair lines (from `git show 653ace14:...` in /Users/spica4345/Projects/lair, or from `--lair-copy <dir>`). It asserts that they match once, puts them after a small host prelude in `work/lair/lair.ts`, and makes `spec.ts` from lair.ts plus the port's rules. `judge.mjs` runs both copies in Node. Every case is then compared on four lanes: Node lair.ts, Node spec.ts, hand Rust, and Pruv (on rs/rust and rs/llvm).

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/enginepath.rs` |
|---|---|
| `commonBinFolders()` | `common_bin_folders(home, platform)`. platform 0 darwin, 1 linux, 2 win32, 3 other |
| `withEngineFolders(env, extra, prepend)` | `path_with_folders(current, delim, has_guard, guard, prepend, extra, common) -> Option<String>`. `None` means the env is unchanged (`return env`) |
| `pathOf(style)` | dropped: a `win32: bool` param picks the posix or win32 rules |
| `hostPathStyle()` | stays on the host (reads `process.platform`) |
| `npmPackageRoots` / `claudeNativeFile` / `appDataNpmBin` / `wingetLinksDir` | `npm_package_roots` / `claude_native_file` / `app_data_npm_bin` / `winget_links_dir` |
| `codexNativeCandidates(style, root, arch, platform)` | `codex_native_candidates(win32, root, arm, platform)` |
| `windowsPathAssemblySample(...)[field]` | one entry per field (LMAPAH-G1): `sample_claude_official`, `sample_claude_native`, `sample_npm_bin`, `sample_winget`, `sample_codex_native`, `sample_grok_official` |

Node `path` pieces, written as Pruv functions:
- posix: `is_sep`, `seg_end`, `is_dotdot`, `norm_spans`, `push_spans` and `normalize` are copied unchanged from `bench/l3/paths/root.pruv` (lines 10-32, 77-143, 156-187). `posix_dirname` is new.
- win32 (ported here):
  - `win_normalize`, with helpers `win_spans`, `win_push_spans`, `win_tail` and the reserved-name checks `reserved_span` / `reserved_last`
  - `win_join`, with `bs_end` and `win_join_rest`
  - `win_dirname`
- Joining: `add_part` + `join_end`, which is `path.join` of the non-empty parts and `'.'` for none.

Win32 cases pinned in `run.py` (`NASTY`, `PIECES_R`, `HOMES`):
- drive forms: `C:`, `C:\`, `C:x`, `C:..\x`
- UNC roots: `\\server\share` with and without a trailing separator, `//server/share/`, `\\server`, `\\\x`
- device roots: `\\.\x`, `\\?\C:\x`, `\\?\COM1:x`
- runs of `.` / `..` above and below the root
- mixed `/` and `\`
- a first join part that is one lone separator (`lone` flag of `win_join`, which changes Node's UNC detection)
- reserved device names:
  - `CON`, `con:`, `COM1:`–`COM9:`, `COM¹²³`, `LPT¹²³`, `AUX`, `NUL`, `PRN`
  - non-reserved neighbours: `COM0:`, `COM10:`, `CONx:`, `CON.txt:`, `AUX ` and ` CON:`
  - a reserved name in a later part (`x\CON:`), which makes join take its no-normalize branch
- the CVE-2024 `.\` prefix for a relative path whose first part has a `:`.

## Classification of the TS behaviour (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `toUpperCase` (Unicode) in Node's win32 reserved-name check, vs the port's ASCII upper | accident (Node internals); no effect | Only 13 non-ASCII code points have an upper case that is all `[A-Z0-9¹²³]` (`ß ı ſ ﬀ-ﬆ`). None of them can form a reserved name, so spec.ts = lair.ts. Probe cases `ß:`, `ı:`, `ſ:`, `ﬆ:`, `COß:`, `Cı:`, `NUſ:` agree: `lair.ts != spec.ts` on 0 cases. The `find(name => name.toUpperCase() === 'PATH')` key lookup is the same case, since no non-ASCII letter upper-cases to P, A, T or H; the port takes the PATH text directly. |
| KD-2 | No folders to add returns the **same** env object | intent | `None` |
| KD-3 | `guard` is only used when truthy: `''` / undefined means no guard | intent | `use_guard = has_guard && len(guard) > 0`. The `prepend` filter still drops a folder equal to `guard` when `has_guard` is set |
| KD-4 | `''` items in PATH and prepend are dropped (`filter(Boolean)`, `folder &&`) | intent | `split_spans` skips empty spans; `keeps` drops them |
| KD-5 | The dedupe is exact string equality: `/x` and `/x/` are different folders, and case is kept | intent (cheap) | Same: byte equality |
| KD-6 | `prepend` items are **not** deduped against each other, nor against PATH | accident (they may appear twice) | kept as in TS |
| KD-7 | `extra` and common folders are deduped by their first index (`all.indexOf`) | intent | `first_at` |
| KD-8 | The delimiter is the host's one byte (`node:path` delimiter) | intent | `requires len(delim) == 1`. A `''` delimiter (split into UTF-16 units) is outside the port |
| KD-9 | Linux codex candidates list musl before gnu | intent (code comment) | 6 candidates on linux, 3 elsewhere |
| KD-10 | win32 join with a reserved name in a part skips normalize and only maps `/` to `\` | Node behaviour (path-traversal fix), kept | `win_join_rest` |
| KD-11 | `codexNativeCandidates` `platform` is ignored when `win32` is set | intent | `linux = !win32 && platform == 1` |

## Contracts (pinned so that they cannot hold for an always-empty result)

- `common_bin_folders`: length 3 on darwin, 2 on linux, 1 otherwise.
- `path_with_folders`:
  - `has_guard && len(guard) > 0 ==> is_some`
  - `!has_guard` with empty prepend, extra and common `==> !is_some`
- `npm_package_roots`: length 3.
- `codex_native_candidates`: 6 when `!win32 && platform == 1`, else 3.
- Every text entry: `len >= 1`. `app_data_npm_bin` also has `len <= len(app_data) + 9`.
- Two mutants are rejected by these ensures, not by cases: `common_linux_two` and `none_when_empty`.

## Pruv shape

- Builders use `w = vec_push(move w, x)` and `s = string_push_str(move s, t)`.
- Constant texts are fns (LMAPAL-G2). Hot loops use literal bytes (`find_byte(p, 58, ...)`, STR-COPY-1).
- `subview` and `vec_get` results are only passed as direct call arguments. They are never bound with let. This is the LMAPAS-G1 shape, and it is why the helpers `win_tail`, `win_join_rest`, `keeps`, `push_item`, `claude_native_of` and `own_first` exist. The hand Rust has the same 45 fns in the same order; `run.py` checks this ("structure").

## How to run

```
python3 bench/l3/enginepath/run.py                    # cases + mutants + perf
python3 bench/l3/enginepath/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/enginepath/run.py --only mutants
python3 bench/l3/enginepath/run.py --only perf        # cells: --cells '20:0:1,5000:1000:10000' (folders:extra:roots)
python3 bench/l3/enginepath/run.py --lair-copy <dir>  # a directory holding src/backend/engine-path.ts instead of git show
bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/enginepath/run.py --only perf'   # PC Linux lane
```

## Results (2026-12-04)

Cases on the Mac, `--only cases`:
- structure: 45 fns in root.pruv and 45 in hand, same names in the same order
- source: 101 lines (src/backend/engine-path.ts 9-109) match 653ace14 once
- rs/rust and rs/llvm: 7767 cases {B 595, P 1243, F 384, A 360, W 380, X 2242, R 981, S 1582} each
  - 0 unexplained differences
  - `lair.ts != spec.ts` on 0 cases

Mutants (rs/rust):
- 21 were detected by cases and 2 were rejected by ensures, so all 23 were killed.
- Last run: 19 of 23 finished before the 10-minute tool cap, including the new `windir_drive_root`, detected on 2 cases.
  The other 4 (`codex_darwin_arm_pkg`, `codex_exe`, `npm_lib`, `winget_links`) were detected in the run before it, on the same root.pruv.
- That earlier run had `windir_unc_root` (UNC `root_end` j+1 → j) **survive**. This mutant is equivalent at the API: every `dirname` result goes into `path.join`, which drops the trailing separator it changes. It was replaced by `windir_drive_root`.

Perf on the PC Linux lane (`linuxrun.sh`), median ns of 9 rounds, ratio = Pruv / hand:

| cell | rs/rust | rs/llvm |
|---|---|---|
| path 20f+0x | 0.730 | 0.677 |
| codex darwin_arm 1r | 1.178 | 1.170 |
| codex linux_x64 1r | 1.326 | 1.244 |
| codex win32_x64 1r | 1.001 | 1.208 |
| codex win32_arm 1r | 1.002 | 1.264 |
| path 5000f+1000x | 0.705 | 0.763 |
| codex darwin_arm 10000r | 1.135 | 1.213 |
| codex linux_x64 10000r | 1.136 | 1.187 |
| codex win32_x64 10000r | 0.897 | 1.066 |
| codex win32_arm 10000r | 0.896 | 1.044 |

PATH assembly is faster than hand on both backends.

The codex cells over 1.05 are recorded here and kept off the gate (LG-LLVM-9, with LGLLVM7-O1 / LMAPAN-P2 / LMAPAY-P1):
- rs/llvm: 7 cells
- rs/rust: the posix cells
- The gap follows the allocation count: at 10000 roots, Pruv makes 459536 against hand 389536 on darwin, about +7 per root. Which builder steps make the extra Strings is not split out yet.
- The rs/llvm 1r cells are a few hundred ns (LGLLVM6-O1: small-cell noise on that backend).
