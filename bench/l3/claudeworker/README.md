# LMAP-QN · claudeworker

Pure parts of Lair `src/backend/claude-worker.ts` at commit `dc75b4738`: activity titles, edit-path checks and worker
boundary / prompt text.

## Step 0: redesign list

- JSON / `unknown` -> the host passes type flags and per-field values.
- Path tail split / filter / slice / join -> a backward byte scan and borrowed ranges.
- UTF-16 `slice`, first line -> UTF-16 width counted from UTF-8 bytes, plus a newline test.
- String-keyed tables and `Object.keys` -> fixed compares and a walk over a key list.
- Node `path.relative` -> a lexical compare of normalised POSIX absolute paths.
- PATH split -> non-empty directory strings; the executable check and its cache are host.
- Text part map / filter / join -> the host picks parts, one builder appends them.
- Nested boundary object -> a record of named means with an optional second shell means.
- Locale templates -> the host selects pieces, the port assembles them by mode.
- Processes, exceptions, events, timers, file system -> host.

## Source and entries

Judge: `run.py` cuts 93 lines in 9 ranges of the pinned file, checks each range by line number and sha256, and writes
them to a scratch file; `judge.mjs` strips the types with `stripTypeScriptTypes` and runs them with its own fixtures.
No Lair line is kept in this folder.

| Lair function and lines | Pruv entry | Result |
|---|---|---|
| count 31 | `safe_count` | non-negative JS safe integer or 0 |
| tail 34, activityTitle 36-42 | `tool_title` | tool name and title |
| ACTIVITY_KIND 44-45 | `activity_kind` | `ActivityKind` |
| relativeTo 47-50 | `relative_to` | `Option<usize>`: byte start to slice from the original path; `None` keeps the original |
| activityTarget 52-58 | `activity_target` | optional target capped at 500 UTF-16 units |
| resultText 60-65 | `result_text_join` | string or None; `Some("")` is valid |
| EDIT_TOOLS 67-72, editPaths 74-80 | `edit_paths_ok` | `EditPathStatus`; on `Allowed` the host uses the input path |
| sandboxAvailable 95-107 | `path_dirs`, `sandbox_available` | non-empty PATH parts (`Vec<&str>` in hand Rust, `Vec<String>` in Pruv); decision from `Platform` and host executable flags |
| sameOrAncestor 131-134 | `same_or_ancestor` | same or ancestor |
| workerBoundary 146-157 | `worker_boundary` | `WorkerBoundary` with `Means` fields and `Option<Means>` for the second shell means |
| workerPrompt 163-172 | `worker_prompt` | task and answer-language lines arranged by `Mode` |

The hand and Pruv entries use named variants and optionals. The harness keeps the judge's text protocol with these mappings.

| Type | Variants and harness numbering |
|---|---|
| `ActivityKind` | 0 `Other`, 1 `Read`, 2 `Search`, 3 `List`, 4 `Command`, 5 `Web`, 6 `Edit` |
| `EditPathStatus` | 0 `UnknownTool`, 1 `UnknownKey`, 2 `InvalidPath` (missing, empty or wrong type), 3 `Allowed` |
| `Mode` | 0 `Research`, 1 `Check`, 2 `Write`, 3 `Generate` |
| `Platform` | 0 `Other`, 1 `Darwin`, 2 `Linux` |
| `Means` | 0 `EngineRule`, 1 `Denied` (Lair `none`), 2 `App`, 3 `Os` |

- The packed boundary digits are ordered from lowest to highest as read files, read shell, write files, write shell,
  first shell means, second shell means, network shell and network web. An absent second shell means is encoded as 0.
- The harness reconstructs end-exclusive PATH offsets from the returned directory strings. It encodes an absent relative
  start as 0 and an absent activity target as `-`.
- Hand Rust walks bytes as `u8` and positions as `usize`. The count in `safe_count` stays `i64` for the JavaScript safe integer range.

## Known differences

