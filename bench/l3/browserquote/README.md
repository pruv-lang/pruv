# browserquote

The browser quote and diagnostics text builders of src/renderer/browser-quote.ts at Lair commit **8bd72631**, in hand
Rust and in Pruv. Both use the same function order, loops, string builder and allocation spots.

| Lair lines | Port |
| --- | --- |
| 6 | one_line |
| 8, 10, 105 | console_max = 4096, styles_per_line = 4, diag_line_max = 300 |
| 15-17 | browser_quote |
| 20-33 | pick_block |
| 36-38 | picks_text |
| 46-51 | pick_memo_lines |
| 54-58 | selection_inline |
| 61-64 | selection_markdown |
| 106-109 | diag_line |
| 143-152 | console_tail: the cut rule of lines 146-152, applied to a given body |

The host keeps the rendered dictionary templates, time and size lines, URL redaction, console line building, the
diagnostics section, element-note Markdown and the quote source. CSS pairs arrive in the host's Object.entries order. If
the two CSS lists differ in length, only the paired entries are used.

## Run

Needs Python 3, Node.js, Rust, a Clang that compiles LLVM IR, the repository's verifier and a prebuilt Pruv compiler.
CLANG and RUSTC override the tool paths.

    PRUVC_RS=/path/to/pruvc python3 bench/l3/browserquote/run.py --only cases
    PRUVC_RS=/path/to/pruvc python3 bench/l3/browserquote/run.py --only mutants
    PRUVC_RS=/path/to/pruvc python3 bench/l3/browserquote/run.py --only perf --rounds 3
    PRUVC_RS=/path/to/pruvc python3 bench/l3/browserquote/run.py --lair-copy /path/to/export --only cases --seed 1 --random 3000

The export directory must hold src/renderer/browser-quote.ts of 8bd72631. --lair-copy runs without a Lair checkout.
Without it the bundle's lair-copy/ is used if present, else the file is read with git show from the Lair checkout.
Temporary sources and build outputs are created inside the bundle and removed at the end.

The Node judge compares each source line with the pinned copy, strips the type annotations and evaluates it, with fixed
English templates and a fixed stamp. (One quoted source line carries the original Korean comment.) The same inputs go to
hand Rust and Pruv on rs/rust and rs/llvm. Smoke cells are browser_quote L, one_line M, console_tail L and pick_block M;
the lane order alternates per round and allocations plus reallocations per call are recorded.

## Known differences

- diag_line: when the 300th UTF-16 unit would split a surrogate pair, the port drops the whole scalar and appends the
  ellipsis.
- console_tail: when the 4096-unit cut would split a surrogate pair, the port drops the whole scalar, then applies the
  newline rule. The omitted unit count and the remaining text are checked by an independent judge.
- To stay inside the 2^40-byte string limit of the Pruv contracts, both implementations skip an append that would pass
  it. Integer appends check the 20-byte room the catalogue contract asks for.

## Contracts

- The constant functions return exactly 4096, 4 and 300.
- one_line is no longer than its input and holds no newline byte; one visible ASCII byte stays length 1.
- browser_quote keeps the head byte for byte; when head, newline and note fit, it has at least that length, and exactly
  that length when the list is empty.
- pick_block and selection_inline have a minimum length; selection_markdown keeps its head line as a prefix. picks_text
  pins the length for an empty list and for one block. pick_memo_lines gives an empty string for an empty list and a
  non-empty one for a single one-byte visible ASCII note.
- diag_line does not cut at 150 bytes or fewer and keeps a single visible ASCII byte. A cut is checked against a UTF-8
  boundary before slicing.
- console_tail: the start is in range and on a char boundary; start is 0 exactly when the omitted count is 0; a body of
  at most 4096 bytes gives (0, 0); a longer body of visible ASCII only (bytes 33..126) gives start = omitted =
  len - 4096. Exact unit counts for general text are checked by the Node judge, not proven.
- UTF-8 slices are guarded by boundary checks. diag_clip takes a borrowed str: passing an owned String to str_bytes is
  rejected with type/type_mismatch (expected str, found String).
