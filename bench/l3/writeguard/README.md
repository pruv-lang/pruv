# LMAP-BN: write guard: `REASON`, `DEVICE`, `isGitPart`, `windowsUnknown` and the pure steps of `checkWritePath` (Lair @ 62c32494)

The pure parts of Lair's write guard (`src/backend/write-guard.ts`):
- the refusal reasons;
- the Windows device-name test and the `.git` name test;
- `windowsUnknown`;
- the steps of `checkWritePath` that need no file system: the target precheck, the fold of the given root and the target, the head match, the names below the head and the `.git` test.

Hand Rust came first (`hand/writeguard.rs`). Pruv follows with the same 29 fns in the same order (`root.pruv`), with contracts that pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit 62c32494, `src/backend/write-guard.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 7 | `WriteCheck` | `write_check_ok(reason)`: the reason code 0 is ok |
| 9-13 | `REASON` | `reason_code_unknown` 1, `_outside` 2, `_link` 3, `_git` 4, and `reason_text_*` (78 / 68 / 80 / 46 bytes) |
| 15 | `DEVICE` | `lower`, `word3`, `dev_end`, `digit_end` (`[0-9¹²³]`), `device_at`, `device_name` |
| 18-20 | `isGitPart` | `trim_dots` (`replace(/[. ]+$/, '')`), `is_git_part` |
| 23-29 | `windowsUnknown` | `is_slash`, `windows_unknown` |
| 37-38 | `checkWritePath`'s precheck (after the host's `typeof`) | `target_precheck`: true when refused as unknown |
| 45-55 | `sepRe`, `norm`, `full`, the head loop | `is_sep`, `fold_to`, `fold` (`full`), `norm`, `units`, `head_match_matched`, `head_match_tail` (the tail offset in UTF-16 units) |
| 57 | the names below the head | `names_of(tail, platform)` → `Vec<String>` |
| 89 | `below.some(isGitPart)` | `has_git_part(&[String])` |

Platform is 0 for posix and 1 for win32.

The host keeps everything that touches the file system or Node's path module: `lstat`, `realpath`, `withinPath`, `dirname`, `join`, `isAbsolute` and `parse(target).root`. It also keeps the loop over roots and the choice of reason.

Port notes:
- Bytes and units: text is UTF-8 `str`, walked as bytes. Every test in these lines is on ASCII bytes or on the 2-byte superscripts `¹²³`, so a byte walk splits where the UTF-16 walk splits. The one offset given back to the host, `head_match_tail`, counts UTF-16 units. Every fold keeps the byte length, so the host may also cut the target at `len(head)` bytes, which is what the harness does.
- `DEVICE` has `/i` and no `u`, so only ASCII letters fold, and an ASCII fold is exact. `isGitPart`'s `toLowerCase() === '.git'` is also exact with an ASCII fold: no non-ASCII letter lowers to ASCII `g`, `i` or `t` in a 4-unit result. The judge pins `.GIT. .` and `.gİt`.
- `norm` (l50) and `full` (l53) lower with `toLowerCase()` on win32. The port lowers A-Z only (KD-2).
- `fold_to`, `fold` and `norm` require `len(text) <= 2^30` (MAX_TEXT, LMAPI-N2). Hand has no such bound; the host never passes such texts.

## Run

```
python3 bench/l3/writeguard/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/writeguard/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/writeguard/run.py --only perf --rounds 21   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 62c32494:src/backend/write-guard.ts`), or `--lair-copy DIR` holding that file at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 36 lines in 5 ranges (9-29, 37-38, 45-55, 57, 89). Each range is asserted once against the file at 62c32494 by line number, first line and hash. Glue fns give the lines their free names:
- `precheck(target)`: l38;
- `headNames(process, given, target)`: l45-l57 for one root. `process` is a parameter, so `process.platform` picks posix or win32. `realCwd` / `realRoot` are markers;
- `hasGit(names)`: l89.

`node:fs` and `node:path` are never loaded. `spec.ts` is `lair.ts` with KD-2: the three win32 `toLowerCase()` texts are replaced by an ASCII A-Z lower.

Case kinds: C (reasons), D (`DEVICE`), G (`isGitPart`), W (`windowsUnknown`), T (precheck), H (platform, given, target → norm | full | matched | tail offset | names | `.git`), L (a name list → `.git`).

Perf cells:
- winunk: `windows_unknown` + `target_precheck` on a win32 path with no `:` after the drive and no device name, so every byte is read. M is an 80 B path of 6 parts ×4096. L is a 64 KB path of 4,000 parts ×16.
- names: `names_of(tail, win32)` + `has_git_part` on a tail with no `.git` name. M is 8 parts ×4096. L is 10,000 parts ×4.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-2 | intent | `toLowerCase()` in `norm` (l50) and `full` (l53) on win32 lowers every Unicode letter (`İ`, `Ä`, Greek, Cyrillic, ...). The port lowers A-Z only, and keeps every byte length. | spec.ts (ASCII A-Z lower) |

There is no KD-1. `DEVICE` and `isGitPart` agree with the ASCII fold, and the cases include non-ASCII letters for both.

## Results (2026-12-04, Mac)

- Source: 36 lines in 5 ranges match 62c32494, each asserted once.
- Cases: 7454 in total: H 5028, W 558, T 488, D 486, G 459, L 434, C 1. They are boundary pins plus 3000 random cases (seed 1).
  - The pins cover: the device names with `.`, ` `, `$`, digits and `¹²³`, in mixed case; `.git` with trailing dots and spaces, `.gİt`; `\\?\`, `\\.\`, `//?/`; drives with and without a slash; `:` after the drive; `~`, `$`, `%`, NUL; heads with trailing separators, a head equal to the target, a head that is a prefix of a name, non-ASCII heads, and both platforms.
  - rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
  - KD judged by spec: 534 (KD-2, all H).
