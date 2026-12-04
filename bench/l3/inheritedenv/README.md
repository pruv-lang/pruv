# inheritedenv (LMAP-BS)

The pure parts of Lair `src/host/inherited-env.ts` at commit `e148099a`, ported first to hand Rust (`hand/inheritedenv.rs`) and then to Pruv (`root.pruv`). Both have the same 30 fns in the same order.

- **Ported:** the SESSION_ONLY / LAIR_RUNNER key matchers, PROFILE_HOME_PART, XDG_KEYS, normalizeDir, isUnder, the session flags (l67-69), the per-key drop verdict (l78-84), the fake-home verdicts (l88-89), the account-dir / XDG drop (l121-127, l142-148), and the PATH keep filter (l132-136).
- **Not ported:** fs / os access (realDirectory, osUserHome), env mutation, and the APPDATA move.

## Pieces

| file | what |
|---|---|
| `hand/inheritedenv.rs` | hand Rust, the shape reference and the perf floor |
| `root.pruv` | the Pruv port, verified (`pruv.json`) |
| `judge.mjs` | Node runs the exact source lines (run.py checks each range by line number, first line and sha256) and prints the expected output for each case |
| `harness.rs` | runs hand and Pruv on every case, and times both for perf (counting allocator) |
| `run.py` | `--only cases\|mutants\|perf\|structure`, `--lair-copy DIR` (a folder holding the source at e148099a instead of the Lair repo) |

Run: `python3 run.py` (all), or `python3 run.py --only cases`.

## Known differences (judged by Node, so they are not counted as failures)

`spec2.ts` is `lair.ts` with KD-2. `spec.ts` is `spec2.ts` with KD-3 as well. A case whose `lair.ts` output differs from `spec.ts` is tagged KD2 or KD3, and the port must match `spec.ts`.

| id | Lair | port | where it shows |
|---|---|---|---|
| KD-2 | on Windows, `toLowerCase()` lowers any letter | lowers ASCII A-Z only | Windows paths with É, İ, … (81 N cases) |
| KD-3 | node `path.win32.resolve` | the port's own Windows resolve: `X:`+sep is a drive root, a leading sep takes the cwd's drive root, anything else is relative to the cwd | drive-relative `C:foo`, UNC `\\srv\share` and `//srv` only (44 N, 39 U, 4 K, 4 Q, 4 X cases) |

On posix, normalizeDir matches node's `path.posix.resolve` exactly, including `\` inside a segment and a trailing `\`.

## Results (2026-12-04, Mac only, PC remeasure owed)

- **Cases:** 7,340 per backend (seed 1, 3,000 of them random). 0 unexplained differences on rs/rust and on rs/llvm. 176 KD cases are judged by the spec.
- **Mutants:** 23/23 caught. 22 are detected by the cases; `fake_profile_any_os` is rejected by its `ensures`.
- **Structure:** 30 fns, same names in the same order.
- **Perf:** drop_key M is 1 key × 1,000 reps, L is 10,000 keys. path_kept M is 20 entries, L is 10,000 entries. Both use 3 dropped dirs. The hand and Pruv rounds alternate. The ratio is Pruv / hand (median of 21 rounds).

| cell | rs/rust | rs/llvm |
|---|---|---|
| drop M | 0.581 | 1.023 |
| drop L | 0.900 | 0.990 |
| path M | 0.942 | 0.920 |
| path L | 0.799 | 1.017 |

An earlier 11-round run gave rs/llvm path L = 1.232. That cell is recorded under LG-LLVM-8 and excluded from the gate; the 21-round rerun gave 1.017. Allocations match hand in every cell.

## Open gaps (by row id, not worked around)

- **LMAPAS-G1:** `string | undefined` is a `(has, text)` pair.
- **LMAPBB-G1:** there is no HashSet; the dirs list is scanned directly.
- **LG-LLVM-8:** see Perf above.
