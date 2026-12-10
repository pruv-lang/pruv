# LMAP-HD / LMAP-ZK: claudeact

The decision half of `src/backend/claude-activity.ts` at Lair `dc75b4738`: tool input to activity record fields and file change counting. Pruv base commit: `dc22156d`.

`hand/claudeact.rs` and `root.pruv` have the same types, control flow and allocation spots. `judge.mjs` reads the pinned source file, checks each judged line range by line number and sha256, builds its own TypeScript module from those ranges (so the file's imports are not loaded) and computes the expected answers from that module. No source text of the original is kept in this folder.

| Original piece | Entries | Types |
| --- | --- | --- |
| Title and body limits | `title_limit`, `detail_limit`, `title_range`, `title_cut`, `head_len`, `tail_start` | `TitleRange` |
| Result text | `result_text` | `Vec<ResultItem>`, `ItemKind` |
| Tool classes and display decisions | `tool_class`, `asks_user`, `plan_file`, `is_image_path`, `image_limit`, `first_line_end`, `why_range`, `todo_done`, `todo_detail` | `ToolClass`, `Why`, `WhySource`, `Vec<Todo>` |
| File fields and change counting | `file_field`, `change_field`, `is_created`, `created_content_field`, `created_end`, `created_line_count`, `created_text_diff`, `patch_added`, `patch_removed`, `patch_diff` | `Option<FileField>`, `Option<ContentField>`, `Vec<Hunk>` |
| Approval text | `proposed_parts`, `prefix_lines` | `Vec<Part>`, `PartCode` |
| Web results | `web_status`, `query_end`, `web_error_range`, `error_limit`, `web_code_error`, `keep_final_url`, `keep_web_code` | `Option<WebStatus>`, `Range` |
| Record keeping | `put_action`, `keep_prior` | `PutAction` |

## Structure against hand Rust

`run.py` compares the two sources token by token after removing proof clauses, type declarations, borrow and move words, integer casts and the builder spellings (`string_push_str`, `vec_push`, `vec_get`).

| Item | Hand Rust | Pruv | Differences |
| --- | --- | --- | ---: |
| Types | enums and records | the same enums and records | 0 |
| Function signatures | `usize` positions, `u8` bytes, `Option` results | the same | 0 |
| Function bodies | | the same control flow and allocation spots | 0 |

## Host side

The clock, event emission, the maps and sets, JSON field reads, translated and Korean title texts, path resolution and browser / app-action display stay in the host. So do the `mcp__server__tool` title split, the `pattern · path` join of a read target, and the choice of title by name inside one tool class (`TodoWrite` / `ExitPlanMode` / `TaskCreate` / `TaskUpdate`, `Task` / `Agent` / delegate). New at `dc75b4738` and also host work: the `readPaths` field of Read / Grep / Glob, the title of a command-mode delegation (first line of the trimmed description or command, then cut like any title; `judge.mjs` has rows for it) and dropping the body of a completed delegate result.

The host passes presence and truthiness separately: an empty string still takes its place in the file field priority. Text ranges are UTF-8 byte offsets; the host appends the title ellipsis and the fallback text of an empty web error. The host decides whether a web code is a JS integer and whether it is 400 or more, and passes `String(code)` for the error text. Texts are valid UTF-8, so a lone surrogate never reaches the port.

Very large inputs are cut in the body instead of rejected at the entry: `result_text` skips a value over 100,000 bytes, `patch_diff` skips a hunk with a header over 100,000 bytes or more than 1,000,000 lines (and any line over 100,000 bytes), and `todo_detail` leaves out a content over 100,000 bytes (the mark stays).

The case lines carry numeric codes and column lists; `harness.rs` turns them into the enums and records.

## Known differences

Each row has a spec judge in `judge.mjs`.

- KD-1. Titles, the restart reason and the `Error:` prefix trim ASCII white space only.
- KD-2. When a UTF-16 limit falls inside a surrogate pair, the whole character is dropped. TS keeps one surrogate.
- KD-3. A tool name or todo status equal to an object prototype key is treated as a generic tool / the default status.

## Running

From the repository root. `PRUVC_RS` can point to a prebuilt compiler. The source is read with `git show dc75b4738:src/backend/claude-activity.ts` from the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`), or from `--lair-copy DIR` (`DIR/src/backend/claude-activity.ts`). For a PC run pass an untracked copy outside `work/` and delete it afterwards.

```sh
python3 bench/l3/claudeact/run.py --only cases
python3 bench/l3/claudeact/run.py --only mutants
python3 bench/l3/claudeact/run.py --only perf --cells M,L --rounds 9
```

## Results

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
