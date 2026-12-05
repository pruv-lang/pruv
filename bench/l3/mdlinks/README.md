# Local-path Markdown links

This port covers Lair commit **08544590**, src/renderer/markdown.ts lines
209–211, 213–301, 306–322, and 371–408. It scans spaced local Markdown links and
removes incomplete link tails from streaming text. The host handles marked,
token objects, code detection, caches, and HTML.

- hand/mdlinks.rs contains the hand Rust reference.
- root.pruv contains the matching scans and proof contracts. pruv.json
  declares the standalone package.
- judge.mjs checks a SHA-256 digest for each pinned source line before
  evaluating the extracted logic. It strips TypeScript annotations, instruments
  the branches and offsets, and converts UTF-16 offsets to UTF-8 byte offsets.
- cases.py, harness.rs, and run.py generate fixtures, call the host bindings,
  and compare both back ends with Node.

| Entry | Result |
| --- | --- |
| link_prefix | Image bracket offset 1, ordinary bracket offset 0, or -1 |
| link_start | Extension start, including the image marker when present, or -1 |
| link_read | [0], or [1, text start, text end, href start, trimmed href end, token end, POSIX flag] |
| link_href | String from a valid UTF-8 byte span, decoded once for POSIX flag 1 |
| open_tail | [0], or [1, kept prefix end, label start, label end, zero-width flag] |
| without_open_tail | Input unchanged, or its retained prefix followed by the label or U+200B |

Offsets are byte offsets with exclusive ends. The mirrored runtime guard on
link_read returns [0] unless open is the bracket from link_prefix. Call link_href
with the span and flag from a successful link_read, or any ordered pair of
UTF-8 boundaries and a 0/1 flag. The source domain is well-formed Unicode.
Inputs use the compiler's standard maximum string length.

The two bounded scans count UTF-16 units directly from UTF-8 bytes for Lair's
1,000 and 1,024 unit limits. Whitespace matches JavaScript trim and the regular
expression class, including U+FEFF. U+0085 and U+200B remain ordinary characters.
There are no known output differences in this domain.

## Run

Build the Rust compiler from this checkout. The runner recognizes the
out-of-tree build below and also accepts PRUVC_RS.

~~~sh
mkdir -p bench/l3/mdlinks/.build/tmp
TMPDIR="$PWD/bench/l3/mdlinks/.build/tmp" \
CARGO_TARGET_DIR="$PWD/bench/l3/mdlinks/.build/target" \
cargo build --offline --release --locked --manifest-path pruvc-rs/Cargo.toml
python3 bench/l3/mdlinks/run.py --lair-copy /path/to/pinned-lair-copy
~~~

The supplied directory contains src/renderer/markdown.ts from the pinned commit.
Omitting --lair-copy reads that file with git show from the local Lair checkout.
The default run checks all six entries on hand Rust and both Pruv back ends,
then judges three mutations on rs/rust. Use --hand-only for the reference
comparison without a Pruv compiler. The judge requires positive coverage counts
for moved ends, keepA/B/C, revert, angle tails and all three angle title forms,
and quoted and parenthesized local-link title rejection. Counts are oracle
invocations and can include both plan and string cases.

With --perf, both back ends additionally run the following smoke cells,
alternating hand and Pruv order each round. --rounds defaults to 3.

| Entry | M | L |
| --- | --- | --- |
| link_read | 100 targets of 515 units | 10,000 targets of 1,023 units |
| link_start | 16 KiB bracket-heavy line | 1 MiB bracket-heavy line |
| without_open_tail | 16 KiB final line | 1 MiB final line |

The smoke cells have no performance gate. Timing is owed to REMEAS-3.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.0-4.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | link_read M | 0.995 (0.991-0.996) | at or under hand |
| rs/rust | link_start M | 1.001 (0.997-1.004) | noise band (over median) |
| rs/rust | without_open_tail M | 0.991 (0.984-0.998) | at or under hand |
| rs/rust | link_read L | 1.009 (1.004-1.019) | over hand in every run |
| rs/rust | link_start L | 1.000 (0.981-1.009) | noise band (under median) |
| rs/rust | without_open_tail L | 1.002 (0.987-1.019) | noise band (over median) |
| rs/llvm | link_read M | 1.264 (1.260-1.264) | over hand in every run |
| rs/llvm | link_start M | 1.001 (0.998-1.004) | noise band (over median) |
| rs/llvm | without_open_tail M | 1.017 (1.009-1.028) | over hand in every run |
| rs/llvm | link_read L | 1.258 (1.251-1.277) | over hand in every run |
| rs/llvm | link_start L | 0.993 (0.989-1.004) | noise band (under median) |
| rs/llvm | without_open_tail L | 1.017 (0.991-1.050) | noise band (over median) |
