# Engine import shadow

This is a differential test of the data path in Lair's eight engine-import files at
`8df146059`. It runs on synthetic POSIX homes with an injected clock. It never opens an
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
reuse a previously extracted pin. The default comparison compiles with
`--no-verify`. `--verify` requests Z3 checks and currently stops at unproved obligations.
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
| Hand Rust | 195 | 195 | 0 | 0 |
| Pruv via Rust | 195 | 191 | 4 | 0 |
| Pruv via LLVM | 189 | 185 | 4 | 6 |

The generator emits 41 Claude, 37 Grok, 41 Qwen, 23 Codex, 30 OpenCode,
6 binding, 14 policy and 3 directory cases. These include current and older
shapes, blank and invalid records, bad UTF-8, truncated and oversized lines,
a disjoint 9 MiB file, ancestry cycles, plan changes, turn and byte limits,
RPC failures and database metadata. Three directories test the distinct
Claude, Qwen and Grok rules for choosing 50 items.

`work/hashes.json` holds SHA-256 digests for every case and available runner.
Objects are sorted by key and serialized as compact ASCII-escaped JSON. Array
order matters. Fixture home prefixes normalize to `/home`. A missing backend
key means the case was skipped. The judge checks the suite inventory and fails
on any unlisted difference. For the four EI-1 cases it also checks the complete
output against the TS value with only `read.lastPlan` removed.

## Inputs, outputs and implementation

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

`catalog` handles listings and dispatch. `window` scans byte ranges and replays
Qwen's selected parent chain. `messages` handles Claude, Grok and Qwen content.
`exports` consumes Codex and OpenCode responses. `plan` handles plan parsing and
limits. `data` wraps JSON access, dates and text. Both implementations use
owned strings, borrowed byte slices and vectors, a deque of drafts and hash
collections for lookup. Pruv reuses the L3 JSON, text, time, turns, claudehead
and tailtext packages. The reference uses the corresponding hand parser, hand
text helpers and a local Rust collector. `harness.rs` performs file I/O, supplies
fixture constants and serializes results. No TS result enters either implementation.

## Known gaps

- **EI-1**. The Claude tracker fragment in `tracker.pruv` belongs after
  `plan.pruv`. Moving an owned action out of a consumed waiting call fails
  with `type/foreign_move`. The executable omits this tracker. Four TS records
  have a plan that both Pruv paths lack, namely `claude-plan-recovery`,
  `claude-plan-result-order`, `claude-task-lifecycle` and `claude-todo`.
  A passing case with no plan does not establish tracker behavior.
- **EI-2**. LLVM rejects the owned set in `bound::Index` with
  `codegen/unsupported_type`. The runner stages a second root that omits
  the binding module and its entry. The Rust path includes both.

Minimal reproductions from this folder, after creating `work/`, with PRUVC set
to the compiler executable, are expected to fail.

```sh
"$PRUVC" gaps/owned_action.pruv --no-verify --emit rs -o work/action.rs
"$PRUVC" gaps/index.pruv --no-verify --emit ll -o work/index.ll --rust-bindings work/index.rs
```

This shadow does not establish complete parity with the live module. It assumes
resolved fixture paths and stat results, one activity source and a supplied
transport. It does not implement account discovery, process lifecycle, cancellation,
filesystem identity races, arbitrary project-folder discovery, Windows path rules
or transactional copy/rollback. SQLite schema discovery stays in the TS oracle.
The directory fixture is a JSON envelope of small files. The single-file read
path uses the bounded ranges described above. The shared parser limits a document
to 16 MiB, 1,048,576 records and nesting depth 128. OpenCode strips trailing JSON
whitespace before parsing. Dates cover numeric timestamps and canonical UTC forms,
not the full JavaScript Date.parse grammar. UTF-16 cuts through a surrogate and
trailing replacement characters at a byte cut can differ. Full function-level
Rust shape parity and Z3 verification remain open. No performance ratio is claimed.
