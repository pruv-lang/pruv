# pathstore (LMAP-OX): engine path store decisions

Port of the pure decisions of Lair commit **ebf521df** `src/backend/engine-paths.ts`. The path limit 4096 comes from
`src/backend/input-limits.ts` l2 (`ENGINE_PATH_MAX`), the engine order from `src/shared/contracts.ts` l463.

| Pruv entry | Lair lines | behaviour |
|---|---|---|
| `path_usable` | 27-29 | The host picks the string and passes it: non-empty, within the UTF-16 unit limit, absolute for the path style. |
| `load_accepts` | 37-40 | Version, platform and home match and `paths` is a JSON object that is not an array. Kind code: object 0, array 1, other 2. |
| host loop over engines | 41-44 | Calls `path_usable` for each `ENGINE_IDS` entry and keeps usable values only. |
| `set_verdict` | 87-89 | 0 set, 1 clear (null), 2 reject a bad path. |
| `rollback` | 90-96 | After a failed write: 0 restore the previous value, 1 delete the key. |
| `cause_head_end` | 61-65 | UTF-8 byte offset of the end of the error-message regex group, 0 when it does not match. The host picks the matched text, then a string `code`, then `unknown error`. |

Host: file I/O, JSON parsing, OS and home lookup, the in-memory map, the write queue and locks, the error class.
Hand Rust walks bytes as `u8` and positions as `usize` and never widens bytes to `i64` (LMAPHE-S1).

## Behaviour classification

- Intent: a valid absolute path is stored as given. A load accepts only a store written for the same platform and
  home, and a failed write restores the previous in-memory state.
- Intent: absoluteness follows Node v26.4.0 `path.posix.isAbsolute` / `path.win32.isAbsolute`. POSIX needs a leading
  `/`; Windows accepts a leading slash or backslash, or an ASCII drive letter, colon and separator. UNC server and
  share names are not checked separately.
- Bug: none changed.
- Accident: the JS string length is in UTF-16 units (KD-1). The error head `[^,]+` takes spaces and newlines up to the
  first comma and needs at least one character after `: `.

The Node judge compares the original lines one by one, then runs them with types stripped. File reads and writes are
controlled by the cases. Path length is also compared with an independent per-code-point judge. Cases cover ASCII, BMP
and emoji paths of 4095 / 4096 / 4097 units, both path styles, load-accept combinations, write failures, and error
messages with code fallback.

## How to run

```sh
python3 bench/l3/pathstore/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/pathstore/run.py --only mutants --lair-copy DIR
python3 bench/l3/pathstore/run.py --only perf --rounds 5 --cells M,L
```

Without `--only` all three modes run. `DIR` holds `src/backend/engine-paths.ts`, `src/backend/input-limits.ts` and
`src/shared/contracts.ts` of `ebf521df`. Generated files go to `work/`.
