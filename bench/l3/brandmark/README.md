# Brandmark

Four UTF-8 kernels from Lair `src/renderer/brand.ts` at commit `8bd72631`.
`hand/brandmark.rs` and `root.pruv` share the same comparisons, reservation
and append order. The SVG assets, URI encoding and default size are supplied
by the host. The label is appended verbatim. The port accepts valid UTF-8
inputs up to 16 MiB each and integer sizes from 0 to 1,000,000.

`judge.mjs` checks each reference block against the source line by line and
runs the extracted code with fake SVG assets and injected URIs. `run.py`
checks implementation structure, compares hand and Pruv with the judge on
rs/rust and rs/llvm, and tests single-edit mutants. `harness.rs` also times
four cells and compares full output checksums outside the timed loops.

From the repository root, with Node 22.13+, Rust, clang, pruvc-rs and
`itoa` 1.x in the Cargo source cache (or `ITOA_SRC` pointing to its
`src/lib.rs`):

```sh
python3 bench/l3/brandmark/run.py --lair-copy work/lmapir/lair-copy
python3 bench/l3/brandmark/run.py --only perf
```

Omit `--lair-copy` to read the pinned source with `git show` from the
local Lair checkout. Use `--only cases` or `--only mutants` for a single
check. The M cells use two 64 KiB URIs with a last-byte difference.

| Difference | Lair behavior | Port and spec judge |
| --- | --- | --- |
| KD-1: inherited object keys such as `constructor`, `toString`, and `__proto__` | The inherited entry is truthy and can produce an image with `src="undefined"`. | The engine is unknown and uses the letter mark. The spec judge applies `Object.hasOwn` to the Lair lookup and checks both brand and label. |

Contracts prove the engine codes, exact byte lengths for every rendering
branch, the Codex color text, the engine name in other colors, and verbatim
label bytes. The integer append model tracks length and character class.
The judge compares the complete HTML, including the decimal digit values.
