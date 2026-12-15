# Engine import shadow

This is a differential test of the data path in Lair's eight engine-import files at
`7baf64c01`. The Pruv side is the public parser package [`pkgs/engineimport`](../../../pkgs/engineimport/README.md).
The hand Rust reference and the harness stay here. It runs on synthetic POSIX homes with an injected clock. It never opens an
engine account, uses a real history, or starts an engine process.

## Run

From the repository root, use a release build of pruvc, Python 3, Node 26 with
`node:sqlite`, recent stable Rust, and LLVM 22 clang. The default Lair checkout is
`~/Projects/lair`. The sole operation against that checkout is `git archive` at the pin.
Set `LAIR_REPO`, `PRUVC` or `CLANG` to override the paths.

```sh
python3 bench/l3/engineimport/run.py
```

Use `--rust-only` to skip LLVM, or `--lair-copy /path/to/extracted/archive` to
reuse a previously extracted pin. The compiler verifies the complete root once
and emits both backends from it. The compatibility flag `--verify` has the same effect.
For an inspectable oracle-only corpus, supply a **new** output directory.

```sh
cd bench/l3/engineimport
node oracle.mjs /path/to/extracted/archive work/expected
```

The archive must contain `src/backend/engine-import`, `src/shared/contracts.ts` and
`src/shared/engine-import.ts`. The oracle strips types in scratch space, expands
one constructor parameter property, rewrites import paths and injects transports.
It exercises the actual TS list/read functions, SQLite queries against a fixture
database, and Grok copy, verification and cleanup in disposable directories.
Codex receives scripted RPC results. OpenCode receives a scripted export on the
file descriptor opened by TS. Engine errors are compared by code.

## Expected results

| Runner | Compared | Equal | Missing Claude plan | Binding cases excluded |
| --- | ---: | ---: | ---: | ---: |
| Hand Rust | 199 | 199 | 0 | 0 |
| Pruv via Rust | 199 | 199 | 0 | 0 |
| Pruv via LLVM | 199 | 199 | 0 | 0 |

The generator emits 44 Claude, 37 Grok, 41 Qwen, 23 Codex, 31 OpenCode,
6 binding, 14 policy and 3 directory cases. These include current and older
shapes, blank and invalid records, bad UTF-8, truncated and oversized lines,
a disjoint 9 MiB file, a 21 MiB OpenCode export with real content (a 12 MiB
prompt, a 9 MiB reply and 20000 tool parts), ancestry cycles, plan changes,
turn and byte limits, RPC failures and database metadata. Three directories test the distinct
Claude, Qwen and Grok rules for choosing 50 items.

For the 122 Claude, Grok and Qwen cases each runner also writes `window_read` and both
`window_edge` ends on the `ranges` buffer, with the Lair limits and with a 4 KiB head over a 1 KiB
window. No oracle covers these, so every runner must match the hand Rust output.

The three `claude-utf16-*` cases exercise both the title after whitespace
folding (120 UTF-16 units) and the trimmed plan item (200 units). A final
emoji ends one unit below the limit, at the limit or one unit beyond it.
Both ports stop before a character that would cross the limit. This matches
the pinned TS slice followed by removal of a trailing high surrogate.

`work/hashes.json` holds SHA-256 digests for every case and available runner.
Objects are sorted by key and serialized as compact ASCII-escaped JSON. Array
order matters. Fixture home prefixes normalize to `/home`. Every selected runner must match the entire TS result on all
199 cases, including `read.lastPlan` and all six binding cases. The verified
four-column ledger at this pin has SHA-256
`e7cca10b75304d2fe0a952cd95896eaeab38bac3483b9f1bd3adaaa6710bc0db`.
The Rust-only run omits the LLVM column and produces a different file digest.

## Inputs, outputs and implementation

- Every entry that reads takes Lair's eight limits (`harness.rs` `LAIR`: IMPORT_LIMITS and
  LAST_PLAN_LIMITS at the pin). The package README lists them and their ranges.
- `ranges` selects bytes for file reads. A large JSONL file needs its first
  64 KiB and final 8 MiB. The list uses the original stat size. OpenCode
  needs at most one byte above the 32 MiB export threshold.
