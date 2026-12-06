# Row-tail decisions

This benchmark ports the decision logic in Lair's `src/backend/session-preview.ts` at `5d1a968f`. The hand implementation and the Pruv implementation use the same loops, borrows, branches and builder operations. Pruv contracts and loop invariants specify boundary cases and selection properties.

| Input | Codes in order from zero |
| --- | --- |
| Activity kind | command, file-change, web-search, image, tool, agent, other |
| Command action | read, search, list, other or missing |
| Activity status | running, other |
| Approval status | pending, other |
| Attention kind | question, browser-wait, other |
| Turn status | running, stopping, waiting-approval, failed, interrupted, unknown, completed |

| Entry | Result |
| --- | --- |
| `keyed_end` | UTF-8 byte length after removing one final `: `. |
| `tool_key_code` | 0 none, 1 read, 2 search, 3 list, 4 command, 5 fileChange, 6 webSearch, 7 image, 8 tool. |
| `earliest_pending` | First pending index with the smallest UTF-8 byte order, or -1 for no match or mismatched inputs. |
| `agent_pick` | [running agent count, last running agent index]. Index -1 means no match. Mismatched inputs give [0, -1]. |
| `last_running` | Last running index with a tool key, or -1 for no match or mismatched inputs. |
| `running_code` | 0 question, 1 approval, 2 single agent's titleI18n, 3 subCount, 4 subOne, 5 subMany, 6 tool's titleI18n, 7 keyed tool, 8 progress, 9 working. |
| `streaming` | True for running, stopping or waiting-approval. |
| `drop_fence_lines` | Remove whole lines whose first non-ASCII-whitespace bytes are three backticks or tildes of the same kind. Keep the original bytes of the retained lines and join with LF, including empty lines. |
| `preview_code` | 0 prompt, 1 question, 2 approval, 3 failure with error text, 4 keyed failure, 5 reply, 6 running, 7 stopping, 8 interrupted, 9 unknown, 10 empty reply. |
| `attention_has` | Whether the requested attention code appears. |
| `deepest_project` | First containing project with the greatest supplied UTF-16 path length, or -1 for no match or mismatched inputs. |
| `worktree_origin_code` | 0 omit field, 1 registered record projectId, 2 deepest project ID, 3 null. |

## Host contract

The host supplies parallel arrays in the same order as the original activities, approvals and project map. It retrieves records using the returned indices and builds wire text and Korean fallback text with `wire` and `wireKo`. It slices a keyed fallback at the UTF-8 offset from `keyed_end`. It supplies the selected tool's key code, using zero for absence. It supplies titleI18n presence for the selected agent and tool. The branch ignores whether the title itself is empty. The host also computes progress, error, prompt and title lines with `firstLine`, and assembles the record and optional fields.

The host computes `display = displayText(turnDisplay(turn, streaming(status)))`. The `has_reply` flag means `firstLine(drop_fence_lines(display), 120)` is nonempty. The host derives the question and browser wait flags from `attention_has`. The host computes project containment using `withinPath` and supplies the original path's UTF-16 code unit length. It checks whether the record projectId is registered and whether sourceRoot is truthy. Empty or missing sourceRoot means false.

## Known differences

| Entry | Lair | Port and independent oracle |
| --- | --- | --- |
| `earliest_pending` | Compares UTF-16 code units. | Compares UTF-8 bytes using `text_before`, which calls `str_cmp` (LMAPDR-G1). The judge checks with Node's buffer comparison. An ordering inversion can occur when the first differing characters are supplementary and U+E000–U+FFFF. |
| `drop_fence_lines` | Recognizes ECMAScript Unicode whitespace before a fence. | Recognizes ASCII bytes 9, 11, 12, 13 and 32 before a fence. An explicit ASCII regex provides the independent oracle. |

## Running

Build `pruvc-rs` with `cargo build --release`. Put Rust, Node and a compatible LLVM toolchain on PATH. Run `python3 bench/l3/rowtailpick/run.py --only cases`, then repeat with `--only mutants` and `--only perf`. `PRUVC_RS` can select the compiler executable. The judge checks the pinned executable source lines before running them with host stubs in Node. `--lair-copy PATH` points to a tree with the pinned source file and avoids the default local Lair Git lookup.

Both back ends run the same generated fixtures against the hand and Pruv implementations. Mutants count as killed only if verification rejects them or the judge sees a differing result. Performance smoke alternates lane order and reports median nanoseconds and the Pruv/hand ratio, with no performance gate.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 7.1-8.5 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | drop_fence_lines n=1048576 | 0.951 (0.929-0.970) | at or under hand |
| rs/rust | earliest_pending n=100000 | 0.625 (0.613-0.689) | at or under hand |
| rs/rust | preview_code n=1000000 | 1.007 (0.991-1.012) | noise band (over median) |
| rs/rust | last_running n=100000 | 1.024 (0.962-1.063) | noise band (over median) |
| rs/rust | deepest_project n=100000 | 0.904 (0.868-0.915) | at or under hand |
| rs/llvm | drop_fence_lines n=1048576 | 0.987 (0.954-1.038) | noise band (under median) |
| rs/llvm | earliest_pending n=100000 | 0.824 (0.792-0.856) | at or under hand |
| rs/llvm | preview_code n=1000000 | 0.988 (0.986-0.997) | at or under hand |
| rs/llvm | last_running n=100000 | 0.983 (0.959-1.067) | noise band (under median) |
| rs/llvm | deepest_project n=100000 | 0.908 (0.867-0.918) | at or under hand |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 37.2-46.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | drop_fence_lines n=1048576 | 0.865 (0.790-0.991) | at or under hand |
| rs/rust | earliest_pending n=100000 | 0.824 (0.677-0.867) | at or under hand |
| rs/rust | preview_code n=1000000 | 0.969 (0.918-1.962) | noise band (under median) |
| rs/rust | last_running n=100000 | 0.998 (0.924-1.083) | noise band (under median) |
| rs/rust | deepest_project n=100000 | 0.914 (0.887-1.066) | noise band (under median) |
| rs/llvm | drop_fence_lines n=1048576 | 1.075 (0.818-1.460) | noise band (over median) |
| rs/llvm | earliest_pending n=100000 | 0.898 (0.865-0.989) | at or under hand |
| rs/llvm | preview_code n=1000000 | 1.054 (0.472-1.640) | noise band (over median) |
| rs/llvm | last_running n=100000 | 0.958 (0.930-0.987) | at or under hand |
| rs/llvm | deepest_project n=100000 | 0.939 (0.896-1.060) | noise band (under median) |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 17.9-20.9 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | drop_fence_lines n=1048576 | 0.879 (0.827-0.909) | at or under hand |
| rs/rust | earliest_pending n=100000 | 0.721 (0.644-0.805) | at or under hand |
| rs/rust | preview_code n=1000000 | 0.955 (0.940-1.000) | at or under hand |
| rs/rust | last_running n=100000 | 1.042 (0.864-1.091) | noise band (over median) |
| rs/rust | deepest_project n=100000 | 0.942 (0.825-1.034) | noise band (under median) |
| rs/llvm | drop_fence_lines n=1048576 | 0.924 (0.915-1.009) | noise band (under median) |
| rs/llvm | earliest_pending n=100000 | 0.917 (0.822-0.927) | at or under hand |
| rs/llvm | preview_code n=1000000 | 1.017 (0.981-1.122) | noise band (over median) |
| rs/llvm | last_running n=100000 | 0.972 (0.948-1.098) | noise band (under median) |
| rs/llvm | deepest_project n=100000 | 0.919 (0.870-1.072) | noise band (under median) |
