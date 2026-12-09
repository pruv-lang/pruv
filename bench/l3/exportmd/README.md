# LMAP-HN · Session Markdown export

The text builder of Lair `dc75b4738:src/backend/session-export.ts` as hand Rust and Pruv. Base: Pruv `bc97e3fb`.
`split_reply` / `visible_reply` and their callees are copied from `bench/l3/replyblocks`; `origin_label` and its
callees from `bench/l3/threadslot`.

## Entries

| Entry | Behaviour |
| --- | --- |
| `first_line(text, maximum)` | Picks the first non-blank line and trims it. Adds an ellipsis when it exceeds the UTF-16 unit limit. A negative limit follows JS `slice` from the end. |
| `block_text(text)` | Trims trailing whitespace and appends a closing fence when the number of fence-like lines is odd. |
| `code_span(text)` | Replaces LF with a space and adds inline code marks. |
| `reply_choice(status, reply)` | Status 0-2 gives the streaming reply, the rest the body of the finished reply. |
| `unmentioned_results(result_paths, change_paths)` | Original indexes of results not among the changed paths, in order, duplicates kept. |
| `head_section(...)` | Title, working folder, times and export scope. |
| `turn_section(...)` | Leading separator, request, reply, report, files, delegations, usage and compaction marks. |
| `memories_section(memories, labels)` | The section with its leading separator, when there are memories. |
| `join_document(text)` | Collapses runs of LF to two at most, trims trailing whitespace, appends one LF. |
| `export_name(title, date_text, fallback)` | First title line up to 40 UTF-16 units with forbidden file-name characters replaced. The date is the first 10 bytes of the host-formatted ASCII time. |

The host formats local times, numbers, the `taskOf` result and the displayed prompt and steer texts. `turn_section`
also takes the raw prompt. Every section ends its lines with LF; the host concatenates the head, turn and memories
sections and calls `join_document`.

Codes follow the order of the TS tables. Turn status: running / waiting-approval / stopping / completed / failed /
interrupted / unknown. Approval status: pending / accepted / declined / expired. Delegation status: running /
completed / failed / timeout / stopped / interrupted / unknown. Approval kind: 0 question, 1 command, 2 file change.
Language: 0 Korean, 1 English. Flag arrays hold 0 or 1. Fixed text comes in the 59-slot `labels`, in the order of the
`label_*` functions. A section is empty when the field arrays of one list differ in length. The reply size limit is the
1 GiB input range of the copied reply parser.

## Intent, accidents and known differences

| Class | What |
| --- | --- |
| Intent | Changed paths are not repeated in the result-file section. A running reply hides everything after the separator. An empty answer to a question keeps its stated value. `changes-more` appears only in a section with changed files. |
| TS limit | Inline code containing a backtick is always wrapped in two backticks; runs of backticks in the input can move the code boundary in a renderer. Both ports keep the TS delimiters. |
| TS accident | An odd fence is closed with three backticks even when it opened with tildes; fence syntax and mark pairing are not checked. The final LF collapse also applies inside fences. |
| KD-1 | The six ASCII whitespace bytes replace JS Unicode whitespace, also in the copied reply-block parser (including the `\s*` / `\s+` of the suggestion-chip bullet pattern that now also gates lines after a blank gap). |
| KD-2 | When the UTF-16 limit would split a surrogate pair, the whole pair is left out. |
| Constraints | LMAPBB-G2: times are formatted by the host. LMAPAM-P1: records with string fields are passed as per-field arrays. LMAPEZ-C1: array lengths are checked at run time. LMAPBF-G1 (R-6e-9 blocks `len(vec_get::<String>(..))`): both ports use the `text_length` helper. LMAPE-G6: appends use the same UTF-8 boundary check. Copied functions are unchanged; the new builders prove the length relation around each append. |

## Run

