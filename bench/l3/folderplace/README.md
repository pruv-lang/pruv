# Folder placement

Shadow of Lair `src/backend/folder-placement.ts` at
`83dad069e3e24d5f852730adfaa91eec2cee399d`. The two entry paths are
`placeFolder` (line 26) and `projectFolder` (line 67). The latter returns a
path on success. The judge presents that as a placement with no project
and `created=false`. Every placement also returns its ordered dependency
trace, including the arguments of the call that threw.

## Reproduce

From this directory with Python 3.9+, Node 26, Git, tar, rustc, Clang 22
and a built compiler, run

```sh
python3 run.py --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --lair "$HOME/Projects/lair" --smoke
```

The optional smoke runs only after the structural and equality checks.
`PRUVC`, `LAIR_REPO` and `CLANG` can also select the tools and archive.
The runner stages sources under ignored `work/`, verifies with
`--emit rs --also-llvm`, and links one Rust harness three ways. No Cargo
build, network, application startup, user data or external service is needed.
The Mac guard checks current memory and concurrent Rust builds at each step.

| API | Success | Error | Total |
|---|---:|---:|---:|
| projectFolder | 225 | 741 | 966 |
| placeFolder, existing | 2,999 | 8,616 | 11,615 |
| placeFolder, new | 82 | 965 | 1,047 |
| Total | 3,306 | 10,322 | 13,628 |

TS, hand Rust, Pruv Rust and Pruv LLVM agree on every row's SHA-256 and
on all output bytes. The stream SHA-256 with LF terminators is
`29ef8a9cc7fa812c8a8cdd34db9131ae2edd885c0a2896f72c1cf77cda6d1292`.
Each row preserves either path, created flag and optional project ID, or
code, wire key, original message and ordered wire arguments. The trace
follows the result. The harness distinguishes missing and empty IDs,
text and numeric wire arguments, and escapes UTF-8 bytes as hex.

## Boundary and coverage

- `generator.mjs` supplies synthetic per-call answers. Both the complete
  Project and a legacy subset appear in the TS fixtures. Only its ID is
  observable here. An owner is a separate path and optional ID. The
  pre-broad `FolderPlace` at `d0835c57e` has just path and optional trust.
  Both booleans remain optional through input decoding. Null and undefined
  roots map to None, and an empty string stays present.
- `oracle.mjs` loads the archived placement functions, workspace checks,
  path comparisons, broad checks, message, noWorkspaceError, wireReason,
  and original wire renderer and dictionaries. Node strips types after
  the FolderProblem constructor's TS parameter properties are expanded
  into assignments. No placement branch or localized string is replaced.
- OS answers are resolved home, system folders, data directory, canonical
  paths, errno, directory, link and sensitivity facts. Ordinary checks use
  one stable snapshot. Inherited consent has a separate snapshot to test
  changes including a failed retry, a different target, and pseudo or
  data overlap. Project lookup, owner lookup, creation and verification
  may each fail. The harness supplies callback answers and logs are built
  in the product. No custom trusted Rust functions are used.
- Cases cover nested, sibling and outside paths, home, system, secret,
  pseudo and drive roots, macOS volumes, Windows drive, UNC, device and
  long paths, changed roots, moved and case-only paths, old flags,
  missing, blank and long names, Korean, emoji and whitespace. A failed
  inherited retry or absent registered owner preserves the first error.
  Creation errors escape directly. Checks after successful creation wrap
  the reason in both languages and preserve the real path.
- The message renderer covers the 23 wire keys used by these checks and
  verification fixtures, with original text for missing arguments or
  unknown keys. Project-limit errors carry a numeric max through lookup.
  This is a folder-specific renderer. The path domain follows the reused
  modules, with resolved canonical paths, Darwin NFC input and ASCII case
  folding in pathcmp and broadscope (their KD-1 and KD-2). The judge uses
  unmodified TS Unicode semantics. It simulates platform and filesystem
  facts on one host and does not exercise live drives or permissions.

## Source reuse and structure

The runner compares each file below byte for byte with its source under
`bench/l3/`. Both original entry modules declare crate-level dependencies.
In the staged build only, the runner removes those duplicate `mod` lines
and declares form and winroot once in the new root. All function bodies
and contracts remain intact. Use the runner for module assembly.

| Local Pruv and Rust | Original Pruv and Rust |
|---|---|
| wsfolder.pruv, hand/wsfolder.rs | wsfolder/root.pruv, wsfolder/hand/wsfolder.rs |
| broadscope.pruv, hand/broadscope.rs | broadscope/root.pruv, broadscope/hand/broadscope.rs |
| form.pruv, hand/form.rs | pathcmp/form.pruv, pathcmp/hand/form.rs |
| winroot.pruv, hand/winroot.rs | broadscope/winroot.pruv, broadscope/hand/winroot.rs |

The hand reference and port share 14 types. The structural check compares
their fields and each signature and operation sequence after normalizing
language syntax and omitting proof annotations. All 23 functions have zero
differences in types, ownership, loops and allocation sites. Read parameters
borrow, including snapshots and lists. A return transfers ownership unless
it is a scalar or the borrowed root view. Only the trace is mutable across
calls. Project verdicts extend wsfolder's positive codes with broadscope
-1 through -3, -4 for no workspace and -5 for trust required. Conversion
to a wire error is deferred until the verdict escapes.

| Function | Shape shared by hand.rs and root.pruv | Diff |
|---|---|---:|
| root_path | optional string to borrowed slice or empty literal | 0 |
| errno_code | borrowed text to integer, no allocation | 0 |
| inside_key | owned key, Windows form and lowercase on Windows | 0 |
| session | borrow two stats and deps, three keys, workspace verdict | 0 |
| check | borrow stat, deps and systems, scalar consent and verdict | 0 |
| outside | directory verdict then broad check, no local buffers | 0 |
| project_folder | borrowed selection and deps, scalar verdict, no loop | 0 |
| join3 | own first string, two appends | 0 |
| join5 | one join3 result, two appends | 0 |
| arg | two owned strings, typed text value | 0 |
| fault | own code and key, consume message and argument vector | 0 |
| simple | own message, empty vector, fault | 0 |
| no_workspace_error | literal arguments to simple | 0 |
| copy_fault | one borrowed argument loop, own text and copy numbers | 0 |
| problem | borrowed labels, message and argument builders, root translations | 0 |
| error_for | verdict branches, build escaping message and arguments | 0 |
| wire_reason | one argument loop, three conditional second scans, owned translation | 0 |
| kept | own path and both reasons in a vector, compose original message | 0 |
| allowed | two option matches, no allocation | 0 |
| project_id | optional borrowed project to optional owned ID | 0 |
| call | copy text into a trace record | 0 |
| place_folder | borrowed inputs, mutable trace, owned error or path and optional ID | 0 |
| judge | one trace vector and one owned outcome, moved into reply | 0 |

Smoke, loaded, on the Mac. Each sample times 3,000 in-process calls
including result drop, excluding fixture parsing and output formatting.
These are medians of 10 alternating pairs relative to hand Rust. No
ratio reached the 1.5x flag threshold.

| Case | Rust | LLVM |
|---|---:|---:|
| project | 0.990x | 1.161x |
| existing | 1.018x | 1.251x |
| new | 1.009x | 1.309x |
| inherited | 0.978x | 1.208x |
