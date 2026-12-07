# sendpick (LMAP-SS)

Pure port of Lair `src/renderer/send-to-computer.ts` at commit `512ea1d47`: send error classification,
receivable host filter and pill mode, last replied turn pick, all-turns joiner, target key, send / submit
judgement, computer and chat list views and picked-row preservation.

Translated labels and display prompts are passed in by the caller. DOM and focus, IPC, search timers,
summary requests and the module's target sets stay in Lair.

Hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).
The last replied index is `Option<i64>` in Pruv, adapted at the harness boundary to Rust `Option<usize>` (LMAPRO-G1).
Input turns are accepted up to 202 (the judged boundary); Lair requests at most 201 for the all-turns joiner.

Run from the repo root (needs Node with `stripTypeScriptTypes`, a built `pruvc-rs`, Rust, clang, Python `resource`):

```sh
python3 bench/l3/sendpick/run.py --lair-copy DIR   # DIR holds src/renderer/send-to-computer.ts at 512ea1d47
python3 bench/l3/sendpick/run.py --only cases|mutants|perf --lair-copy DIR
```

Without `--lair-copy` the judge reads `git show 512ea1d47:src/renderer/send-to-computer.ts` from `$LAIR_REPO`.
The oracle checks a pinned hash for every copied source line. Smoke alternates call order per cell and reports
median time and process max RSS.