- Mutants (rs/rust): 16 of 16 killed (see `run.py` MUTANTS).
  - Rejected by `ensures`: dev_nul, dev_sup3, trim_space, git_case, precheck_tilde, norm_back, head_sep. Rejected by `call_requires`: names_empty.
  - Detected by the cases: dev_last (44), unc_dot (2), drive_rest (3), fold_slash (2318), tail_units (28), names_posix (850), git_any (133), reason_text (1).
- Structure: 29 fns in root.pruv and 29 in hand, with the same names in the same order. Diff 0.

### Perf (Mac only, PC re-measure pending; loaded: load average 70-90; median; ratio = Pruv / hand)

Two runs, 21 and 41 rounds. Allocations are equal in every cell: names 40,052 (L) and 40,960 (M) per round, winunk 0.

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| winunk, 21 rounds | 0.993 | **1.067** | 0.956 | 0.942 |
| winunk, 41 rounds | 0.978 | **1.211** | 0.961 | 1.017 |
| names, 21 rounds | 0.917 | 0.941 | **1.395** | 1.043 |
| names, 41 rounds | 0.980 | **1.079** | 1.013 | **1.124** |

Hand and Pruv are timed in alternation, round by round, on the Mac. The Mac was busy with other work, so cells move by 0.1-0.4 between runs. Only rs/rust winunk L is over 1.05 in both runs. The numbers are not a gate result: Mac only, PC re-measure pending (the PC Linux lane is off).

- rs/llvm names over 1.05 (M 1.395 in one run, L 1.124 in the other): `names_of` pushes one `String` per name. LMAPAY-P1 / LGLLVM7-O1, and LG-LLVM-8 (per-push cost about 1.1-1.4x on rs/llvm). Kept off the gate.
- rs/rust winunk L (over 1.05 in both runs) and names L (in one run): open, to be measured again on the PC.

## Gaps

- LMAPAY-P1 / LGLLVM7-O1 / LG-LLVM-8: rs/llvm `vec_push` of `String` in `names_of` (perf above).
- LMAPAL-G2: the reason texts and codes as fns.
- LMAPI-N2: the `len(text) <= 2^30` requires on `fold_to`, `fold` and `norm`.
- The host keeps `lstat`, `realpath` and Node's path module (not pure).

## Contracts

- Reasons: exact codes, exact texts and lengths. `write_check_ok` is exactly `reason == 0`.
- `lower`, `is_slash`, `is_sep`: exact. `trim_dots`: everything dropped is `.` or ` `, and the last byte kept is not.
- `digit_end`: `at + 1` exactly when `t[at]` is a digit, `at + 2` exactly on `¹²³`, else 0.
- `device_at` / `device_name`: `nul` and `com1` match; a match starts with one of `c p a n l` in either case and has at least 3 bytes.
- `is_git_part`: a match has at least 4 bytes and starts with `.`. `.git` and `.GIT.` give true.
- `windows_unknown`: `:` at index 2 or later gives true, `x:` gives true, `//?/` gives true, `''` gives false.
- `target_precheck`: exact (empty, a leading `~`, or a NUL, `$` or `%` anywhere).
- `fold_to`: `len(result) == hi`. On posix the result is `text[..hi]` byte for byte. `fold` and `norm` follow. `norm` has no trailing `/` or `\`.
  - The per-byte win32 ensures (`/` as `\`, A-Z lowered, other bytes kept) was dropped: the solver gave up on it. The cases cover it (the fold_slash mutant fails 2318 of them).
- `units`: 0 ≤ result ≤ 2·bytes.
- `head_match_matched`: exact both ways. `head_match_tail`: 0 ≤ result ≤ 2·len(head); 0 for an empty head or a shorter `full`; an ASCII head equal to `full` gives its length.
- `names_of`: at most `len(tail)` names. An all-`/` tail gives no names; a non-empty tail with no `/` or `\` gives one name.
- `has_git_part`: an empty list gives false.
