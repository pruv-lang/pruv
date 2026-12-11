# Evidence tabs

LMAP-AGH ports `usedTabs` from Lair `src/renderer/browser-evidence.ts:303–310` at
`fc77541762ba81e87b48a98e6652b2d1523e753c`. The judge checks this SHA-256 over the
entire source file before extracting the declaration in Git and `--lair-copy`
modes.

```text
5811eff936cfc3f0fbee8c55f13f7e5ecca8772b7aa2e56c3521ea4bb10461c1
```

## Run

Use Python 3.9+, Node.js 22.13+ with `stripTypeScriptTypes`, Rust, Z3, Clang, and
the release Pruv compiler built from the tree. The default checks both backends.
The PC Linux gate builds the compiler before running the supplied command.

```sh
python3 -B bench/l3/evidencetabs/run.py
python3 -B bench/l3/evidencetabs/run.py --lair-copy /path/to/pinned/lair
```

Git mode reads `LAIR_REPO` or `~/Projects/lair`. Copy mode reads the pinned file
at `src/renderer/browser-evidence.ts` below the supplied directory. An existing
release binary can be selected with `--compiler` or `PRUVC_RS`. `--hand-only`
runs the original JS, hand Rust, and hand mutants. LLVM links through
`tests/llvm_lto.py::host_objects`, using ThinLTO where available.

The default corpus is seed `912401` (xorshift32), 13 fixed witnesses, and 20,000
generated turns of up to 64 steps. Inputs use scalar-valid Unicode, including
NUL, whitespace, combining marks, and supplementary characters. Lone UTF-16
surrogates and values other than absent or string `tabId`/`url` are outside the
judged domain. JS receives the original property-presence distinctions. Each
native host decodes the same rows in order with distinct encodings for absent
browser, absent steps, empty steps, absent text, and empty text. The hand lane
compares every output byte and row position with JS. Release Pruv Rust and LLVM
check the auxiliary projection cardinality against the same oracle cases.

| Mutant | Distinguishing witness |
| --- | --- |
| `replace_with_empty_url` | `empty-url-retains` |
| `keep_only_first_url` | `interleaved-refresh-in-place` |
| `sort_ids` | `numeric-first-seen-order` |
| `move_refreshed_id_to_end` | `interleaved-refresh-in-place` |
| `exclude_human_steps` | `late-human-refresh` |

## Types, control flow, and allocations

| Function | Data, traversal, and allocation policy |
| --- | --- |
| JS `usedTabs` | Borrows the browser steps through optional chaining, skips falsy ids, takes the current nonempty URL or consults the old map value, and calls `Map.set`. `Array.from` then builds the result in insertion order. String values are immutable. The map, output array, and output objects are JS allocations. |
| Hand `used_tabs` | Borrows `Option<&Browser>`, scans the steps as a slice, and skips absent or empty ids before reading the optional URL. A `HashMap<&str, usize>` lookup finds the row index. A hit writes the borrowed URL only when nonempty. A miss inserts the index and pushes a `Tab<'_>` of two `&str` views. The static empty URL is used on a miss with no URL. The map and row vector grow with distinct ids from empty, with no text buffers allocated or copied. |
| Pruv `distinct_tab_count` | Reads `Vec<Step>` with `Option<String>` fields and the human marker. Browser and steps absence decode to an empty input for this step-level component. It tests id presence and length, then looks up the borrowed key and inserts the next slot only on a miss, matching the hand map access order. It proves the count is bounded by input length and returns zero for empty input. Rust emits a borrowed vector, `as_deref`, and `HashMap<&str, usize>` `get`/`insert` with standard table growth. LLVM uses its host view to obtain the id pointer and length and uses a native byte-key table with capacity-zero key views. The LLVM witness allocates a table header at construction and grows its bucket storage on insertion. It has no owned key buffers. |

Hand traversal is one pass with expected work proportional to step count and
hashed/compared id bytes. Its auxiliary entry count and returned length are
bounded by the number of distinct nonempty ids. Duplicate steps keep the
original row in place and reference the last nonempty URL. The Pruv auxiliary
function exercises the input borrow and hash operations. URL selection, row
ordering, and the returned borrowing vector remain outside its result.

## Borrowed-row gaps

Each case is checked by the runner on both release backends. The text append
probe exercises a compiler/SPEC mismatch. The others exercise currently
specified limits.

| Reproducer | SPEC | Result and affected path |
| --- | --- | --- |
| [Borrowing text rows, append only](gaps/borrowed_text_rows_append.pruv) | R-6g-11 (`SPEC.md:3587`), R-6g9-18 (`:4432`) | `type/foreign_owned_type` at the local declaration. The text view prevents even the first append. The otherwise identical [byte-view positive control](gaps/borrowed_byte_rows_append.pruv) compiles. |
| [Borrowing result](gaps/borrowed_rows_result.pruv) | R-6g9-18 (`:4453–4455`) | `type/borrow_signature` at the result, even with `from(id)` and an internal function. The ordered borrowed result is unavailable at every input size. |
| [Indexed field update](gaps/borrowed_rows_indexed_update.pruv) | R-6g9-23 (`:4588–4593`) | `parse/syntax` at `tabs[0].url = latest`, the direct hand update shape. A duplicate carrying a nonempty URL needs this path. |
| [Indexed whole-row replacement](gaps/borrowed_rows_indexed_replace.pruv) | R-6g9-18 (`:4436–4442`) | `type/borrow_escape` at `tabs[0] = move replacement` with the accepted byte-view row type. This isolates the mutation restriction from both the text-field mismatch and indexed-field syntax. |

The direct Pruv projection has no executable parity lane. Timing is withheld
for unique-heavy and duplicate-heavy batches until that shape is representable.
