# updpack (LMAP-PE, re-ported in LMAP-ACG)

Pure update-package decisions from Lair commit `dc75b4738`. The runner cuts the judged lines by number, checks each range by sha256, wraps them in host stubs and executes them in Node with controlled filesystem inputs. No Lair text is stored in this folder.

Judged ranges: `src/desktop/update/download.ts` 55–58 (`rangeMatches`), 79–83 (`archiveExtension`), 91–100 (the part, reset and space prechecks of `downloadAsset`), and `src/desktop/update/apply.ts` 16–18 (`linuxJob`).

| Entry | Lair source | Result |
|---|---|---|
| `archive_ext(path: str) -> ArchiveExt` | `src/desktop/update/download.ts:79–83` | `TarGz` for the ASCII case-insensitive `.tar.gz` suffix, `Zip` otherwise |
| `range_ok(header: str, offset: usize, total: usize) -> bool` | `download.ts:55–58` | True for a complete ASCII-trimmed `bytes <start>-<end>/<total>` header with matching start and total |
| `part_action(name: str, sha: str) -> PartAction` | `download.ts:92` | `Delete` for another package's `.part` file, `Keep` otherwise |
| `part_reset(part_size: usize, asset_size: usize) -> bool` | `download.ts:93–94` | True when the existing part exceeds the asset size |
| `space_short_mib(free: usize, size: usize, offset: usize) -> Option<usize>` | `download.ts:95–100` | `None` when space suffices, otherwise the required MiB rounded up from three times the full asset size |
| `linux_job(platform: str) -> bool` | `src/desktop/update/apply.ts:16–18` | True for the literal prefix `linux-` |

## Step 0 and behaviour classification

- **Intent.** The host passes `new URL(url).pathname` with the original string as the parse-failure fallback. The judge computes that input with Node's URL parser and separately runs Lair's extension function.
- **Intent.** The host passes an empty string for a missing Content-Range header. The parser requires exactly one space after `bytes` and an ASCII digit run in every field. The port preserves Lair's syntax-only check of the end field, including when the end is smaller than the start.
- **Intent.** Compare the part suffix, remaining prefix length and prefix bytes in place. The host enumerates files, deletes the indicated entries and resets the offset to zero after removing an oversized part.
- **Intent.** The host computes free bytes from `statfs` and handles `toLocaleString`, `t(...)` and errors. The threshold uses bytes remaining, and the error value uses the full asset size.
- **Accident.** JavaScript `Number` rounds large decimal strings. The parser saturates at `10^17`, continues checking all digits and preserves equality in the judged range. Range offset and total and both reset sizes are at most `2^53-1`. Space inputs satisfy `offset <= size <= 2^51` and `free <= 2^53-1`.
- **Bug.** No changes to upstream update behaviour are proposed.
- **KD.** The two Unicode policies below are explicit spec choices. The judge feeds the spec result to both Rust lanes.

| KD | Lair and port behaviour | Cases |
|---|---|---|
| KD-1 | JS Unicode lowercasing and ASCII folding agree on whether the suffix is `.tar.gz`. Kelvin sign folds to `k`, which the suffix does not use, and dotted capital I also cannot produce a suffix letter. | 3 tagged probes covering both acceptance and rejection |
| KD-2 | JS trims Unicode whitespace. The port trims only ASCII space and bytes 9–13. | 3 tagged headers using NBSP, BOM and Unicode line/paragraph separators |

Both ports walk bytes as `u8` and index with `usize` (LMAPHE-S1). Sizes and offsets are `usize`; `read_decimal` returns a `Decimal { end, value }` record. All entries are allocation-free. The structure check compares functions, types and loop counts of `root.pruv` and the hand Rust (0 differences).

## Gaps

| ID | Impact |
|---|---|
| LMAPBE-G1 | WHATWG URL parsing stays on the host. |
| LMAPJE-P1 | Tiny cross-object entry calls can dominate the LLVM lane. |

## Running

From the repository root, with Node supporting TypeScript stripping and the repository's Rust/LLVM compiler tooling:

```sh
python3 bench/l3/updpack/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/updpack/run.py --only mutants --lair-copy DIR
python3 bench/l3/updpack/run.py --only perf --rounds 5 --cells M,L
```

`DIR` contains `src/desktop/update/download.ts` and `src/desktop/update/apply.ts` from `dc75b4738`. Omit `--lair-copy` to read them with `git show` from the Lair checkout named by `LAIR_REPO` (default `~/Projects/lair`). Omit `--only` to run all three modes. The runner writes generated output under this item's `work/` directory and tests both rs/rust and rs/llvm. Mutation checks fail if any single-edit mutant survives compilation and the case comparison.

M measures 100,000 headers and 100,000 part names, plus tiny space, archive and Linux loops. L measures one million part names, including 200-byte names, and 4,000-byte archive paths. Fixture allocation happens before measurement. Timed rounds alternate between hand and Pruv. The harness emits one JSON row per benchmark and lane with median time, per-call time, allocations and peak heap of one pass, and a result checksum; max RSS comes from one pass per lane in its own process.
