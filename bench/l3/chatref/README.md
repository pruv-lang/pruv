# Chat references (LMAP-IG)

The oracle is Lair commit `8bd72631`, using `src/shared/chat-ref.ts` and
`src/shared/mcp-mention.ts`. The port takes UTF-8 text and returns UTF-8 byte
offsets. The host supplies one `i64` flag per candidate in candidate order
(zero rejects, nonzero accepts).

| Entry | Result |
| --- | --- |
| `ref_at(text, at)` | Exclusive chat-reference end or −1. The title spans `at + 2 .. end - 44` and the ID spans `end - 37 .. end - 1`. |
| `ref_open(text, from)`, `has_open(text)` | Next literal `@[` at or after the offset, or −1, and its presence anywhere. |
| `ref_candidates(text)` | Flat `(start, title_end, end)` triples in match order. An odd backslash run suppresses a candidate and consumes the matched span. |
| `split_pieces(text, candidates, accept)` | Flat `(kind, start, end)` triples. Kind 0 is text, kind 1 is a reference. |
| `unescape_title(text)`, `chat_ref_text(title, id)` | Remove supported title escapes, or collapse JS whitespace runs with CR/LF and build a reference. |
| `chat_ref_plain(text, accept)` | Join text and accepted references as plain text, then replace MCP mentions in that joined string. |

`hand/chatref.rs` and `root.pruv` use the same byte walks and builder placements.
Rust uses `u8` and `usize` for byte access and indices. The Pruv string-index
primitive yields `i64`, and Pruv uses `i64` indices and contracts. The
`space_at` body comes from `bench/l3/crsession/root.pruv`. Its contract adds a
UTF-8 boundary postcondition used by the title builder.

## Run

On a machine with the Lair checkout and its pinned installed npm dependencies,
materialize a fresh directory. `LAIR_REPO` defaults to `~/Projects/lair`.

```sh
python3 bench/l3/chatref/run.py --materialize-lair-copy ./chatref-lair-copy
```

Transfer the whole directory, including `node_modules/marked` (15.0.6) and
`node_modules/typescript` (5.7.3). On the test machine use Node, Python, Rust,
Clang for LLVM, and an existing Pruv compiler. Set `PRUVC_RS` to its location
when it differs from `pruvc-rs/target/release/pruvc` in this repository.

```sh
python3 bench/l3/chatref/run.py --lair-copy ./chatref-lair-copy
```

The judge compares every source line against its pinned digest and transpiles
the unchanged oracle. A second copy inserts one probe after the real marked
lexer has selected candidate indices. The judge asserts that the probe leaves
the split result unchanged and converts UTF-16 positions to UTF-8 using scalar
boundaries. Markdown cases use real marked, including fenced, indented and
inline code. Use `--backend rust` or `--backend llvm` for one backend. Both are
checked by default. `--seed` and `--random` control random inputs. The runner
cleans its fresh scratch directories under this folder.

Add `--bench N` to time both implementations after correctness and mutation
checks. The cells are `ref_candidates-L` (64 KiB), `chat_ref_text-M` and
`chat_ref_plain-M`.

## Smoke results (PC Linux, 5 rounds, loaded; Pruv / hand)

| cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `ref_candidates-L` | 1.034 | 0.930 |
| `chat_ref_text-M` | 0.898 | 1.252 |
| `chat_ref_plain-M` | 0.941 | 0.929 |

Smoke only; the numbers are owed to a REMEAS-n run.

## Contract notes

- `split_pieces` carries a per-candidate `requires forall` on its public entry.
  The proof needs it for the UTF-8 boundaries of the returned pieces, which
  `chat_ref_plain` slices. A host calling `split_pieces` directly pays a
  run-time pass over the candidates (family LMAPHW-P1); no bench cell times it.
- Completeness of `ref_candidates` is pinned for one literal minimal reference
  only. The general case rests on the Node judge.

## Known differences

- JavaScript strings can contain lone UTF-16 surrogates. The Rust and Pruv
  entries require valid UTF-8. The specification judge checks that Lair
  preserves a lone surrogate and that UTF-8 transport cannot represent it.
  Valid surrogate pairs run through both backends.
- The byte matcher recognizes grammatical references in code. The host's
  marked logic rejects those candidates by supplying zero flags. The
  specification judge checks this behavior for inline, indented and fenced
  code. The lexer, extension plumbing and private-use markers stay in Lair.
- No observed differences within the UTF-8 input and host-flag contract.

## Gaps

No proof blocker remained. LMAPFR-G2 / LMAPHA-G1 concern UTF-8 boundary facts.
The verified port carries those facts in contracts and invariants at byte
cuts. LMAPHS-G1 describes the missing substring-search builtin. Both
implementations use the requested shared byte-loop shape. LMAPCA-G1 is listed
as closed and the port uses no substring comparison requirement.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 5.1-7.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | ref_candidates-L | 1.023 (1.017-1.029) | over hand in every run |
| rs/rust | chat_ref_text-M | 0.918 (0.901-0.941) | at or under hand |
| rs/rust | chat_ref_plain-M | 0.944 (0.934-0.962) | at or under hand |
| rs/llvm | ref_candidates-L | 0.914 (0.895-0.919) | at or under hand |
| rs/llvm | chat_ref_text-M | 1.273 (1.250-1.289) | over hand in every run |
| rs/llvm | chat_ref_plain-M | 0.904 (0.901-0.924) | at or under hand |
