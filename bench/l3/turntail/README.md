# Phone turn tail (turntail)

Status: LMAP-XD done (3518 cases, 518 of them fixed, 0 unexplained differences on rs/rust and rs/llvm; 10/10 mutants killed). Notes: `work/lmapxd/NOTES.md` (not in git). Perf is smoke only: S 1.09x / 1.35x, M 0.93x / 1.08x, L 1.12x / 1.27x (rs/rust / rs/llvm, PC Linux, 9 rounds); rs/llvm M and L use 1.65x / 1.94x peak heap (per-call record list views). GAPS LMAPXD-P1..P5.

Pinned Lair commit `dc75b4738`, file `src/remote/phone-shapes.ts`: the tail of `turnOf` (lines 1073-1171, run by the judge as `tailOf(turn, context)`) with the callees `put`, `putI18n`, `putI18nList`, `pickSet`, `appActionLineOf`, `rewindOf`, `scrub`, `docLocOf`, `webEvidenceOf`, `evidenceOf`, and `isWireText` from `src/shared/i18n/wire.ts`. The judge cuts the lines from the pinned source and runs them (types stripped with `stripTypeScriptTypes`).

| Port | Source |
| --- | --- |
| `turn_tail_of(t, ev, has_web, web, ctx) -> String` | one pass writing the `JSON.stringify` text of the tail object, keys in the TS write order |
| scrub, JSON writer, evidence | copied from `bench/l3/evidview` |
| app action line | copied from `bench/l3/cardver` |
| private `rewind_of` | from `bench/l3/turnside`; here a missing worktree id and `""` match on both sides |

Host (not ported): reading the stored turn into `Tail` (`has_*` flags for optional records, `cp_kept_entries` = length of `kept.entries`, `m_count` = length of `memory.items`). Evidence and its web part are separate parameters (a record with list fields as a field of an entry record with list fields is refused).

## Known differences

KD-1: `handoff` is copied by spread in Lair, so a stored object with keys in another order than the declared one (mode, from, turns, omitted, clipped, decisions, attachments, chars, recovered, summary, restart, importedSkipped, importedSummary, text) is outside the port. Lone surrogates are outside the port (KD-TN1; the judge generates none). No generated case differs.

```sh
cd bench/l3/turntail
python3 run.py --rounds 9
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). `--only structure|cases|mutants|perf`; `PRUVC_RS` / `CLANG` select a compiler. Smoke perf cells: `S` (execution and plan, 1e6 calls), `M` (every block, 5 of each list, 1e5), `L` (50 app actions, 20 async questions, 100 changed files, 20 overlaps, evidence with 20 sources, 1e4).
