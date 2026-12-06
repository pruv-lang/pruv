# LMAP-QN · claudeworker

Pure parts of Lair `src/backend/claude-worker.ts` at commit `5f14b25b`: activity titles, edit-path checks and worker
boundary / prompt text.

## Step 0: redesign list

- JSON / `unknown` -> the host passes type flags and per-field values.
- Path tail split / filter / slice / join -> a backward byte scan and borrowed ranges.
- UTF-16 `slice`, first line -> UTF-16 width counted from UTF-8 bytes, plus a newline test.
- String-keyed tables and `Object.keys` -> fixed compares and a walk over a key list.
- Node `path.relative` -> a lexical compare of normalised POSIX absolute paths.
- PATH split -> byte ranges; the executable check and its cache are host.
- Text part map / filter / join -> the host picks parts, one builder appends them.
- Nested boundary object -> one integer code per dimension.
- Locale templates -> the host selects pieces, the port assembles them by mode.
- Processes, exceptions, events, timers, file system -> host.

## Source and entries

Judge: copies the function text and the needed constant / type declarations of the pinned file, asserts them line by line,
strips types with `stripTypeScriptTypes`, and runs them.

| Lair function and lines | Pruv entry | Result |
|---|---|---|
| count 28 | `safe_count` | non-negative JS safe integer or 0 |
| tail 31, activityTitle 33-39 | `tool_title` | tool name and title |
| ACTIVITY_KIND 41-42 | `activity_kind` | 0 other, 1 read, 2 search, 3 list, 4 command, 5 web, 6 edit |
| relativeTo 44-47 | `relative_to` | byte start to slice from the original path; 0 means the original |
| activityTarget 49-55 | `activity_target` | target capped at 500 UTF-16 units; empty means JS undefined |
| resultText 57-62 | `result_text_join` | string or None; `Some("")` is valid |
| EDIT_TOOLS 64-69, editPaths 71-77 | `edit_paths_ok` | 0 unknown tool, 1 unknown key, 2 missing / empty / wrong-type path, 3 allowed (host then uses the input path) |
| sandboxAvailable 92-104 | `path_dirs`, `sandbox_available` | end-exclusive byte offset pairs of the non-empty PATH parts; decision on the host executable flags |
| sameOrAncestor 128-131 | `same_or_ancestor` | same or ancestor |
| workerBoundary 143-154 | `worker_boundary` | base-4 encoding of the boundary means |
| workerPrompt 160-169 | `worker_prompt` | per-mode task and answer-language lines |

- Mode codes: 0 research, 1 check, 2 write, 3 generate. Platform codes: 0 other, 1 darwin, 2 linux.
- Boundary code digits, lowest first: read.files, read.shell, write.files, write.shell, first shell means, second shell means,
  network.shell, network.web. Digit values: 0 engine-rule, 1 none, 2 app, 3 os. A second shell digit of 0 is omitted.
- Hand Rust walks bytes as `u8` and positions as `usize`, never widened to `i64`. Path offsets become the ABI `i64` only on return.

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
python3 bench/l3/claudeworker/run.py --only cases --lair-copy /path/to/pinned-tree --seed 1 --random 500
python3 bench/l3/claudeworker/run.py --only mutants --lair-copy /path/to/pinned-tree
python3 bench/l3/claudeworker/run.py --only perf --rounds 5
```

`--lair-copy` is a directory holding `src/backend/claude-worker.ts`; without it the pinned commit is read from the default Lair
checkout. `--pinned-brief` uses a file provided with the brief. `PRUVC_RS` sets the compiler; rs/llvm links through
`llvm_lto.bench_link_args`. The default generator compares 361 fixed boundary cases and the seeded random cases.

Mutants: title limit 60 -> 59, unknown edit key code 1 -> 2, dropping the Linux `socat` requirement.

## GAP LIST and smoke

- All smoke cells are off the gate. `tool_title/M`, `activity_target/M` and `worker_prompt/M` are string builders (no by-value
  String helper, LMAPJW-P1/P2 not used). `edit_paths_ok/tiny` and `same_or_ancestor/tiny` fall in the LMAPJE-P1 / LMAPJP-P1
  tiny cross-object entry family. No constant-text entries.
- The runner prints per-cell time, allocation count, peak heap and, on rs/llvm, max RSS.
- `result_text_join` needs a `push_part` helper because a `Vec<String>` element is usable only as a direct user-fn argument
  (LMAPFA-G1); hand Rust has the same helper.
