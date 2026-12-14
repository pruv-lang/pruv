# Claude activity streams at Lair ff223ee4f

Use a release compiler, Node with TypeScript and module hooks, rustc and LLVM 22.
Set `PRUVC_RS` to the compiler and `LAIR_REPO` to a local Lair checkout if needed.
Run from this directory.

```sh
python3 run.py --only streams
python3 run.py --only streams --lane commands --timing
python3 ../codexact/shape.py claudeact
python3 run.py --only cases
```

The streams runner archives the pinned source under /tmp and removes it on exit.
Pass `--lair-copy DIR` to reuse an archive. It imports the activity factory and
its display dependencies with a synthetic clock, and isolates the unused account
imports. Each *_cases.mjs builds sequences of raw calls. Each *_test.rs only decodes
the corresponding typed projections and serializes snapshots. Host fixture transport,
time injection, comparison, reference code and timing are outside the Pruv product.
No tool is invoked. All command inputs and account values are synthetic.

`work/<lane>_hashes.json` contains the SHA-256 of compact sorted-key JSON per case
for TS, hand Rust and the verified Rust and LLVM backends. Array order matters.
ISO times are compared as milliseconds. Each timing sample uses a predecoded batch
and 10 iterations, with 9 alternating pairs per backend. The shape check compares
generated and hand parameter/result ownership and types, treating borrowed vectors
and slices as read-only sequences. It also checks explicit loops. Small inline
operations are inventoried in shape.py. Allocation sites are reviewed manually.

## Expected results

444 sequences. Activity (80), commands (85) and files (136) are raw-equal.
Tools (143) have 137 raw matches and six UTF-16 boundary differences at zero-based
indices 16, 17, 19, 40, 41 and 43. In each, a JS detail ends in one unpaired high
surrogate. Rust and Pruv retain complete Unicode scalars. The runner stores the
unchanged TS hash, checks the exact differing field and requires equality on the rest.
Six BMP controls are included. No other difference is accepted.

Activity includes thinking, notes, notices, WebFetch and WebSearch. It also replays
each of the 21 populated EngineEvent output kinds between valid calls as an orphan
result. File streams cover edits, writes, notebooks, change summaries, file callbacks
and plan-folder decisions with POSIX /work and Windows C:\work as explicit current
directories. Tool cases cover provisional and final rows, task and agent tools,
questions, app actions, browser displays and 818 bilingual action names.

Each family has independent state. The tool lane accepts up to 200 distinct IDs.
The mixed output enum is blocked (gaps/events.pruv). The same recursive argument
restriction as ../codexact/gaps/tools_nested.pruv applies. See ../codexact for
the shared display domain. The stream uses an empty registered provider-key set.
The separate 101,805-case decision suite includes 120 registered-key inputs,
plus its original KD-1/2/3 classifications. Its extracted ranges and stubs apply
only to that suite. The sections below describe the earlier decision benchmark.

---

# LMAP-HD / LMAP-ZK / LMAP-ADW: claudeact

The decision half of `src/backend/claude-activity.ts` at Lair `fc7754176`: tool input to activity record fields and file change counting. Pruv base commit: `47197f73`.

