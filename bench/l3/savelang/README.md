# LMAP-OQ savelang

Ports the language-selection, recovery-postpone and save-location verdicts of Lair `ea9c703a`. The hand Rust and Pruv implement the same eight public functions in the same order.

| Lair file and lines | Port function and inputs | Return codes | Judged on real Lair code |
|---|---|---|---|
| conversation-language.ts 37 | `text_language_source(has_session: bool)` | 0 screen language, 1 session stored language | yes |
| conversation-language.ts 31-38 | `engine_language_source(follows_screen: bool)` | 0 English, 1 text language | yes |
| conversation-language.ts 42-43 | `lineage_pick(earlier_found: bool, retry_of_present: bool, retry_found: bool)` | 0 none, 1 earlier delegation, 2 retry-of delegation | yes |
| conversation-language.ts 40-47 | `answer_lang_source(has_current: bool, current_lang_present: bool, asked_present: bool)` | 0 none, 1 current answer language, 2 lineage asked answer language, 3 ask the host | yes |
| recovery-postpone.ts 5-15 | `postpone_verdict(id_matches: bool, save_ok: bool)` | 0 id mismatch, 1 save ok, 2 save threw | yes |
| save-locations.ts 12 | `save_root_control(path: str)` | `bool`: contains a control character | yes |
| save-locations.ts 12-13 | `save_root_check(control: bool, present: bool)` | 0 ok, 1 control character, 2 path missing | yes |
| save-locations.ts 18-28 | `real_root_verdict(resolved: bool, is_dir: bool, same_path: bool)` | 0 ok, 1 link, 2 path missing | yes |

Verdict codes are `i64`. When the current task has no answer language the verdict ends at code 0; `answerFor` is called only on code 3. Postpone code 1 updates the in-memory `dueAt` and the change notification, code 2 records the save exception, and the host arms the timer for every code. Before saving, the control-character error takes precedence over path existence.

The host owns marker-file reads, trim, caching, language conversion and output, delegation and turn lookup, session cloning, clock and ISO strings, saving, logging and timers. Save-path normalisation and existence, realpath/stat, path comparison, exception construction and propagation of an existing WireError are also host work. The harness models the effect of each verdict code in one place.

Both implementations walk `u8` bytes with `usize` indexes. C1 characters are C2 80..9F in UTF-8, and U+2028/U+2029 are E2 80 A8 and E2 80 A9. The byte-scan contract fixes whether a control character is present for paths up to 4,096 bytes. Host input is valid UTF-8; a lone UTF-16 surrogate cannot reach a UTF-8 host.

## Running

```sh
python3 bench/l3/savelang/run.py --only cases --lair-copy bench/l3/savelang/lair-copy
python3 bench/l3/savelang/run.py --only mutants --mutants 0:15 --lair-copy bench/l3/savelang/lair-copy
python3 bench/l3/savelang/run.py --only mutants --no-verify --lair-copy bench/l3/savelang/lair-copy
python3 bench/l3/savelang/run.py --only perf --rounds 11 --cells S100,S4096,tiny,M --lair-copy bench/l3/savelang/lair-copy
```

Uses Node 26.4 and the Rust/Pruv toolchain. By default the source is `git show ea9c703a:<file>` from a local Lair repository; where that is missing, `bench/l3/savelang/lair-copy` is used. Output goes to `work/`. Every run checks the number and order of public functions.

The runner checks all 92 lines of the three Lair files by line number, first line and SHA-256 prefix. Six runtime import paths are wired to stubs and every other line is checked byte for byte. Node strips type-only imports, and the runner syntax-checks the rewritten files, stubs and judge.

The default 7,226 cases are 5,726 boundary and combination cases plus 1,500 random inputs controlled by `--seed` and `--random`. They cover language selection and the cache after a marker change, current-task and delegation-lineage priority, recovery id and save outcome, control-character position and 4 KiB paths, ordinary filesystem errors and WireError. Cases are compared on rs/rust and rs/llvm. The 15 mutants are detected on rs/rust as a contract violation or a difference from the Node verdict.

In perf, S100 and S4096 scan a clean path and a path with a control character at the end; tiny is the answer-language verdict; M sums the results of all eight functions. Lane order alternates every round; median, allocation count and checksum are recorded. Short bool verdicts belong to the LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1 family. When a byte walk exceeds 1.5x the runner prints LMAPJM-P1 / LMAPEV-P1. The byte loops in both implementations relate to LMAPGI-G1 / LMAPHS-G1. LMAPIW-P1 / LMAPCF-G1 do not apply.

## Known differences

No intentional differences, no confirmed bug differences, no confirmed accidental differences.
