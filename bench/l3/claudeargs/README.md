# claudeargs (LMAP-UK)

Pure port of Lair `src/backend/claude-cli.ts` at pin `e462eb0f9`: the tool table (`TOOLS`, `WEB_TOOLS`, `PARTICIPANT_OFF_TOOLS`),
`claudeArgs` argument order, `claudeWebScopeVerdict` verdict, `readContextUsage`, `relaysOf`, the `buildSpec` checks (MODEL /
SESSION_ID, ephemeral rules, args tail, compact window env value) and `fingerprintArgs`.

- `hand/claudeargs.rs` hand Rust (floor); `root.pruv` Pruv port, same fn names and order (29 fns, 9 pub; structure diff 0).
- Entries: `tool_list`, `claude_args`, `fingerprint_args`, `web_scope_verdict`, `read_context_usage`, `relays_on`, `spec_check`,
  `launch_tail`, `compact_window`. The `--settings` JSON and the app instructions come in as `str` (host). `speed`, `web_sites` and
  the web sites list only shape the settings JSON, so `ArgOpts` leaves them out.
- Callee copied unchanged (private fns): `hostWithin` from `bench/l3/langhint` (`is_upper`, `lower`, `lower_is`, `eq_lower`, `site_hit`, `host_within`).
  Not ported (host): `readImageBlocks`, `questionsOf`, `channelSettings`, `claudeSkillOverrides`, `appInstructions`, `mcpConfigArgs`, `plain`,
  spawn / stream plumbing, `webHost`.
- `judge.mjs` runs 17 exact runs of Lair lines (types stripped; claude-cli.ts, plus `hostWithin` of web-sources.ts and the light-run tool list of
  local-context.ts) and the real `buildSpec` for the spec checks, tail and env value. `run.py` reads the pin by `git -C $LAIR show`, or `--lair-copy DIR`.

```
python3 bench/l3/claudeargs/run.py                    # structure, cases, mutants, perf
python3 bench/l3/claudeargs/run.py --only cases --lair-copy DIR
```

Known differences: `isAbsolute` is posix (leading `/`; the judge runs on Linux / macOS); `RULE_KINDS[type]` in Lair reads the prototype (type
`constructor` / `toString` / `__proto__` gives a function as kind): the spec judge uses an own-key lookup (KD-1); the 40-unit label never ends in half a
surrogate pair (KD-2); `hostWithin` folds ASCII only (the langhint KD, non-ASCII upper case hosts are not generated); `compact_window` takes
tokens >= 0 and <= 1e12; `read_context_usage` has `has_list` + `Vec<MemIn>` (GAPFIX11-D1, GAPS LMAPUK-G1) and `kind` as an i64 code (D3).
rs/llvm: the harness links with the hand types since K14 stage A (GAPS LMAPUK-G2 closed 2026-12-10): 8932 cases, 0 differences on both back ends.

Measured 2026-12-08: 8932 generated cases, hand = Pruv = spec (0 differences; Lair vs spec differ on 390 readContextUsage cases, KD-1/2 only).
62 mutants: 62 killed or rejected by the verifier (5 rejected). Perf smoke (rs/rust, PC Linux WSL and Mac, 9 rounds): allocs equal; time 0.88x-1.06x (GAPS LMAPUK-P1).
