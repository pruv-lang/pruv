# Lair link shadow

The reference is Lair `83dad069e`, `src/logic/lair-link.ts`. The parser returns a decision and prepares text. It never opens a session, starts a process or contacts a URL.

## Run

From the Pruv checkout, with Python 3, Node 26, rustc, clang 22 and a verified Pruv compiler available, run

```sh
python3 bench/l3/lairlink/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

Set `CLANG` to override clang. Omit `--smoke` for correctness only. The driver archives three files from the fixed revision in a temporary directory under ignored `work/`, uses Node's TypeScript stripping on the archived modules, verifies with `--emit rs --also-llvm`, links three standalone harnesses and compares SHA-256 per case and the entire byte stream. The two generated lanes share the proof pass. A source shape mismatch stops the run before timing.

## Expected results

All four streams have **43,110** lines with SHA-256 `74b8c81a08f8ebe879d1628752698c5a907778592ae328f9eb5e1e2b3be6993a`.

| Operation | Cases |
| --- | ---: |
| Link including normalized URL or rejection | 42,827 |
| stripUnsafeText | 263 |
| Isolated prompt assignment | 20 |

The prompt probe reuses the archived assignment because the 8,192 UTF-16 unit raw cap makes the 20,000 unit clip unreachable through a link. Cases include minimal and full actions, all eleven rejection reasons, mixed schemes and authorities, percent escapes, repeated decoded names, IDs of 128 and 129 bytes, the folder cut through a surrogate pair, raw and normalized length bounds, unknown engines, both MCP transports, malformed JSON, isolated JSON surrogate escapes, deep nesting, empty fields, controls, bidi, Korean, emoji and long text. All inputs are synthetic. This API has no stored version or migration records.

## Data and boundaries

- `parse_lair_link` borrows UTF-8 text and engine names. `Link` owns only the active variant. Empty optional new fields mean absent because the original never sets them to empty strings. For a split folder pair, `Clip.high` holds the final original unit and `text` holds the scalar form used for URL encoding. `McpText.units` preserves unpaired JSON escapes at UTF-8 byte offsets.
- The session alphabet is ASCII letters, digits, dot, underscore and hyphen. Environment names start with a letter or underscore and continue with letters, digits or underscores. Header matching accepts the pinned ASCII token punctuation and rejects the six case-folded forbidden names. Both implementations use direct tests without a regex engine. Form queries decode plus as space. Malformed escapes in session IDs leave a percent or replacement character, both rejected by the alphabet.
- JSON validation uses a stack and typed preorder tokens. Duplicate object keys retain their first position and last value. Numeric header keys sort first. The serializer blanks environment and header values and preserves the dropped flag. There is no custom trusted host logic. The harness only handles fixtures, output encoding and timing.
- The special-scheme host checks cover numeric IPv4, IPv6, common compatibility mappings and Punycode delta validation. They implement a subset of Unicode IDNA processing. Full UTS #46 mapping, contextual joiners, normalization and script-dependent bidi rules remain outside the tested equivalence. For example, Node maps the script small L in `http://ℓocalhost` to ASCII, whereas the current local-host check rejects it. Inputs to the public functions are valid UTF-8 strings. The JS non-string guard has no typed counterpart.

## Shape and timing

`run.py` compares 12 type declarations and 54 paired signatures, ownership modes, loops, builder operations, copies, capacities and map operations. The manual review also checks control flow and uses of borrowed views. Replacing an owned field with an empty owner corresponds to Rust's `mem::take`. Proof guards and invariants do not add buffers. Every function has zero structural differences on these axes.

Smoke, loaded on Linux x86-64, rustc 1.99.1 and clang 22. Ratios are paired medians relative to hand Rust over ten alternating pairs, 1,000 calls per fixture per executable. Input decoding and output serialization are outside the timed loop. These measurements include generated entry bindings.

| Fixture | Rust output | LLVM output |
| --- | ---: | ---: |
| Strip | 1.252x | 1.223x |
| Session | 1.120x | 1.288x |
| New | 1.141x | 1.402x |
| MCP HTTP | 1.154x | 1.219x |
| MCP stdio | 1.166x | 1.296x |

No fixture crossed 1.5x. This is a smoke observation only.
