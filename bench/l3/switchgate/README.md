# switchgate (LMAP-NZ)

Pure judgement ladders of Lair `src/desktop/targets/window-switch.ts` (273 lines, Lair commit 54e1878a, whole-file SHA-256 in `judge.mjs`).
Electron objects, the `jobs` Map, listeners, timers, `notify` sending, the `t(...)` texts, `connections.open`, `stage`, `prepareClose`,
`announceReplace`, `spawnTargetWindow` / `openTargetWindow*` forwarding and the promise plumbing stay on the host.

## Pieces (line numbers re-read at 54e1878a)
- `known_verdict` — `known` l62: text and (`local` or a registered host). The host asks the registry only for a non-local text.
- `switch_precheck` — `switchTargetOutcome` l166-180: 0 refuse unknown, 1 refuse no window / front page, 2 ignored (request page is not the front page,
  or the older job is `preparing`), 3 same, 4 same + the `failed` notice (an older job existed), 5 start. The host cancels the older job for 3..5.
- `run_verdict` — `run` l105-158: the host passes `alive()` at each check (`alive_a` after connect, `alive_b` after stage, `alive_c` after the paint wait,
  `alive_d` after prepareClose, `alive_e` after announceReplace) and the paint result (0 painted, 1 timeout / load failure, 2 cancelled). The record lists
  outcome (0 switched, 1 superseded, 2 cancelled, 3 refuse = the host throws), notice (0 none, 1 connect error text, 2 loadFailed, 3 loadTimeout,
  4 cancelled), `discard`, `unlock`, `announced`; the host runs discard, then unlock, then the notice.
- `settle` — `switchTargetOutcome` l184-188: a thrown run of a cancelled job is `superseded`.
- `paint_first` — `waitWindowPaint` l225-243 (and the `waitPaint` rule l77-102): first deciding event wins; codes 0 painted, 1 window closed,
  2 render-process-gone, 3 did-fail-load main frame, 4 did-fail-load without `isMainFrame`, 5 did-fail-load sub frame (ignored), 6 contents destroyed,
  7 timeout. Result 0 painted, 1 closed, 2 load-failed, 3 timeout, -1 no decision. Positions are `usize` in hand and Pruv (LMAPKG-S1).
- `wait_clamp` — l228 `Math.max(0, Math.min(waitMs, loadLimitMs))`.
- `reported_state` — `openTargetWindowReported` l252-254: 0 unavailable, 1 opened (host passes 0 for an undefined `waitMs`), else 2 + paint code.

## Notes
- Hand Rust walks event codes as `i64` values read from the slice by `usize` position (LMAPHE-S1: no widening of positions).
- Entry requires stay in the judged range (`reported_state` needs a paint code 0..3; nothing else has a `requires`).
- The window-already-destroyed early `closed` of `waitWindowPaint` l222 and the `job.cancelled` check at the end of `waitPaint` are host (the first is the
  same verdict as the `closed` event; the second is the `cancelled` paint code).
- `wait_clamp` rows with `waitMs <= 0` mirror the asserted expression of l228 (the real code returns `opened` before it reaches the timer).
- `from_is_window` with no window is unreachable (a window argument is the window); the judge skips those masks.

## Run
`python3 bench/l3/switchgate/run.py --lair-copy bench/l3/switchgate/lair-copy [--perf --rounds 3]`: the Node judge imports the real
`createWindowSwitch` (only the `electron` / `i18n` value imports are replaced by a fake window class and an identity `t`; every case drives
`switchTargetOutcome` / `openTargetWindowReported` with fake deps and reads throws, outcomes, notices, discard / setEnabled / announce calls and the timer delay);
hand Rust, Pruv rs/rust and rs/llvm, 27 mutants. `lair-copy/` holds the pinned TS file.
