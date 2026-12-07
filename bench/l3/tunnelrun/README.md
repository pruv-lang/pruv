# Cloudflare run decisions

Pure decisions from Lair commit `5f14b25b`, `src/desktop/remote-routes/cloudflare-run.ts`: `toRunCode` (138-144), `setInfo`'s same-check (191-195), `wanted` (202-211) and `onTunnelState` (300-332).

- `hand/tunnelrun.rs` is the Rust reference, in idiomatic shape: enums for every kind (`Code` 35 variants, `TunnelCode` 45, run state, public check, tunnel event, mode, stage, via), structs (`Info`, `Event`, `Effects`, `WantFacts`, `Want`), `Option` for the nullable code, mode and via, `u32` for the port and the connection count. `root.pruv` and `pruv.json` build the same entries.
- Entries: `to_run_code`, `same_info` (setInfo's "nothing changed" test), `wanted`, `next_info` (the info an event leaves) and `event_effects` (which of stopPoll, start the poll timer, reset the retry count, read the connection count and run the public check the event makes, and whether it blocks the key).
- Hand Rust has no byte walking here; the only integers are the port and the count (`u32`). Pruv takes them as `i64`, copied and compared only, so no range `requires` is needed; the harness feeds `0..=4294967295` and converts at the boundary (LMAP*/R-6p-21: `u32`/`usize` entry fields are not taken on rs/llvm).
- `lair-lines.json` preserves the source lines. `judge.mjs` asserts them line by line against the supplied copy and runs them in an isolated Node VM with fakes for the host: the account state, the door snapshot, the poll timer (a counter for `stopPoll` and `setInterval`), `readyConnections`, `runPublicCheck`, `log`. `onTunnelState` is judged for every start info x event x code x timer pair; the effects are read from the fakes. `harness.rs` decodes test packets and measures smoke. `run.py` builds both backends, compares cases, runs source mutants and measures perf smoke.

The host keeps: the tunnel id and hostname strings, the manager, timers and probes themselves, the `id`/`disposed` guard, `log`, the async connection read. Packets (kebab-case names, comma lists) exist only in the harness.

## Run

From the Pruv worktree root, with Node providing `node:module.stripTypeScriptTypes`, Python 3, rustc, clang and the rs compiler (`PRUVC_RS`). `--lair-copy` defaults to the adjacent `_lair` directory (untracked) and must contain `src/desktop/remote-routes/cloudflare-run.ts` at the pinned commit.

```sh
python3 bench/l3/tunnelrun/run.py cases --lair-copy bench/l3/tunnelrun/_lair
python3 bench/l3/tunnelrun/run.py mutants --lair-copy bench/l3/tunnelrun/_lair
python3 bench/l3/tunnelrun/run.py perf --rounds 7
python3 bench/l3/tunnelrun/run.py perf --alternate next_info --pairs 9
```

The LLVM build links through `tests/llvm_lto.py` `bench_link_args`.
