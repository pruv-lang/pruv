# Browser upload names (LMAP-ML)

This port covers the pure parts of Lair's `src/backend/browser-upload.ts` at commit `b7af0679`. The oracle checks the pinned source line by line before evaluating the three function bodies with TypeScript annotations removed.

| Piece | Role |
| --- | --- |
| `root.pruv` | Pruv entries `copy_name`, `ext_start`, `unique_n`, `unique_name`, and `same_record` |
| `hand/uploadnames.rs` | Hand-written Rust reference |
| `judge.mjs` | Lair pins for `copyName` (29–33), `uniqueName` (35–44), and `sameAsRecord` (149–153), plus Node's `path.posix.parse` for extension offsets |
| `harness.rs` | Stdin case driver for hand, rs/rust, and rs/llvm. It emits one result per case. Text fields are hex UTF-8 with `-` for empty text. |
| `run.py` | Structure and case comparison, six hand mutants, and three smoke timing cells |

## Host boundary

All filesystem and browser behavior stays with the host and is outside the harness. The host passes its taken-name Set as LF-separated text. An empty string represents an empty Set, candidate names are non-empty, and names contain no LF. The host updates its Set with the chosen name. The judge counts membership probes in the real `uniqueName` to obtain the 1-based round. It converts Node's UTF-16 extension start to a UTF-8 byte offset. The candidate slicing guard's `is_char_boundary` else branch is unreachable because `ext_start` returns the offset of an ASCII dot or the end of the string. Record sizes are nonnegative JavaScript safe integers. The host supplies the SHA presence bit and string fields.

## Known difference (KD)

| Entry | Accepted difference |
| --- | --- |
| `copy_name` | Lair's `slice(0, 200)` counts UTF-16 code units. When unit 200 is the first half of a surrogate pair, JavaScript keeps a lone high surrogate. The port drops the pair, and the judge applies the same cutback before encoding the expected output. Pruv inputs are valid UTF-8. |

## Run

From this directory, run `python3 run.py --only judge --lair-copy <dir>` for the structure check and oracle. Set `LAIR_REPO=<lair repo>` to read the pinned commit with `git show`, or pass `--lair-copy` with a directory holding `src/backend/browser-upload.ts`. Node and Python 3 are required. The default suite has 55 edge cases and 100 seeded random cases. Use `--seed` and `--random` to vary the suite.

From the repository root, use the PC Linux x86-64 cell with Rust and clang:

```sh
bash work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/uploadnames/run.py --lair-copy <dir>'
```

The compiler defaults to `pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` to override it. Use `--only hand`, `--only cases`, `--only mutants`, or `--only perf` to select a run. With no selector, the runner compares all three lanes and checks all six mutants. Add `--smoke` for one timing round, or use `--only perf --rounds 4` for repeated timing. The cells are `unique-L` (301 occupied names), `copy-tiny` (one million calls with `report.pdf`), and `copy-M` (roughly 1 KiB with separators and spaces). On machines without `rustc`, the runner skips the compiled lanes, mutants, and timing.