- `inspect` takes raw history and metadata bytes, activity information, a
  live PID, path, folder, thread and times. It returns a list and a record
  with turns, clipping flags, metadata, an optional plan or an error code.
  For Codex the bytes contain the list, thread and newest-first page responses.
- `directory` takes names, mtimes and contents, validates names and ranks file
  candidates or Grok summaries. Claude limits candidates before checking the
  folder. Qwen fills the result after filtering. Grok ranks by summary time.
- `bindings` returns ordered engine/thread keys with the first owning session.
  The oracle also checks that the thread set has exactly this order.
- `policies` evaluates project names, home selection and the Grok copy file
  allowlist, conflicts, load capability, verification result and removal policy
  for normalized fixture roots. It performs no writes.

- `codex_start`, `codex_more`, `codex_page` and `codex_finish` read Codex one page
  at a time. The start takes the list and thread responses. `codex_more` is false
  before any page when the thread is missing, in another folder or unreadable, so
  no turns request is made. Pages follow newest first while `codex_more` holds;
  `codex_page` takes the state and returns it after the page, so the LLVM host ABI
  can export it. Each page is parsed once. The reader stops on the
  page where `inspect` stops (an RPC error, the last page, 200 turns, 2 MiB or 40
  pages). `codex_finish` returns the `inspect` result. The one-shot path feeds the
  pages of one document through the same `codex_step`. A page that fails to parse
  ends the read with `read-failed`. Under Node-API the state is a native object
  (R-7-9d). The [Node test](../../../tests/napi/engineimport/check.py) compares the
  page reader with `inspect` and `--napi-async inspect` with the default build.

`catalog` handles listings and dispatch. `window` scans byte ranges and replays
Qwen's selected parent chain. `messages` handles Claude, Grok and Qwen content.
`exports` consumes Codex and OpenCode responses. `plan` handles plan parsing and
limits. `data` wraps JSON access, dates and text. Both implementations use
owned strings, borrowed byte slices and vectors, a deque of drafts and hash
collections for lookup. Pruv reuses the L3 JSON, text, time, claudehead
and tailtext packages, copied into `pkgs/engineimport/lib`, and has its own
turn collector that takes the limits. The reference uses the corresponding hand parser, hand
text helpers and a local Rust collector. `harness.rs` performs file I/O, supplies
fixture constants and serializes results. No TS result enters either implementation.

## Compiler regressions

The Claude tracker in `plan.pruv` removes a waiting record and consumes its action
(EI-1). The binding index in `bound.pruv` keeps a String set alongside its vector
(EI-2). The small reproducers should compile. The combined runtime test in
`tests/runtime/shadow_ei.pruv` also calls a trusted function to exercise LLVM
adapter discovery with both native fields. To run the reproducers from this
directory, set `PRUVC` to the compiler path and create `work/` first.

```sh
"$PRUVC" gaps/owned_action.pruv --emit rs -o work/action.rs
"$PRUVC" gaps/index.pruv --emit ll -o work/index.ll --rust-bindings work/index.rs
```

## Scope

This shadow does not establish complete parity with the live module. It assumes
resolved fixture paths and stat results, one activity source and a supplied
transport. The scripted RPC transport bypasses `withRpcChild`, including
its 300-unit error-message cut. The shadow excludes account discovery,
process lifecycle, cancellation, filesystem identity races, arbitrary project-folder
discovery, Windows path rules and transactional copy/rollback. SQLite schema discovery stays in the TS oracle.
The directory fixture is a JSON envelope of small files. The single-file read
path uses the bounded ranges described above. The shared parser limits a document
to 16 MiB, 1,048,576 records and nesting depth 128. OpenCode strips trailing JSON
whitespace before parsing. Dates cover numeric timestamps and canonical UTC forms,
not the full JavaScript Date.parse grammar. Trailing replacement characters at a
byte cut can differ. Function-level Rust shape parity remains open.
For example, the Qwen chain uses signed sentinel positions where Rust uses options,
and the tracker checks capacity at the Pruv collection limit. No performance ratio is claimed.
