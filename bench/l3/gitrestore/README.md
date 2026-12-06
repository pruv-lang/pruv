# LMAP-IO · Git change counts and restore protection notes

Reference: Lair commit `8bd72631`. The hand Rust port is `hand/gitrestore.rs`; `root.pruv` has the same functions, loops, borrows and allocation sites.

| Lair source | Port |
| --- | --- |
| `src/renderer/git-panel.ts` 692–728 | `dirty_kinds`, `dirty_chips` |
| `src/backend/file-restore.ts` 101–114, 144–167 | `reason_note`, `reason_wire_code`, `protect_order`, `protect_note` |
| same file, 170–172 | `excluded_at` |
| same file, 188–193 | `safe_parts_ok` |

DOM cards, translation, `wire` / `WireError` / `wireReason`, file system and checkpoints stay in the host.

## Host inputs and result codes

- `dirty_kinds` takes equal-length path, kind and untracked columns. Kinds are added 0, deleted 1, modified 2, conflict 3; untracked is 0/1. Priority is conflict > untracked > deleted > added > modified. It returns `(M, A, D, !, U, unique paths)`. `dirty_chips` takes those six values and returns the indexes of the nonzero first five; an empty result means no card.
- Reason codes 0–10 are `other-session, shared, later, mixed, unconfirmed, outside, changed, overlap, broken, branch-excluded, unknown`. The protection columns are unique code, title, has-title (0/1) and untitled (0/1), all the same length. `protect_note` does not read the untitled column; it only affects wire keys. Each title is bounded to 99,000,000,000 UTF-8 bytes to prove the String cap.
- Wire codes 0–10 are the plain `wireWork.restore.protect.*` key of that reason. With a title and not untitled (an empty title counts), reasons 0 and 1 give 11 (`otherSessionNamed`) and 12 (`sharedNamed`); the host passes the title argument only for codes >= 11. For several reasons the host builds the wire text from `protect_order` and `reason_wire_code`.
- `excluded_at` returns the first matching index or -1; the host reads the reason at that index.
- `safe_parts_ok` takes the host's `isAbsolute` answer. The POSIX leading slash is also checked in the core, so a POSIX host may pass `false`; Windows needs `win32.isAbsolute` for forms like `C:/x`.

## Run

Needs Node 22.13+, Rust, Clang and a release pruvc. `run.py` reads the pinned files with `git show` from `LAIR_REPO` (default `~/Projects/lair`), or from `--lair-copy DIR` holding `git-panel.ts` and `file-restore.ts`. The judge asserts every used source line at its line number and evaluates only those slices.

```sh
python3 bench/l3/gitrestore/run.py --only structure
PRUVC_RS=/path/to/pruvc python3 bench/l3/gitrestore/run.py --lair-copy DIR
```

On PC Linux put the two files in `bench/l3/gitrestore/lair-copy/` for the run (delete it afterwards):

```sh
bash work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/gitrestore/run.py --lair-copy bench/l3/gitrestore/lair-copy'
```

`--backend rust|llvm`, `--only cases|mutants|perf|structure`, `--bench N` narrow or extend a run. Perf is smoke only and does not gate.

## Known differences and gap rows

| Item | Handling |
| --- | --- |
| KD-1 | `other-session` with no title: TS prints `undefined`, the port prints an empty title. The judge records both and requires the spec value. An actual empty string behaves as TS. |
| P7-1 B, `type/fixed_array_position` | No public fixed-array result; counts are returned as a scalar tuple on both sides. |
| LGCF-E1 | Contracts cannot call loop functions; `excluded_at` pins boundary cases in contracts and the Node judge checks first-match order. |
| LMAPHS-G1, LMAPHE-S1 | Byte loops on both sides; Pruv widens bytes and indexes to `i64`, hand Rust uses `u8` / `usize`. |
| LGBK-L1 | `dirty_kinds-L` on rs/llvm is 1.94–2.05x hand (borrowed-key map), kept off the gate. rs/rust is 1.02x. |

## Checks (PC Linux)

2,667 cases per backend, 0 unexplained differences, hand and Pruv agree, 5/5 mutants killed on each backend, structure diff 0 over 15 functions.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 1.9-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | dirty_kinds-M | 0.987 (0.984-1.010) | noise band (under median) |
| rs/rust | dirty_kinds-L | 1.002 (0.998-1.007) | noise band (over median) |
| rs/rust | protect_note-M | 1.003 (0.994-1.005) | noise band (over median) |
| rs/rust | excluded_at-L | 0.922 (0.917-0.926) | at or under hand |
| rs/rust | safe_parts_ok-M | 0.956 (0.950-0.958) | at or under hand |
| rs/llvm | dirty_kinds-M | 0.431 (0.430-0.433) | at or under hand |
| rs/llvm | dirty_kinds-L | 1.998 (1.983-2.005) | over hand in every run |
| rs/llvm | protect_note-M | 0.864 (0.859-0.888) | at or under hand |
| rs/llvm | excluded_at-L | 0.747 (0.738-0.751) | at or under hand |
| rs/llvm | safe_parts_ok-M | 0.997 (0.986-1.000) | at or under hand |
