# Action search shadow

The pinned reference is Lair `83dad069e3e24d5f852730adfaa91eec2cee399d`, primarily
`src/backend/app-action-search.ts`. The Rust backend executes the complete indexed search.
LLVM runs independent probes only. See the gaps below before interpreting the counts.

## Run

Use Python 3.9+, Git, tar, Node 26, npm, rustc, clang 22 and a release pruvc.
The driver installs TypeScript 5.7.3 without lifecycle scripts under ignored
`work/` if missing. Set CLANG to override the compiler for IR and runtime.c.

```sh
python3 bench/l3/actionsearch/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

Omit `--smoke` for correctness only. The driver archives the pinned sources into
a temporary directory, runs their catalog builder, and exports the 816-entry
default list to `work/defaultActions.json`. It combines the shared root and
test probes for verified Rust and LLVM emission. For the full Rust lane it
adds the unchanged index functions and batch test entry under `gaps/`.
The separate minimal repros are excluded. No compiler changes or custom trusted
functions are used. The harness only decodes fixtures, calls entries and encodes
or times results.

## Boundary and oracle

The catalog supplies name, channel, description membership, raw ko/en descriptions,
English fallback, optional doc, property names and the per-language render callback
result. The actual lookup tables and callback are outside the search module.
The same synthetic renderer supplies the item for both implementations.
Pruv joins nonempty text fields, lowercases the entire joined text, name and keys,
indexes adjacent UTF-16 units and orders names by JS code units. There is no NFC
normalization in this revision. The domain is Unicode scalar strings, unique
catalog names, known catalog channels and nonnegative integer pagination arguments
with a u32 byte budget. Lone surrogate strings have no UTF-8 input representation.
The module path join only locates an addon and produces no output.

The oracle uses Node type stripping on pinned TS declarations and function bodies.
It runs rankActions and nativeActionSearch. The Search constructor in the test
uses the original app-actions.ts listing branch with the supplied limits in
place of loading the platform binary. A first-item depth retry maps to the
native null result. Empty and NUL queries take the wrapper's unavailable path.
Both unavailable and null are represented by None, as both defer to the caller.
This tests TS output semantics, not binary loading, exception caching, the
caller's exact-name shortcut, or subsequent shallow schema rendering.

The full entry builds one owned index per catalog and reuses it across queries.
Row ids refer back to input entries. The test calls ranking and native search
separately to observe both output contracts. Term buffers use masked arithmetic
for the TS typed array widths. Splitting checks the seen set before adding any
parts from the same token. The shared page probe receives TS ranking as fixture
input. It cannot establish LLVM ranking equivalence.

## Judge

The driver checks SHA-256 per line and exact stream equality. These streams overlap.

| Stream | Cases | Compared with TS | SHA-256 |
| --- | ---: | --- | --- |
| Ranked ids and native page | 3,320 | Hand, Rust | `d795da727b06e585257ec5c022adea23d9f7425cf90439cfe968425e7596d0ec` |
| All independent probes | 46,242 | Hand, Rust | `1fbbfb80b6e304aa68d2dc8a3ddb75470feb8ca1f66cfcba0df8bf2b19000c88` |
| Same probes excluding six default orders | 46,236 | Hand, Rust, LLVM | `ad16558035e00e17bfd2b92a726b7a3fa24c81ac58e42ef32a9e851b517403f7` |

Shared probes cover 4,951 field records, 34,657 row weights, 3,320 token lists
and 3,308 pages. Full search batches contain 261 empty-catalog, 266 singleton,
300 Korean and 299 English edge, 1,893 real-catalog and 301 large-catalog cases.
The generator includes all schema fields, missing optional fields, empty keys,
4,096 entries, equal scores, a supplementary/BMP ordering boundary, Greek sigma,
dotted I, decomposed accents, Korean, emoji, controls, punctuation, long repeated
hyphens, exact names, prefixes, offset boundaries, unknown channels and exact byte
fits. There is no persistent migration in the search module.

## Structure review

The checker compares six record layouts, signatures, loops, stable sorts and
builder, copy and map sites. The table includes the manual review. Counts are
source-level, with range collect counted as one reserved vector and loop.
Gap numbers below refer to SHADOW-ACTSEARCH-Gn.

| Function | Ownership, loops and allocation sites | Difference |
| --- | --- | --- |
| channel_rank | Borrowed channel, fixed cases | 0 |
| weight | Scalar byte remap | 0 |
| compare | Borrowed names, one byte walk | 0 |
| name_order | Borrowed entries, one index vector and stable sort | 0, LLVM G2 |
| default_actions | Consume picks, two stable sorts, round assignment and id gathering, one output vector | 0 |
| append | Mutate caller's text builder, borrowed part | 0 |
| search_fields | Borrow entry, one text builder, key loop and vector, lowercase strings | 0 |
| index_field | Mutate map, one UTF-16 walk, one id vector per new pair | 0, LLVM G1 |
| make_index | Borrow entries, own rows, picks and map, row and key loops | 0 internally, G1/G2/G5 |
| delimiter | Scalar comparisons | 0 |
| tokens | Borrow query slices into a mutable view vector, one scalar walk | 0 |
| segment | Two nested borrowed splits | 0 |
| weigh_row | Borrow row and word, mutate score, one key walk | 0 |
| weigh | Pair walk and either full or shortest-list walk, no copies | G3 mutable vector borrow vs slice |
| rank_actions | Lowercase once, token and part views, borrowed set, scores and id vector, stable sort, remap ids in place | 0, depends on G1/G3 |
| quote | Escape scalar walk into caller's string | 0 |
| hints | One bounded walk and one output string | G4 vector borrow vs slice |
| page | Borrow entries and ids, one walk and output string, optional hints | G4 vector borrow vs slice |
| native_action_search | Guard, obtain ids, return optional page | 0, depends on ranking and page |

## Reproductions and smoke

For a minimal repro, copy one file as `work/root.pruv` next to a copy of
`pruv.json`, then run verified pruvc with that manifest and the indicated emit
mode. Each file records the exact diagnostic.

- G1 `gaps/postings.pruv`, ll. LLVM rejects the map of postings inside Index.
- G2 `gaps/name_order.pruv`, ll. On arm64 macOS, the sort comparator reads
  the captured Rust slice as native records. The generated binding faults on
  two entries named z and a. Run under a debugger only. The shared LLVM
  suite excludes the callback and default-order entry.
- G3 `gaps/score_slice.pruv`, rs or ll. Mutable record slices are rejected.
- G4 `gaps/ranked_slice.pruv`, rs or ll. Read usize slices are rejected.
- G5 `gaps/return_index.pruv`, rs. The index can stay in Pruv but cannot be
  returned from a root host entry. The full test holds it inside the batch.

Smoke, loaded on arm64 macOS, rustc 1.99.1 and clang 22.1.8. Only the matching
search_fields path was timed, including entry bindings. Ten alternating pairs
of ten passes over 816 real entries gave paired median ratios of 0.960x for
Rust and 1.202x for LLVM. Neither reached 1.5x. No end-to-end timing.
