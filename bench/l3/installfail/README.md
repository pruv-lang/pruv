# LMAP-VC · installfail

Pure port of the install-failure decisions in `src/backend/engine-install.ts` from Lair commit `eaaf5fab3` (read-only source; unchanged since `6962d6058`, byte-identical to `8abc683d7`): the manual install command pick, the buildSnap omission note, the policy tests, detailOf, quoteWinArg, fileReplaced, phaseOfStage, mapWindows, planResult, classifyUpdateFailure, the mergePlanEnv key rule and notFoundWire / notFoundDetail. Base: Pruv `30427a54`.

## Step 0 · design

- The host keeps child processes, timers, stage files, the output streams, the engine tables (`ENGINE_COMMANDS`, `ENGINE_LABELS`, `SOURCES`, `NPM_INSTALL`) and the wire objects. Pruv returns enums and plain strings: `Kind`, `Key` (the 10 `wireEngine.install.fail.*` keys plus `Plain`), `Manual { Unix, Windows, UseNpm }`, `Phase`, `End`, `Why { Same, Busy, Permission }`.
- `manual_pick(npm, sourced, windows)`: the `NPM_INSTALL` / `in SOURCES` checks are host table reads passed as flags; `UseNpm` is the `WireError` throw.
- `snap_tail`: tail plus `OUTPUT_OMITTED_NOTE`, cut to the last 8000 UTF-16 units without a split pair.
- `policy_hit` / `exec_policy_hit` and the busy / permission tests: the four `/i` regexes are alternations of ASCII literals, so each is an ASCII-folded substring scan over bytes (JS non-unicode `/i` never folds a non-ASCII character to ASCII, so no KD). `policySuffix` and `policyCommand` share one `policy_hit`.
- `detail_of(kind, tail, raw_tails, fallback, manual)` returns `Detail { detail, key, lines, command }`: `lines` is the wire `lines` / `line` arg, `command` the policy command. Lair chooses the policy key on `command ?`, so an empty install command keeps the plain key while the suffix stays.
- `quote_win_arg` copies spans that restart at each quote; backslash runs are doubled only before a quote or at the end. `\s` is the JS whitespace set (`space_width`, copied from [ghwatch](../ghwatch/)).
- `map_windows_kind` returns the kind only (the host calls `plan_result` for the plan branch and `detail_of` for the text); `plan_result(&Ended)` returns `InstallOut { ok, kind, detail, lines, raw }`.
- `classify_update` returns `Why`; the host keeps the original detail for `Same` and attaches the command for `Permission` (LMAPPLAN106-G1). Parts are scanned one by one: no needle holds `\n`, so no match spans the joins.
- `merge_env(base, extra, windows)` is the closed form of the delete-then-set loop over `Vec<Pair>` (no in-place map): a base key stays unless a later extra key differs from it but is equal ignoring case; its value comes from the extra key with the same spelling. An extra key is appended unless shadowed by a later extra key or already placed at its base position.
- `not_found(tail, label)` returns `NotFound { detail, line }`.
- `next`, `display_utf16_max`, `tail_start`, `utf16_units`, `trim_utf16_tail` and `last_lines` are copied unchanged from [ansitail](../ansitail/).
- Hand Rust and Pruv share the same shape. Differences, all language gaps: `detail_of` and `classify_update` take `Option<String>` where the hand takes `Option<&str>` (K07); `classify_update` returns a fieldless `Why` (LMAPPLAN106-G1: an `Option<String>` payload in an enum is refused).

Entries: `manual_pick`, `snap_tail`, `policy_hit`, `exec_policy_hit`, `detail_of`, `quote_win_arg`, `file_replaced`, `phase_of_stage`, `map_windows_kind`, `plan_result`, `classify_update`, `merge_env`, `not_found`.

## Known differences (KD)

- `mergePlanEnv` compares names with `toUpperCase()`, which also folds non-ASCII letters (`ß` -> `SS`, `ı` -> `I`, `é` -> `É`); the port folds ASCII only. The judge answers flagged cases (Windows with a non-ASCII name) with the same lines comparing ASCII-upper-cased names.
- The judge keeps env names free of integer-like keys and `__proto__` (JS object key order puts integer keys first; `process.env` names are never integer-like in practice).
- Host work, not ported: `installerSource` / table reads, `flushDecoders`, `rawOf` joining (the harness reports whether `raw` is set), the wire objects, process spawning, job objects, timers and stage-file reads.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `engine-install.ts` at `eaaf5fab3` (18-25, 28, 32, 34, 48, 189-198, 327-333, 345-350, 486-494, 501-548, 718-720, 889-900, 997-1001, 1085-1087, 1163-1192, 1195-1204, 1295-1303), then runs them type-stripped with stubs (see the top of `judge.mjs`; `process.platform` and `process.env` are set per case). Cases are fixed grids plus seeded random cases; `--count` reports how many cases JS and the KD spec disagree.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show eaaf5fab3:<path>`) or `--lair-copy DIR` holding `src/backend/engine-install.ts` at the pinned commit.

```sh
python3 bench/l3/installfail/run.py --only cases --seed 1 --random 10000
python3 bench/l3/installfail/run.py --only mutants
python3 bench/l3/installfail/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. Cell sizes are scaled down from the brief for run time: detail_of M 1000 x 10 tails of 8 KB (3 raw tails of 2 KB), L 100 x 10 tails of 64 KB; quote_win_arg M 100000 x 64 B; classify_update M 1000 x 10 results of 8 KB; merge_env M 200 base x 20 extra x 5000; policy_hit M 100000; phase_of_stage / file_replaced 1000000 and plan_result 100000 calls.
