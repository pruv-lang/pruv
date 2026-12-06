# LMAP-NV: Lair `session-file-checks.ts` (file-list verdicts and places) in Pruv

A port of the pure decisions of Lair `src/backend/session-file-checks.ts` at commit **ec8f9b03**, in the LMAP-O judge
form. `run.py` takes the exact Lair lines (from `git show ec8f9b03:...` in /Users/spica4345/Projects/lair, or from
`--lair-copy <dir>` holding `src/backend/session-file-checks.ts`): line 14, 16-65 (`checkSessionFileItems`) and 71-90
(`placeFileItems`), each pinned by a sha1. `judge.mjs` runs `lair.ts` and `spec.ts` (identical) in Node behind a host
prelude with per-case hooks (fake lstat / access / realpath / within / sensitivePath / pathState / withinPath).
Every case is compared on four lanes: Node lair.ts, Node spec.ts, hand Rust (`hand/filecheck.rs`), and Pruv
(`root.pruv`) on rs/rust and rs/llvm.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/filecheck.rs` |
|---|---|
| the ladder of `checkSessionFileItems` 38-63 (outside rule, available, problem, read denied, generated / copied exemptions, sensitive, outside state, outside note, size / mtime set) | `file_verdict(flags) -> i64`, one packed input and one packed result |
| `Boolean(root && withinPath(root, folder))` and `!inside && temps.some(...)` | `place_flags(bits) -> i64` |
| `relative(root, folder)` + `.split(sep).join('/')` | `place_folder(inside, root, folder, sep_is_slash) -> String`: one byte walk, borrowed slices, `/` joins |

Host side: `lstat` / `access` / `realpath`, the promise memos, `mapLimit`, the `wire(...)` note texts, `item` mutation, and
the callees `within`, `outsideProject`, `sensitivePath`, `pathState`, `withinPath` (no copyable port in bench/l3, so the
host passes each answer as a flag). The host maps raw errno strings with a fixed table (EACCES / EPERM -> 1, ENOENT /
ENOTDIR -> 2, other -> 0).

### Bit layouts (packed `i64`, LMAPJE-P1: no 13-bool-arg entry)

`file_verdict` input: 0 for_restart, 1 kind_attachment, 2 mode_copy, 3 root_known, 4 in_root, 5 outside_project,
6 has_info, 7 info_is_file, 8 info_is_link, 9-10 errno (0 other, 1 denied, 2 missing; read only without info),
11 read_denied, 12 via_generated, 13 sensitive, 14 path_state_ok, 15 kind_result. Result: 0 available, 1-2 problem
(0 none, 1 denied, 2 missing), 3-4 note (0 none, 1 sensitive, 2 outside), 5 modified_at set, 6 size set.

`place_flags` input: 0 has_root, 1 within_root, 2 under_temp. Result: 0 inside, 1 temporary.

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

## Known differences (KD) and gaps

- KD-1: `relative()` of two real paths is the tail after the root; paths with `..` or doubled separators are not
  judged (real paths are normalised by the host). The TS `sub === '.'` branch never fires (`relative(a, a)` is `''`).
- KD-2: the TS branch `else if (outside && item.available)` at line 62 is dead (a copied attachment is never outside);
  the port keeps it so the structure matches (a mutant of its note alone would be equivalent).
- KD-3: the host computes the callee flags up front; they are pure, so the TS laziness is unobservable.
- Windows path comparison is the host's `withinPath` flag (case-insensitive there); the judge only fakes a plain prefix.
- Gap rows: LMAPJE-P1 (bool-arg ladder, answered with packed i64), LMAPIW-P1 (note texts are codes).

## Run

```
python3 bench/l3/filecheck/run.py --lair-copy <dir>          # all: structure, cases, mutants, perf
python3 bench/l3/filecheck/run.py --only cases|mutants|perf
```

`file_verdict` requires only `0 <= flags < 65536`; `place_folder` the text lengths (<= 4000000); no per-element `forall`.
