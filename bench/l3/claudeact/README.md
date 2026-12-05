# LMAP-HD: claudeact

The decision half of `src/backend/claude-activity.ts` at Lair `50cca85c`: tool input to activity record fields and file change counting. Pruv base commit: `617773f0`.

`hand/claudeact.rs` and `root.pruv` have the same types, control flow and allocation spots. `judge.mjs` checks the needed source lines one by one, copies them into its own TypeScript module (so the file's imports are not loaded) and computes the expected answers from that copy.

| Original piece | Entries |
| --- | --- |
| Title and body limits | `title_limit`, `detail_limit`, `title_range`, `title_cut`, `head_len`, `tail_start` |
| Result text | `result_text` |
| Tool classes and display decisions | `tool_class`, `asks_user`, `plan_file`, `is_image_path`, `image_limit`, `first_line_end`, `why_range`, `todo_done`, `todo_detail` |
| File fields and change counting | `file_field`, `change_field`, `is_created`, `created_content_field`, `created_end`, `created_line_count`, `created_text_diff`, `patch_added`, `patch_removed`, `patch_diff` |
| Approval text | `proposed_parts`, `prefix_lines` |
| Web results | `web_status`, `query_end`, `web_error_range`, `error_limit`, `web_code_error`, `keep_final_url`, `keep_web_code` |
| Record keeping | `put_code`, `keep_prior` |

## Host side

The clock, event emission, the maps and sets, JSON field reads, translated and Korean title texts, path resolution and browser / app-action display stay in the host. So do the `mcp__server__tool` title split, the `pattern · path` join of a read target, and the choice of title by name inside one tool class (`TodoWrite` / `ExitPlanMode` / `TaskCreate` / `TaskUpdate`, `Task` / `Agent` / delegate).

The host passes presence and truthiness separately: an empty string still takes its place in the file field priority. Text ranges are UTF-8 byte offsets; the host appends the title ellipsis and the fallback text of an empty web error. The host decides whether a web code is a JS integer and whether it is 400 or more, and passes `String(code)` for the error text. A patch is passed as four formatted header strings per hunk plus cumulative exclusive line ends. `proposed_parts` returns (part code, edit index) pairs in order.

## Known differences

Each row has a spec judge in `judge.mjs`.

- KD-1. Titles, the restart reason and the `Error:` prefix trim ASCII white space only.
- KD-2. When a UTF-16 limit falls inside a surrogate pair, the whole character is dropped. TS keeps one surrogate.
- KD-3. A tool name or todo status equal to an object prototype key is treated as a generic tool / the default status.

## Running

From the repository root. `PRUVC_RS` can point to a prebuilt compiler. Without `--lair-copy` the source is read from `work/lmaphd/lair` if present, else with `git show 50cca85c:<path>` from the Lair checkout. For a PC run pass an untracked copy outside `work/` and delete it afterwards.

```sh
python3 bench/l3/claudeact/run.py --lair-copy bench/l3/claudeact/_lair --only cases
python3 bench/l3/claudeact/run.py --lair-copy bench/l3/claudeact/_lair --only mutants
python3 bench/l3/claudeact/run.py --only perf --cells M,L --rounds 11
```

## Results

PC Linux: 86,496 cases (seed 1) and 29,885 cases (seed 2, 1,000 random groups) pass on rs/rust and rs/llvm with 0 unexplained differences. All 5 mutants are killed on both back ends: the verifier rejects 3, and 2 change results. The normalized structure diff between hand Rust and Pruv is 0.

Smoke, PC Linux: medians of 11 rounds with alternating run order, Pruv time / hand Rust time. These are not counted numbers; REMEAS measures those.

| Cell | Input | rs/rust | rs/llvm |
| --- | --- | ---: | ---: |
| M | `title_cut` over 100,000 short strings | 0.900x | 0.974x |
| M | 1,000,000 `tool_class` calls | 0.737x | 0.936x |
| L | `created_text_diff` over 20,000 lines | 0.960x | 0.821x |
