# Remote conversation rows

Shadow of Lair `src/backend/remote-rows.ts` at `83dad069e`. This reads an
entire sidebar, a requested list, or one conversation. It uses synthetic
answers at the `RemoteRowsDeps` boundary. No live account, database, network,
or Lair checkout changes are needed.

## Reproduce

From this directory, with Python 3.9+, a recent Node supporting
`node:module.stripTypeScriptTypes`, Rust, Clang 22 and a built pruvc:

```sh
python3 run.py --lair /path/to/lair --pruvc /path/to/pruvc --smoke
```

The default Lair checkout is `~/Projects/lair`. Set `LAIR_REPO`, `PRUVC`
or `CLANG` to override local defaults. The runner uses a temporary git
archive of five TS files, normal verified Rust and LLVM emission in one
pruvc invocation, and separate optimized harness builds. All scratch
files stay under ignored `work/`. On macOS the runner checks resources
before large steps.

Expected output is **632 cases** (90 all, 174 listed, 127 open, 241
rejections), SHA-256 of the LF-terminated UTF-8 JSON stream
`4a94731873a04704e31ca0f3e4ce9e4968d57c151081aaac013c3c14003e1a24`.
Each case compares the SHA-256 of `{result,paths}` and the complete streams
must also match byte for byte. Errors use the wire i18n key and the supplied
Korean message. The optional WireError.code is unset for this throw.

## Boundary

- `root.pruv` and `hand.rs` take the same typed data. The input tag retains
  undefined, null, array and other. An absent Id.text represents a non-string.
  The readers decide validity, ordering, visibility, selection, copying,
  mark attachment and which metadata to return. Only list requests check
  the ASCII hexadecimal 8-4-4-4-12 syntax and the 1000-entry limit.
- Sessions are unique and in service iteration order. A borrowed-key index
  supplies lookups for both readers. The session flag and store answer
  (`hidden`) are independent. Open also takes the store answer for its
  argument, including an ended temporary id missing from the session map.
  The two state answers are opaque strings. Row fields are id, title,
  preview and comment count, with distinct list and open answers.
- Schedule inputs project the fields used for marks. Missing run IDs become
  empty text, which cannot be a live candidate. Local and script fields
  carry presence. Only the first live run is needed. The result owns
  independent copies, including for repeated requests for the same id.
- The folder status dictionary is a precomputed service answer represented
  by ordered entries. The exact call arguments are recorded separately,
  including duplicates and empty paths. An open selects only its own entry.
  Project role policy is opaque JSON passed through unchanged. The folder
  presence bit distinguishes omitted and empty extra-folder arrays.
- `generator.mjs` includes full and older records, missing and temporary
  sessions, foreign and missing status, stable ties, duplicate IDs, 0/1 and
  999/1000/1001 requests, malformed strings at every position, Korean,
  emoji, controls and long text. `oracle.mjs` runs the archived readers,
  ordering and marks code with only the needed wire and identifier declarations.
  `harness.rs` decodes fixtures and writes result JSON outside product code.
- Text comparisons use UTF-8 byte order as in folderorder. ISO timestamps
  and consistently cased ASCII ids have the same order on this corpus.
  ICU locale collation of arbitrary strings is outside the comparison.
  The list entry bounds each of sessions, folders and project paths below
  2^30, consistent with the imported folder limit and path buffer capacity.

## Reused sources

These are unchanged snapshots checked byte for byte by the runner.

| Local file | Source |
|---|---|
| schedmarks.pruv | bench/l3/schedmarks/root.pruv |
| schedmarks.rs | bench/l3/schedmarks/hand/schedmarks.rs |
| folderorder.pruv | bench/l3/folderorder/root.pruv |
| folderorder.rs | bench/l3/folderorder/hand/folderorder.rs |

The readers use `pick`, `mark_kind` and `sorted_folders`. The first two
supply the representative and label for the typed mark buckets. The last
returns indices for the projected sort keys. Unrelated linked-menu and
folder-reorder operations are never called.

## Shape and timing

The runner compares 16 layouts and 19 function bodies, then checks generated
Rust signatures, loop counts and allocation sites against hand Rust. A
zero-length repetition is an empty vector. A one-element vector accounts
for a capacity site and a push. ABI wrappers are outside the source shape
comparison. Smoke timings include the entry adapters and result destruction,
exclude fixture decoding and JSON encoding, and use 10 alternating pairs
of 500 calls after 50 warmups. Only paired medians at least 1.5x are
flagged. These are loaded-machine smoke measurements.
