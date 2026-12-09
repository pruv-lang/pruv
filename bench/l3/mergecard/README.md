# Merge card step (mergecard)

Status: LMAP-WX done (4828 cases, 0 unexplained differences on rs/rust and rs/llvm, 19 KD-clip rows; 104/104 mutants killed). 1338 of the cases are fixed inputs random generators rarely make (clean flags alone, empty file list with large dropped counts, trim boundaries, control characters in every text field). Notes: `work/lmapwx/NOTES.md` (not in git). Smoke perf only.

Pinned Lair commit `dc75b4738`, files `src/backend/app-actions.ts` (lines 282–299 `tx` / `SAID` / `clip`, 2699–2751 `prepareMergeStep`, 2753–2786 `recheckStep`) and `src/shared/i18n/wire.ts` (31–34 `wire`). The judge checks both sha256 sums, asserts the cut lines, and runs the exact lines as Lair inside a fake class whose `host` answers the reads (types stripped with `stripTypeScriptTypes`; the Electron imports are never loaded).

| Port | Source lines |
| --- | --- |
| `merge_args(step, basis)` | app-actions.ts 2700–2727 and 2729–2742 (phase 1: problem, target, method, message, expect head / fingerprint, clean flags) |
| `merge_lines(i, text_lang)` | app-actions.ts 2705–2751 (phase 2: the `step.preview` lines, from the redacted message and head) |
| `recheck_project(evidence, now)` / `recheck_worktree(action, live, expect_head, expect_fp)` | app-actions.ts 2758–2786 (`recheckStep`, project branch and worktree branch) |
| `problem_text`, `problem_key`, `why_text`, `registered_meantime` | `tx` texts of those lines and `SAID.registeredMeantime` (286); the key-only `wire(...)` objects of wire.ts 31–34 |
| private `clip`, trim set, UTF-16 unit counter | copied from `bench/l3/actshape` (LMAP-WI) |

Two phases, as the host contract needs: phase 1 `merge_args` returns what the host writes into the step (`problem` by enum, `target`, `method`, `message`, `expect_head`, `expect_fingerprint`, the clean flags); the host copies `basis.problem` / `preview.error` text and i18n for `FromBasis` / `FromPreview`, calls `redact` on the chosen message and on `preview.head`, then phase 2 `merge_lines` writes `step.preview`. With no basis `merge_args` returns `problem: CheckFailed` and nothing else (the host leaves `step.preview` alone). `recheck_*` return a verdict: `Go`, `Skip` (the host sets `step.skipped`), `GoExpect(head)` (the host writes `args.expectHead`), `Stop(why)` (the host renders `why_text` in both languages).

| Shape | Reason |
| --- | --- |
| `Recheck::GoExpect(String)` and a `Go` arm for `expect ?? live.head` with both absent | `Option<String>` in an enum payload is refused (LMAPPLAN106-G1). Lair writes `undefined` there, which is the same as no write. |
| `Lang { Ko, En }` plus an `is_ko` flag into the line writers | `tx(lang, ko, en)` has no closure in Pruv; each writer picks its text from the flag. |
| Two "no problem" tests `falsy` (`!step.problem`) and `undef` (`=== undefined`) | A prior problem of `''` is falsy but defined; the three guards differ. |
| `typeof message === 'string'` is `Option<String>`; the trimmed view is asked per use | A `str` view cannot be stored in a local (`array_alias`). |
| `files.length` is the count `files`; counts past 2^62 add as 0 | The judged range never reaches it. |
| Texts that are only constants are builders into one `String` (`lit`) | LMAPIW-P1 for the constant-text entries. |

Host (not ported): the async reads (`projectBasis`, `mergeLive`), `redact`, the map lookups, writing the results back into `step`, building the `{ key }` wire object.

## Known differences

`clip` (120 UTF-16 units) and `redact(head).slice(0, 12)` keep a lone high surrogate in Lair when the cut falls inside an astral pair; the port drops that char. The spec lane swaps only those two cuts for a whole-char cut and the row is tagged `KD-clip`. Nothing else differs.

```sh
cd bench/l3/mergecard
python3 run.py --rounds 5
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--lair-copy DIR` reads a checkout whose two files must match the pinned sha256 sums. Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `args_S` (merge with a preview, 1e6), `args_M` (each action and problem path in turn, 1e6), `lines_S` (sync-base, 1e6), `lines_M` (merge with dirty files and a 3 KB message, 1e5), `recheck_S` (each verdict in turn, 1e6).

## Mutants

`run.py` carries 104 text mutants of `root.pruv` (104/104 killed); each edit must match one fragment. A mutant that no case can tell apart (`cap_guard`, `bl+dl+3 == 1e6` is out of the judged range) was dropped as equivalent.
