# pathstore (LMAP-OX, re-shaped by LMAP-ACB): engine path store decisions

Port of the pure decisions of Lair commit **dc75b4738** `src/backend/engine-paths.ts`. The path limit comes from
`src/backend/input-limits.ts` l2 (`ENGINE_PATH_MAX`), the engine order from `src/shared/contracts.ts` l466.

| Pruv entry | Lair lines | behaviour |
|---|---|---|
| `path_usable(str, usize, Style { Posix, Win32 }) -> bool` | 27-29 | The host picks the string and passes it: non-empty, within the UTF-16 unit limit, absolute for the path style. |
| `load_accepts(bool, bool, bool, RecordKind { Object, Array, Other }) -> bool` | 37-40 | Version, platform and home match and `paths` is a JSON object that is not an array. |
| host loop over engines | 41-44 | Calls `path_usable` for each `ENGINE_IDS` entry and keeps usable values only. |
| `set_verdict(Option<String>, usize, Style) -> SetVerdict { Set, Clear, Reject }` | 87-89 | `None` (null) clears; a usable path is set; any other path is rejected. |
| `rollback(bool) -> Rollback { Restore, Delete }` | 90-96 | After a failed write: restore the previous value, or delete the key when there was none. |
| `cause_head_end(str) -> Option<usize>` | 61-65 | UTF-8 byte offset of the end of the error-message regex group, `None` when it does not match. The host picks the matched text, then a string `code`, then `unknown error`. |

Host: file I/O, JSON parsing, OS and home lookup, the in-memory map, the write queue and locks, the error class.
Hand Rust walks bytes as `u8` and positions as `usize` and never widens bytes to `i64` (LMAPHE-S1). Enums are passed
by value (LMAPPLAN176-G1) and `set_verdict` takes `&Option<String>` in both (no `Option<str>`, LMAPAAE-G1).

Not proven: that `set_verdict` returns `Set` exactly when `path_usable` accepts the payload. A contract cannot pass the
`String` payload to the `str` parameter (`type/type_mismatch`, LMAPAAZ-L1); the cases cover the split.

## Behaviour classification

- Intent: a valid absolute path is stored as given. A load accepts only a store written for the same platform and
  home, and a failed write restores the previous in-memory state.
- Intent: absoluteness follows Node v26.4.0 `path.posix.isAbsolute` / `path.win32.isAbsolute`. POSIX needs a leading
  `/`; Windows accepts a leading slash or backslash, or an ASCII drive letter, colon and separator. UNC server and
  share names are not checked separately.
- Bug: none changed.
- Accident: the JS string length is in UTF-16 units (KD-1). The error head `[^,]+` takes spaces and newlines up to the
  first comma and needs at least one character after `: `.

No Lair text is kept in this folder: `run.py` cuts seven line ranges by number, checks each by sha256 and runs them
in Node with types stripped. File reads and writes are controlled by the cases. Path length is also compared with an
independent per-code-point judge. Cases cover ASCII, BMP and emoji paths of 4095 / 4096 / 4097 units, both path styles,
load-accept combinations, write failures, and error messages with code fallback.

## How to run

The Lair repository is `$LAIR_REPO` (default `~/Projects/lair`). Without it pass `--lair-copy DIR`, where `DIR` holds
`src/backend/engine-paths.ts`, `src/backend/input-limits.ts` and `src/shared/contracts.ts` of `dc75b4738`
(`work/gapfix14c7/prep_lair_copy.py bench/l3/pathstore` makes one).

```sh
python3 bench/l3/pathstore/run.py --only structure
python3 bench/l3/pathstore/run.py --only cases --seed 1 --random 4000
python3 bench/l3/pathstore/run.py --only mutants              # add --no-verify to make the cases kill them
python3 bench/l3/pathstore/run.py --only perf --rounds 9 --cells M,L
```

Without `--only` all modes run. `--only mutants` runs the cases first. Generated files go to `work/`.

## Results (2026-12-11, LMAP-ACB, main eec04644 + LMAP-ACA)

- Cases: 4583 (4000 random with seed 1, 547 earlier fixed, 36 new fixed), 0 differences on hand, rs/rust and rs/llvm.
- Mutants: 7. With the verifier 3 are rejected and 4 killed by cases; with `--no-verify` all 7 are killed by cases.
- Structure: 0 differences (9 functions, 4 types).
- Perf smoke (PC Linux, 9 rounds; Pruv / hand time). No cell allocates; max RSS is equal in every cell.

| cell | rs/rust | rs/llvm |
|---|---|---|
| `path_usable` M | 0.993 | 1.043 |
| `set_verdict` M | 1.010 | 0.998 |
| `load_accepts` M | 1.000 | 1.028 |
| `path_usable` L | 1.006 | 1.011 |
| `cause_head_end` L | 1.001 | 0.996 |
