# endhook

LMAP-OU. `hand/endhook.rs` and `root.pruv` implement the pure parts of `src/backend/claude-session-end-hooks.ts` at Lair
commit `ebf521df` (81 lines, judged lines 9-81): `MANAGED_SETTINGS` path choice (lines 11-12), `declaresSessionEnd`
(lines 30-35), the `enabledPlugins` fold of `enabledPluginPaths` (lines 39-44), its `isAbsolute(path)` check (line 52) and
the `claudeHasSessionEndHook` ladder (lines 58-80).

Host code stays in Lair: `readFile`, `JSON.parse`, `Promise.all`, `homedir()`, `process.platform`, the `object()` narrowing
(the host passes shape facts), the ENOENT / other-error split, the path texts (LMAPIW-P1: `managed_kind` returns a code) and
the `Set.has` lookups on the installed plugin ids.

Entries:
- `declares_end(body_is_obj, hooks_is_obj, hooks_len, body_len)`: both `SessionEnd` lengths are passed (-1 when absent or not
  an array), the entry picks `body.hooks` over `body` itself.
- `enabled_order(ids: Vec<String>, ons: [i64])`: `ons[i]` 1 for `true`, 0 for `false`, 2 for anything else. Returns the
  surviving ids in Set order as the index of the add that put each in (a delete then a re-add moves it to the end).
  The Lair consumer only uses `enabled.size` and `enabled.has`, so the order is not observable through the Node judge; the
  encoding keeps it as the brief asked. `ensures` is soundness only (bounded, every index points at an `on` of 1); an empty
  result satisfies it (LMAPKF-C1 open for this entry, completeness is carried by the Node cases and mutants).
- `install_path_ok(path, win32)`: node:path posix / win32 `isAbsolute`; no loop, three bytes at most.
- `hook_verdict(settings_errored, disable_all, any_declares, plugin_true)`: `settings_errored` first (the settings read is in
  one `Promise.all` before the `disableAllHooks` check), `plugin_true` is "a plugin phase file declares SessionEnd or any
  plugin phase read failed" (both give true).
- `managed_kind(platform)`: darwin 0, win32 1, other 2.

Bytes are walked as `u8` with `usize` indexes in both lanes, never widened to `i64` (LMAPHE-S1). Both lanes keep the fold as a
plain `Vec` with in-place removal.

`judge.mjs` runs the exact source lines (stand-ins for the imports, a fake file system, asserted by line number and hash)
through `enabledPluginPaths`, `declaresSessionEnd`, `claudeHasSessionEndHook` and per-platform module loads. `harness.rs`
compares the hand and generated Rust lanes with it on rs/rust and rs/llvm. Run `python3 bench/l3/endhook/run.py` from the
repository root; `--lair-copy DIR` (a folder holding `src/backend/claude-session-end-hooks.ts` at the pinned commit) replaces
`git show`. `--only cases|mutants|perf`, `--random`, `--seed`, `--rounds`.