| Kind | Scope and judgement |
|---|---|
| Intent | Path decisions are lexical compares of normalised POSIX absolute paths (root, same path, prefix clash, case follow Node POSIX). Windows volumes, relative paths and file-system resolution are host. Windows `;` PATH splitting is judged by a separate spec judge. |
| Kept accident | `relativeTo` returns the original path when the descendant name starts with `..`; `sameOrAncestor` treats such a name as an ordinary component. Judged separately. |
| Fixed accident | JS table prototype names are not explicit tools: `constructor` and `__proto__` are classified other / unknown tool by the spec judge. |
| Representation | If a UTF-16 cap lands inside a surrogate pair, Pruv returns up to the last whole character; the judge removes the last lone high surrogate from the Lair result. |
| Host | The executable check and cache are host. The judge uses a fake executable check for the PATH and platform branches; locale text is not in this source, so a template fixture checks call order and line breaks. |

`runClaudeWorker`, `abortError`, `executable`, `removeStrayClaudeFolder` and `absentNoFollow` are host functions.

## Run

```sh
python3 bench/l3/claudeworker/run.py --only cases --seed 1 --random 500
python3 bench/l3/claudeworker/run.py --only mutants
python3 bench/l3/claudeworker/run.py --only structure
python3 bench/l3/claudeworker/run.py --only perf --rounds 9
```

`cases` and `mutants` need Node 26 and the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`), or `--lair-copy DIR`
holding `src/backend/claude-worker.ts` at that commit. `--hand-only` runs the judge against the hand lane alone.
`PRUVC_RS` sets the compiler; rs/llvm links through `llvm_lto.bench_link_args`. Every run also checks the structure
against the hand (fns, types, loops and pushes).

Cases: 861 generated (361 boundary cases and 500 random, seed 1) plus 674 fixed (every text field with each of
U+0000-U+001F, empty and one-element lists, the 60 / 120 / 500 unit caps with a surrogate pair across the cut,
path prefix clashes, `..` descendants, PATH separators).

Mutants (16): title limit, unknown edit key status, Linux `socat` requirement, `..` descendant accepted, relative
start off by one, first-line stop dropped, astral width 1, target cap 499, empty path allowed, prefix clash accepted,
empty PATH parts kept, check-mode read shell, scoped web, write-mode prompt order, `Some("")` turned into `None`,
negative count accepted.

## GAP LIST and smoke

- No `Vec<str>` result (`type/foreign_owned_type`), so `path_dirs` returns `Vec<String>` where hand Rust has
  `Vec<&str>` from `split` / `filter` (LMAPPLAN168-G1).
- No `match` on text (LMAPAAF-G1): `activity_kind`, `edit_tool` and `edit_key` are `string_eq` chains in Pruv and
  `match` / `matches!` in hand Rust.
- For `path_dirs` the single-byte contract pins the number of returned directories. Both backends reject a contract
  that compares the returned directory to the input with `type/foreign_owned_type: Vec<String> elements of a result cannot be read`.
  The judge checks the directory's exact byte range through the harness.
- All smoke cells are off the gate. The runner prints per-cell time, allocation count, peak heap and max RSS.
- `result_text_join` needs a `push_part` helper because a `Vec<String>` element is usable only as a direct user-fn argument
  (LMAPFA-G1); hand Rust has the same helper.

## Smoke (2026-12-10, PC Linux WSL, main e0185868, 9 alternating runs of 200000 calls, median, Pruv / hand)

| cell | rs/rust time | rs/llvm time | memory |
|---|---|---|---|
| `tool_title` M | 0.974 | 0.935 | 1.000 |
| `activity_target` M | 1.009 | 0.983 | 1.000 |
| `edit_paths_ok` tiny | 1.013 | 1.419 | 0 / 0 (rs/llvm: 1 one-time allocation of 3 bytes) |
| `same_or_ancestor` tiny | 1.092 | 1.593 | 0 / 0 |
| `worker_prompt` M | 0.992 | 0.810 | 1.000 |

Max RSS is 1.000x in every cell. The load was 5-10 while these ran. Cells over 1.0x: GAPS LMAPAAK-P1 .. P5. The
rs/llvm `same_or_ancestor` gap is the entry length guard and a spill in an otherwise identical inlined loop.
