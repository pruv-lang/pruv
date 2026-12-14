# Single-session Markdown export

Shadow benchmark for Lair `8df146059`. The two native entries take a read-only
SQLite path and JSON session metadata (including ordered turn IDs, optional
delegations and compactions, pending count, memories, export time and language).
They return a UTF-8 Buffer. The harness supplies any resolved `taskOf` text as
`fullTask`. Both entries build the complete document including its heading.
There is no TS fallback. A missing/mismatched required row or malformed input
returns an empty buffer and fails the positive tests.

## Run

Use Node 26 with `node:sqlite`, Python 3, Git, tar, Cargo, and the release
`pruvc` described in the repository README. Put esbuild 0.28.2 on PATH and
marked 15.0.6 on NODE_PATH (an otherwise unused external import in the store
bundle). For example, in a shell with these dependencies installed separately:

```sh
export NODE_PATH="$TOOLS/node_modules"
python3 bench/l3/sessexport/run.py --lair "$LAIR" --esbuild "$NODE_PATH/.bin/esbuild"
```

`--compiler PATH` overrides
`pruvc-rs/target/release/pruvc`. The runner archives only `src` from the pinned
commit, generates Rust with verification enabled, builds both implementations
in one release addon, and removes its temporary directory on exit.
The local macOS guard reserves 24 percentage points for a build and 8 for Node.

## Checks

`generate.cjs` checks the top-level keys of Turn and all four base interfaces
(69 fields). Its all-fields record combines optional fields from mutually
exclusive lifecycle states to stress decoding. It is a serialization fixture,
not a session that can be replayed. The version cases project turn-related
changes across storage formats 1–68 onto the current tables. The old case
also runs the actual v49 `migrateTurnDetails` on unsplit records. This does
not test launching old Lair binaries or upgrading whole application databases.

`judge.cjs` loads the pinned `splitStored`, `markDeferred`,
`SessionStore.withDetails` and `sessionMarkdown`. It checks SHA-256 for
both native entries against TS in Korean and English under Asia/Seoul.
It includes empty sessions, progress/usage patches, legacy shapes, every turn
status, nested fields, future keys, markers and fences, Unicode clipping,
multiple delegations and compactions, and incorrect row identity.
The 15 fixtures produce 30 bilingual comparisons. The six dedicated text
fixtures cover single, mixed and malformed question replies, nested fence
lengths and partial markers, clipping at one- and two-unit boundaries,
grouping through the largest safe JS integer, sparse turns in every status
and timestamps with offsets, fractional seconds and pre-epoch dates.

Korean 5,000-turn results:

| Case | Bytes | SHA-256 |
| --- | ---: | --- |
| Original gate with progress and null usage | 10450332 | `550b2b1c22a4345a0232f886afe354187050924415a17758afa67b7ab505de44` |
| All fields | 15876397 | `b50c559eb14b0caebb7c8b32cbb018e635a219eab6959772641b5c0f6b7f3dff` |

## Shape and trust boundary

| Pruv and hand Rust functions | Shared ownership and loops |
| --- | --- |
| parsed, export_rows, section | One session, one connection, one ordered join, one borrowed row at a time. Explicit releases in Pruv correspond to Rust drop. |
| heading, memories | Borrow session metadata and append to the same output, one pass over memories. |
| request, decisions | Borrow turn, walk handoff origins, attachments, steers, approvals and nested questions in order. |
| state, response | Select localized status, filter reply by streaming state, iterate three report categories. |
| files | Walk changes and filter mentioned files with a borrowed path set, preserving result order. |
| history | Iterate per-turn delegations and compactions in insertion order and append optional usage. |

| Text functions | Ownership and traversal |
| --- | --- |
| output, add, num, digits, grouped | One reserved String. Recursive unsigned groups of three with decimal padding directly in the output. |
| label, origin, nonblank, space, trim_start, trim_end, trim | Read-only UTF-8 slices. Include BOM and exclude U+0085 from whitespace. |
| first, code, inline_code, block | First nonempty line, scalar offsets and UTF-16 widths, including replacement for a cut surrogate pair. One temporary for clipped code and a replacement string only for LF. Count fence prefixes only if present. |
| timestamp, pair, stamp | Parse RFC 3339 and append local fields in Pruv. The shared isotime module supplies civil day arithmetic. Rust provides OS timezone conversion. Hand Rust uses chrono for parsing. |
| parsed_question, paragraph, prompt_block, steer_line | Check tags and fields, iterate entries and format one answer buffer. Ordinary text is borrowed directly. |
| reply_block, lines, marker, fence, plan_tag | Borrow line slices, keep a mark byte and width while scanning, and match full and streaming delimiters. |
| normalize_end | Truncate the document in place and append one LF. |

**Boundary still open.** The verified source owns the document buffer and
the formatting functions above. The adapter supplies the SQLite and serde
record views, local time and Node buffer transfer. Six gaps retain Rust code.
The session decoder groups owned records by turn. Embedded question JSON
uses a recursive serde_json value. Mixed paragraphs need a vector of Cow
values. The reply loop needs to pass borrowed lines and a mutable drop mask
to the regex block reader. Final LF collapse uses String::retain. See
`src/lib.rs` and `src/display.rs` for those paths. The hand writer lives in
`src/hand.rs`. The hand scanner and the generated scanner are selected at
compile time. Set `PRUVC` to the absolute compiler path to reproduce the
current type errors separately from the build.

```sh
cd bench/l3/sessexport
for file in gaps/*.pruv; do
  "$PRUVC" "$file" --emit rs --rust-extern adapter=. -o "${TMPDIR:-/tmp}/gap.rs"
done
```

The stored session is contiguous, with nonnegative integer counts, RFC 3339
timestamps and no unsaved edits. Serde skips unrendered fields. Unescaped
prompt and reply text borrow the SQLite row. Escaped text is owned per row.

## Measurement

The structure gate is open. Defer performance comparison until the gap
repros are resolved. Then use `--pairs 11` with the command above.

Each sample starts a fresh process with the same deferred skeletons and both
implementations loaded. Native order alternates and TS rotates. After GC,
measure through UTF-8 bytes, including SQLite access and native ID extraction, metadata serialization and decode.
Exclude fixture creation, hashing and file saving.
`peak` is the process high-water mark in MiB, `growth` subtracts post-GC RSS,
and `increment` subtracts the pre-call high-water mark. The runner rejects samples that fail to exceed the startup peak. These are process measurements, not allocation counts.
The full case has 5,000 delegations and 5,000 compactions. TS filters both
lists for each turn, while both native paths index them once. The product
case isolates the original no-delegation workload.
