# Web-static negotiation

Ports from Lair commit `8bd72631`, `src/remote/web-static.ts`.

| API | Pinned lines | Result |
| --- | --- | --- |
| `cache_control(rel_key, has_hash)` | 76-80 | 0 for `no-store`, 1 for `private, no-cache` |
| `compressible_ext(ext)` | 82-83 | Exact membership in the seven extensions |
| `pick_encoding(header)` | 85 and 87-109 | 0 for identity, 1 for Brotli, 2 for gzip |
| `etag_matches(header, hash)` | 111-122 | Whether a wildcard or quoted hash matches |

The host reads files, hashes them, handles the manifest, and writes responses.
It joins header arrays with a comma and turns undefined into an empty string.
The judge checks each upstream line before executing the excerpts in Node.
Both ports borrow UTF-8 bytes, and the selection logic keeps weight ranges into
the header.

| Known difference | Specification checked by the judge |
| --- | --- |
| KD-1 | Compare normalized decimals exactly. Long fractions, values that underflow in JavaScript, and large integers can order differently when JavaScript rounds them to the same double. The upstream function maps Infinity to zero. |
| KD-2 | Only bytes 9-13 and 32 count as whitespace. JavaScript also trims such characters as NBSP, U+FEFF, and U+2028, and matches them with its q-parameter regex. |

Unicode lowercasing cannot turn a non-ASCII character into any of the ASCII
letters in `br`, `gzip`, `q`, or `W`, or into `*`. For example, `GZ\u0130P`
lowercases to `gzi\u0307p` and remains unrecognized. The ETag prefix is
case-sensitive.

From this directory, run `node judge.mjs` to emit oracle cases or
`python3 run.py --only hand` to check the Rust port. Use a Node release with
`node:module.stripTypeScriptTypes` support. The default source repository is
`~/Projects/lair`. Set `LAIR_REPO` to override it, or pass
`--lair-copy DIR` to either command to read `DIR/src/remote/web-static.ts`.

Set `PRUVC_RS` to the Rust compiler. The full runner checks structure, both
compiler backends, and five mutants per lane. Use `--only judge|hand|cases|mutants|perf`
to select work, `--seed N --random N` to set input generation, or
`--rounds N` for timing. `--smoke` adds one timing round to a full run.
The timing cells alternate lane order and report allocations per call
after checking the checksums.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick-typical-M | 0.958 (0.935-1.000) | at or under hand |
| rs/rust | pick-long-M | 0.879 (0.874-0.903) | at or under hand |
| rs/rust | etag-M | 1.032 (1.024-1.040) | over hand in every run |
| rs/llvm | pick-typical-M | 1.003 (0.997-1.009) | noise band (over median) |
| rs/llvm | pick-long-M | 0.992 (0.962-1.027) | noise band (under median) |
| rs/llvm | etag-M | 0.819 (0.809-0.825) | at or under hand |