From the repository root. `PRUVC_RS` picks the compiler; linking follows the shared runner and `PRUV_CLANG`. Node must
support `module.stripTypeScriptTypes`.

```sh
python3 bench/l3/exportmd/run.py --only cases --random 100 --seed 2026
python3 bench/l3/exportmd/run.py --only mutants
python3 bench/l3/exportmd/run.py --only perf --rounds 7
```

With no `--only`, all three steps run. Without a Lair checkout, pass `--lair-copy DIR` holding the pinned `src/` files.
`judge.mjs` checks the export source line by line and the dependencies by SHA-256, runs the needed lines unchanged, and
asserts the count of every known-difference substitution. Whole-document expectations come from the original
`sessionMarkdown`. `--only cases --hand-only` checks hand Rust without the compiler.

## Results

PC Linux, `run.py --random 100 --seed 2026 --rounds 7 --lair-copy DIR`, Lair `dc75b4738`. rs/rust and rs/llvm, hand and
Pruv: 2,585 cases each, 0 unexplained differences (339 answers differ from raw Lair output through a known
difference). Hand and Pruv have the same 162 function names in the same order. The cases include fixed inputs for
suggestion chips separated by blank lines, and control characters, empty lists and all-false / all-true flags.

| Mutant | Result |
| --- | --- |
| Drop the final LF of an empty document | rejected by the verifier |
| Skip the closing fence | 14 cases |
| Drop the ellipsis of the command preview | 6 cases |
| List changed paths in the result section too | 122 cases |
| Change the separator between file name and date | 160 cases |
| Allow a fourth chip line before a blank line ends the block | 29 cases |
| Skip the bullet test on the line after a blank gap | 36 cases |

Smoke only, PC Linux, 7 rounds, Pruv / hand Rust (owed to REMEAS-n; no cell reaches 1.5x). "Before" is the LMAP-HN smoke
at Lair `9f9b2ef1`, on an older compiler.

| Cell | rs/rust before | rs/rust now | rs/llvm before | rs/llvm now |
| --- | ---: | ---: | ---: | ---: |
| `join_document` L, 4 MiB | 0.889x | 0.680x | 1.075x | 0.735x |
| `block_text` M, 100,000 calls | 1.043x | 0.848x | 0.865x | 0.740x |
| `export_name` S | 1.011x | 1.022x | 0.995x | 0.877x |

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 7.7-11.8 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | join_document L | 1.025 (1.009-1.037) | over hand in every run |
| rs/rust | block_text M | 0.932 (0.921-0.934) | at or under hand |
| rs/rust | export_name S | 0.938 (0.935-0.958) | at or under hand |
| rs/llvm | join_document L | 1.111 (1.077-1.118) | over hand in every run |
| rs/llvm | block_text M | 0.840 (0.819-0.848) | at or under hand |
| rs/llvm | export_name S | 0.919 (0.911-0.943) | at or under hand |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 2.8-9.6 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | join_document L | 1.001 (0.971-1.038) | noise band (over median) |
| rs/rust | block_text M | 0.926 (0.914-0.932) | at or under hand |
| rs/rust | export_name S | 0.928 (0.924-0.960) | at or under hand |
| rs/llvm | join_document L | 1.088 (0.939-1.107) | noise band (over median) |
| rs/llvm | block_text M | 0.823 (0.778-0.845) | at or under hand |
| rs/llvm | export_name S | 0.919 (0.848-0.940) | at or under hand |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | join_document L | 1.034 (1.026-1.061) | over hand in every run |
| rs/rust | block_text M | 0.924 (0.916-0.937) | at or under hand |
| rs/rust | export_name S | 0.944 (0.936-0.951) | at or under hand |
| rs/llvm | join_document L | 1.091 (1.071-1.159) | over hand in every run |
| rs/llvm | block_text M | 0.835 (0.828-0.849) | at or under hand |
| rs/llvm | export_name S | 0.915 (0.913-0.943) | at or under hand |
