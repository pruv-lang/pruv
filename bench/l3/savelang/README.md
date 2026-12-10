# LMAP-OQ savelang

Ports the language-selection, recovery-postpone and save-location verdicts of Lair `dc75b4738ee4` (re-pinned and re-shaped by LMAP-YG). The hand Rust and Pruv implement the same eight public functions in the same order.

| Lair file and lines | Port function and inputs | Result | Judged on real Lair code |
|---|---|---|---|
| src/backend/conversation-language.ts 37 | `text_language_source(has_session: bool)` | `TextSource { Screen, Session }` | yes |
| src/backend/conversation-language.ts 31-38 | `engine_language_source(follows_screen: bool)` | `EngineSource { English, Text }` | yes |
| src/backend/conversation-language.ts 42-43 | `lineage_pick(earlier_found: bool, retry_of_present: bool, retry_found: bool)` | `Lineage { Nothing, Earlier, RetryOf }` | yes |
| src/backend/conversation-language.ts 40-47 | `answer_lang_source(has_current: bool, current_lang_present: bool, asked_present: bool)` | `AnswerSource { Nothing, Current, Asked, AskHost }` | yes |
| src/backend/recovery-postpone.ts 13-23 | `postpone_verdict(id_matches: bool, save_ok: bool)` | `Postpone { IdMismatch, Saved, SaveThrew }` | yes |
| src/backend/save-locations.ts 12 | `save_root_control(path: str)` | `bool`: contains a control character | yes |
| src/backend/save-locations.ts 12-13 | `save_root_check(control: bool, present: bool)` | `Option<RootError { Control, Missing }>`, `None` = accepted | yes |
| src/backend/save-locations.ts 18-28 | `real_root_verdict(resolved: bool, is_dir: bool, same_path: bool)` | `RealRoot { Ok, Link, Missing }` | yes |

When the current task has no answer language the verdict ends at `Nothing`; `answerFor` is called only on `AskHost`. `Saved` updates the in-memory `dueAt` and the change notification, `SaveThrew` records the save exception, and the host arms the timer for every verdict. Before saving, the control-character error takes precedence over path existence. Lines 5-10 of `recovery-postpone.ts` (busy error class and timer constants) are host code.

The host owns marker-file reads, trim, caching, language conversion and output, delegation and turn lookup, session cloning, clock and ISO strings, saving, logging and timers. Save-path normalisation and existence, realpath/stat, path comparison, exception construction and propagation of an existing WireError are also host work. The harness models the effect of each verdict in one place.

Both implementations walk `u8` bytes with `usize` indexes. C1 characters are C2 80..9F in UTF-8, and U+2028/U+2029 are E2 80 A8 and E2 80 A9. The byte-scan contract fixes whether a control character is present for paths up to 4,096 bytes. Host input is valid UTF-8; a lone UTF-16 surrogate cannot reach a UTF-8 host.

## Running

```sh
python3 bench/l3/savelang/run.py --only cases
python3 bench/l3/savelang/run.py --only mutants
python3 bench/l3/savelang/run.py --only perf --rounds 11 --cells S100,S4096,tiny,M
```

Uses Node 26.4 and the Rust/Pruv toolchain. By default the source is `git show dc75b4738:<file>` from a local Lair repository. Without one, pass `--lair-copy DIR`, an untracked directory holding the three files at their original paths. Output goes to `work/`. Every run checks the number and order of public functions.

The runner checks the three Lair files whole by line count and SHA-256 prefix. Seven runtime import paths are wired to stubs and every other line is checked byte for byte. Node strips type-only imports, and the runner syntax-checks the rewritten files, stubs and judge.

The default run has 7,932 cases: 5,726 boundary and combination cases, 1,500 random inputs controlled by `--seed` and `--random`, and 706 fixed cases (every C0 and C1 character, DEL, U+2028, U+2029, `"`, `\`, U+FEFF and the empty path, including 4 KiB paths; and 4 runs of a freshly loaded recovery module). They cover language selection and the cache after a marker change, current-task and delegation-lineage priority, recovery id and save outcome, control-character position and 4 KiB paths, ordinary filesystem errors and WireError. Cases are compared on rs/rust and rs/llvm. The 17 mutants are detected on rs/rust as a contract violation or a difference from the Node verdict.

In perf, S100 and S4096 scan a clean path and a path with a control character at the end; tiny is the answer-language verdict; M sums the results of all eight functions. Lane order alternates every round; median, allocation count and checksum are recorded. Short bool verdicts belong to the LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1 family. When a byte walk exceeds 1.5x the runner prints LMAPJM-P1 / LMAPEV-P1. The byte loops in both implementations relate to LMAPGI-G1 / LMAPHS-G1. LMAPIW-P1 / LMAPCF-G1 do not apply.

## Results

PC Linux (2026-12-10, compiler of main `3f4bc749`), with `--lair-copy`:

- Default seed: 7,932 cases; seed 7 with `--random 8000`: 14,432 cases. rs/rust and rs/llvm both have 0 differences. All 17 mutants are rejected by the verifier.

Smoke (two runs, Pruv time / hand Rust time; not counted numbers):

| Cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| S100 | 1.04x, 1.02x | 1.60x, 1.61x |
| S4096 | 1.00x, 1.00x | 1.92x, 1.91x |
| tiny | 1.00x, 1.00x | 1.17x, 1.19x |
| M | 0.98x, 0.99x | 1.54x, 1.56x |

No cell allocates, peak heap is 0 for both and max RSS is equal. Cells over 1.0x are GAPS rows LMAPYG-P1 to P5; the rs/llvm byte walk is the main one.

## Known differences

No intentional differences, no confirmed bug differences, no confirmed accidental differences.
