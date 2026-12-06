# Local model inputs

Hand Rust in `hand/localmodelin.rs` and Pruv in `root.pruv` port pure decisions from Lair commit `417befa1`. The sources are `src/backend/requests/local-model-scan.ts`, `src/backend/requests/local-model-connect.ts`, and `src/shared/local-model-ports.ts`. The Node judge supplies expected results for both implementations on rs/rust and rs/llvm.

| Entry | Meaning |
|---|---|
| `scan_max_urls` | Maximum number of distinct URLs to scan. |
| `sample_models` | Maximum models shown per sample. |
| `name_host_max` | Maximum host code points in the default name. |
| `dedupe_urls` | Keep the first occurrence of each successfully normalised URL, up to the cap. |
| `product_of` | Look up a product code for a loopback host with path `/` and a known port. Return zero when there is no match. |
| `failed_flags` | Classify a probe as listed (1), reached without a list (2), or down (0). |
| `default_name` | Pick the first available `Local · <host>` name, using suffixes starting at 2 on collision. |
| `sample_text` | Join up to the requested number of models with `, `. |
| `scan_sample` | Render `host: models` for each server and join servers with ` / `. |

The host keeps probes, URL parsing and normalisation, account-name `toLowerCase`, `new URL().host`, the failed list non-empty test, and WireError messages.

## Encodings and known difference

`dedupe_urls` takes one `<flag><url>` line per candidate. Flag `1` means normalisation succeeded. `default_name` takes lowercased account names joined by `\n`. `sample_text` takes models joined by `\n`. `scan_sample` takes servers joined by `\n`, each encoded as `<host>\t<model>\t...`. Names, URLs, and models containing `\n` or `\t`, and empty URLs, are outside the judged range.

Case lines use UTF-8 hex for string arguments and results, with `-` for the empty string. The harness emits `hand|pruv` per case and uses decimal i64 for numeric results.

`default_name` folds only ASCII in the candidate, while the host lowercases stored names with full Unicode rules. A non-ASCII host character whose full lowercase differs yields a known-difference row (LMAPCF-G1). The judge reports `kd rows` on stderr. The port counts host code points from UTF-8 lead bytes, and the judge covers non-BMP host characters. The name loop tries at most the number of lines plus one. Each line can match at most one candidate, so the fallback after the loop is unreachable.

Hand Rust uses `u8` for bytes and `usize` for positions. Pruv uses `i64` for both (LMAPKO-G1 / LMAPLA-G1). Both store kept ranges in vectors of `i64` (LMAPLA-G1). Tiny calls correspond to LMAPJE-P1 / LMAPKR-P1.

## Running

From this directory, pass a Lair checkout containing the three pinned source files.

```sh
python3 run.py --lair-copy .lair-copy
python3 run.py --only structure
python3 run.py --only hand --lair-copy .lair-copy
python3 run.py --only cases --lair-copy .lair-copy --backend llvm
python3 run.py --only mutants --lair-copy .lair-copy
LOCALMODELIN_PC_LINUX=1 python3 run.py --only perf --rounds 5 --reps 1000
```

The structure check compares function names in order and the number of `while` statements. The mutation check reports the outcome of each of the 18 mutants and fails if any survives. The runner distinguishes proof and build failures from differences found by judge cases.

The perf smoke measures `dedupe_urls_L` (20,000 lines across 15 distinct URLs), `default_name_L` (800 occupied names), and `product_of_tiny` (a ring of hits and misses). Each large input is measured once per round. `--reps` scales the tiny cell. Execution order alternates per round. The runner reports median time, median allocation and reallocation counts per call, and the maximum paired Pruv-to-hand time ratio per cell and backend. The label is “smoke, PC Linux” with `LOCALMODELIN_PC_LINUX=1` and “smoke, loaded” otherwise.