`hand/claudeact.rs` and `root.pruv` have the same types, control flow and allocation spots. `judge.mjs` reads the pinned source file, checks each judged line range by line number and sha256, builds its own TypeScript module from those ranges (so the file's imports are not loaded) and computes the expected answers from that module. For the key redaction it does the same with a few ranges of `src/backend/provider-accounts.ts`. The port's own expectations (KD-1) come from the same module text with JS syntax edits (`trim()` and `\s` made ASCII). No source text of the original is kept in this folder.

| Original piece | Entries | Types |
| --- | --- | --- |
| Title and body limits | `title_limit`, `detail_limit`, `title_range` (`titleOfRedacted`), `command_title` (`commandTitle`), `head_len`, `tail_start` | `TitleRange`, `CommandTitle` |
| Result text | `result_text` | `Vec<ResultItem>`, `ItemKind` |
| Tool classes and display decisions | `tool_class`, `asks_user`, `plan_file`, `is_image_path`, `image_limit`, `first_line_end`, `why_range`, `todo_done`, `todo_detail` | `ToolClass`, `Why`, `WhySource`, `Vec<Todo>` |
| File fields and change counting | `file_field`, `change_field`, `is_created`, `created_content_field`, `created_end`, `created_line_count`, `created_text_diff`, `patch_added`, `patch_removed`, `patch_diff` | `Option<FileField>`, `Option<ContentField>`, `Vec<Hunk>` |
| Approval text | `proposed_parts`, `prefix_lines` | `Vec<Part>`, `PartCode` |
| Web results | `web_status`, `query_end`, `web_error_range`, `error_limit`, `web_code_error`, `keep_final_url`, `keep_web_code` | `Option<WebStatus>`, `Range` |
| Record keeping | `put_action`, `keep_prior` | `PutAction` |

## Structure against hand Rust

`run.py` compares every struct and enum declaration of the two sources, then compares the code token by token after removing proof clauses, borrow and move words, integer casts and the builder spellings (`string_push_str`, `vec_push`, `vec_get`).

| Item | Hand Rust | Pruv | Differences |
| --- | --- | --- | ---: |
| Types | enums and records | the same enums and records | 0 |
| Function signatures | `usize` positions, `u8` bytes, `Option` results | the same | 0 |
| Function bodies | | the same control flow and allocation spots | 0 |

## Host side

The clock, event emission, the maps and sets, JSON field reads, translated and Korean title texts, path resolution and browser / app-action display stay in the host. So do the `mcp__server__tool` title split, the `pattern · path` join of a read target, and the choice of title by name inside one tool class (`TodoWrite` / `ExitPlanMode` / `TaskCreate` / `TaskUpdate`, `Task` / `Agent` / delegate). Redaction of connected account keys (`redactProviderKeys`, a module key set in `src/backend/provider-accounts.ts`, ported by `bench/l3/keyredact`) is host work too: the host redacts first and passes the redacted text to `title_range`, `command_title` and `head_len`. `headOf` redacts after its empty check, and a non-empty text stays non-empty. `tail_start` and `query_end` take the text as is, as Lair does. Also host work: the `readPaths` field of Read / Grep / Glob, the title of a command-mode delegation (first line of the trimmed description or command, then cut like any title; `judge.mjs` has rows for it) and dropping the body of a completed delegate result.

The host passes presence and truthiness separately: an empty string still takes its place in the file field priority. Text ranges are UTF-8 byte offsets; the host appends the title ellipsis and the fallback text of an empty web error. The host decides whether a web code is a JS integer and whether it is 400 or more, and passes `String(code)` for the error text. Texts are valid UTF-8, so a lone surrogate never reaches the port.

Very large inputs are cut in the body instead of rejected at the entry: `result_text` skips a value over 100,000 bytes, `patch_diff` skips a hunk with a header over 100,000 bytes or more than 1,000,000 lines (and any line over 100,000 bytes), and `todo_detail` leaves out a content over 100,000 bytes (the mark stays).

The case lines carry numeric codes and column lists; `harness.rs` turns them into the enums and records.

## Known differences

Each row has a spec judge in `judge.mjs`.

- KD-1. Titles, the restart reason and the `Error:` prefix trim ASCII white space only.
- KD-2. When a UTF-16 limit falls inside a surrogate pair, the whole character is dropped. TS keeps one surrogate.
- KD-3. A tool name or todo status equal to an object prototype key is treated as a generic tool / the default status.

## Running

From the repository root. `PRUVC_RS` can point to a prebuilt compiler. The source is read with `git show fc7754176:<path>` (`src/backend/claude-activity.ts` and `src/backend/provider-accounts.ts`) from the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`), or from `--lair-copy DIR` (`DIR/<path>`). For a PC run pass an untracked copy outside `work/` and delete it afterwards.

```sh
python3 bench/l3/claudeact/run.py --only cases
python3 bench/l3/claudeact/run.py --only mutants
python3 bench/l3/claudeact/run.py --only perf --cells M,L --rounds 9
```

## Results

### Lair fc7754176 (LMAP-ADW)

PC Linux: 101,805 cases (seed 1, of which 15,309 fixed, 120 of those with registered keys) pass on rs/rust and rs/llvm with 0 unexplained differences. All 10 mutants are killed on both back ends: the verifier rejects 4, and 6 change results (`title_before_redact` feeds the port the text before redaction).

Smoke, PC Linux, tree `47197f73` + LMAP-ADW, medians of 9 alternating rounds, load 0.7-1.1. Pruv / hand Rust. Not counted numbers.

| Cell | Input | Back end | Time | Allocations | Peak heap | Max RSS |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| M | `command_title` over 100,000 short strings | rs/rust | 0.941x | 0 / 0 | equal | 1.000x |
| M | `command_title` | rs/llvm | 0.907x | 0 / 0 | equal | 0.982x |
| M | 1,000,000 `tool_class` calls | rs/rust | 0.875x | 0 / 0 | equal | 1.000x |
| M | `tool_class` | rs/llvm | 0.897x | 0 / 0 | equal | 1.083x |
| L | `created_text_diff` over 20,000 lines | rs/rust | 0.961x | 17 / 17 | 1.000x | 1.000x |
| L | `created_text_diff` | rs/llvm | 1.438x | 17 / 17 | 1.000x | 1.003x |
| L | `patch_diff` over 2,000 hunks x 10 lines | rs/rust | 1.094x | 17 / 17 | 1.000x | 0.999x |
| L | `patch_diff` | rs/llvm | 1.004x | 17 / 17 | 1.000x | 0.999x |

### Lair dc75b4738 (LMAP-ZK)

Mac: 101,685 cases (seed 1, of which 15,189 fixed) pass on rs/rust and rs/llvm with 0 unexplained differences. All 8 mutants are killed on both back ends: the verifier rejects 4, and 4 change results.

Smoke, PC Linux, tree `dc22156d` + LMAP-ZK, medians of 9 alternating rounds, load 0.2-0.3. Pruv / hand Rust. Not counted numbers.

| Cell | Input | Back end | Time | Allocations | Peak heap | Max RSS |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| M | `title_cut` over 100,000 short strings | rs/rust | 1.011x | 0 / 0 | equal | 1.000x |
| M | `title_cut` | rs/llvm | 0.844x | 0 / 0 | equal | 1.000x |
| M | 1,000,000 `tool_class` calls | rs/rust | 0.882x | 0 / 0 | equal | 1.000x |
| M | `tool_class` | rs/llvm | 0.882x | 0 / 0 | equal | 1.000x |
| L | `created_text_diff` over 20,000 lines | rs/rust | 0.971x | 17 / 17 | 1.000x | 1.000x |
| L | `created_text_diff` | rs/llvm | 1.468x | 17 / 17 | 1.000x | 1.000x |
| L | `patch_diff` over 2,000 hunks x 10 lines | rs/rust | 1.041x | 17 / 17 | 1.000x | 1.032x |
| L | `patch_diff` | rs/llvm | 1.277x | 2027 / 17 | 1.422x | 1.009x |

### Lair 50cca85c (LMAP-HD, history)

PC Linux: 86,496 cases (seed 1) and 29,885 cases (seed 2, 1,000 random groups) pass on rs/rust and rs/llvm with 0 unexplained differences. All 5 mutants are killed on both back ends: the verifier rejects 3, and 2 change results. The normalized structure diff between hand Rust and Pruv is 0.

Smoke, PC Linux: medians of 11 rounds with alternating run order, Pruv time / hand Rust time. These are not counted numbers; REMEAS measures those.

| Cell | Input | rs/rust | rs/llvm |
| --- | --- | ---: | ---: |
| M | `title_cut` over 100,000 short strings | 0.900x | 0.974x |
| M | 1,000,000 `tool_class` calls | 0.737x | 0.936x |
| L | `created_text_diff` over 20,000 lines | 0.960x | 0.821x |
