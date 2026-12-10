# Firefox profiles INI benchmark

Ports `parseIni` (85–101, with the section type at line 83) and the pure profile selection and ordering
(106–121) from `src/desktop/browser/import/detect.ts` at Lair commit `dc75b4738`. The host supplies the decoded
text. Reading files, joining paths, and checking for `logins.json` or `cookies.sqlite` are host responsibilities.

`firefox_profiles(text)` returns `Vec<Profile { id, name, relative }>`. A missing or empty name reuses the path.
The scanner keeps the current `Section` (a `Header` enum and the last span written for each key) and flushes it on a
new header and at EOF into `Vec<Entry>` or the defaults `Vec<Span>`. Each entry gets the index of the first equal
default (else the number of defaults), and a stable sort by that rank (`vec_sort_by_key` over `Ranked { rank, at }`)
gives the order. An empty span means "absent", because the Lair rule is JavaScript truthiness on a string. Both
implementations reuse the ECMAScript `space_len` classifier from [resultfacts](../resultfacts/README.md).

## Running

Use Python 3.9+, Node 20+, Rust, and an existing Rust Pruv compiler. Put Clang
from LLVM 22 on PATH for the LLVM lane, or set `CLANG`.

```sh
export PRUVC_RS=/path/to/pruvc
python3 bench/l3/firefoxini/run.py
python3 bench/l3/firefoxini/run.py --only hand
python3 bench/l3/firefoxini/run.py --only cases --smoke --lair-copy /path/to/lair-copy
python3 bench/l3/firefoxini/run.py --only perf
```

The default run checks structure (the same fns and types as the hand, with the same loops and pushes per fn),
compares hand and both compiler backends with Node, and runs the mutants. Other modes are `--only judge` (source
check and case generation), `--only mutants` and `--only perf`. `--smoke` limits random cases to 100 and explicit
timing to one round. run.py reads the pinned commit from the Lair repository (`LAIR_REPO`), or from `--lair-copy`
(a folder holding the source file at that commit), asserts the three line ranges by number and sha256, and writes
them into a temporary `lair.ts` that Node runs. The harness prints each profile as `hex(id):hex(name):relative`.
Timing reports the median nanoseconds and allocations per call, a checksum, the peak heap of one call and the max
RSS, for M (3 profiles, 1 install) and L (200 profiles, 5 installs), alternating hand-first and Pruv-first rounds.

## Representation and proof scope

Pruv requires input below 400,000,000 UTF-8 bytes to establish vector growth bounds. The verified contracts cover
span bounds, trimmed edges, byte equality, profile name recognition, the first matching default rank, and what each
flush appends. The full parser equivalence and the stable output order are checked end to end by the Node oracle.

Spellings forced by the language, written the same way in the hand where they have a meaning there:

- the rank key returns `i64` and takes no `requires`, so it clamps before the cast (the clamp never fires);
- the default span is rebuilt as a new `Span` when pushed (a field payload cannot be moved into a Vec);
- `copy_span` checks the char boundaries and `at < len(entries)` is checked after the sort (both always true);
- `push_default` takes the text only to state its bounds.

## Results (PC Linux, main bdbe6125 + the LMAP-ACL re-port, 2026-12-11)

- Structure: 0 differences from the hand (12 fns, 6 types).
- Cases: 3044 (13 labelled, 25 whitespace code points, 3000 random with seed 1, and 6 fixed cases added by this
  re-port); hand, rs/rust and rs/llvm have 0 differences.
- Mutants: hand 9 of 9 detected by cases; rs/rust and rs/llvm 10 of 10 killed each (6 detected by cases; the
  verifier rejects `wrong-default-match`, `rank_last_default`, `profile_empty_digits`, `default_empty`).
  `default_empty` does not change the output, so it is a Pruv-only mutant that the verifier has to reject.
- Perf smoke: median of 9 alternating rounds, ratio Pruv / hand. Loaded run (1-min load up to 30), so read the ratios,
  not the nanoseconds. Allocations, peak heap and max RSS are equal in every cell.

| back end | cell | hand / Pruv ns | ratio | allocs | peak heap B | before the re-port (flat spans): Pruv ns, ratio, allocs |
|---|---|---|---|---|---|---|
| rs/rust | M | 1211 / 856 | 0.71 | 10 | 509 | 402, 0.66, 6 |
| rs/rust | L | 73086 / 49479 | 0.68 | 411 | 29948 | 19559, 0.60, 14 |
| rs/llvm | M | 1229 / 854 | 0.69 | 10 | 509 | 400, 0.65, 6 |
| rs/llvm | L | 79110 / 57319 | 0.72 | 411 | 29948 | 22072, 0.69, 14 |

The new result owns two Strings per profile, in the hand and in Pruv alike.
