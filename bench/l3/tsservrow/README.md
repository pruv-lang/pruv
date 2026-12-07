# tsservrow (LMAP-SR)

Pure port of the Tailscale Serve row judgement in Lair `src/renderer/remote-tailscale-serve.ts` at commit `512ea1d47`:
phase / on / address / suggested port, port address builder, open and turn-off guards, human-phase resume pick,
copy target, describe rows (description items, side buttons) and context-menu groups.

The host keeps DOM, i18n, IPC, clipboard, timers, reread, waiting and async flows. The host also parses the URL:
`port_address` takes the original origin (raw text on parse failure), the origin without a port, a parsed flag,
the scheme default port and the new port. `describe` returns description items followed by side buttons; the host
appends the reread item. Menus are at most one group: an empty Vec means no menu.

Hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).

Run from the repo root (needs Node with `stripTypeScriptTypes`, a built `pruvc-rs`, Rust and clang):

```sh
python3 bench/l3/tsservrow/run.py --lair-copy DIR   # DIR holds src/renderer/remote-tailscale-serve.ts at 512ea1d47
```

`--only cases|mutants|perf` runs one step. Without `--lair-copy` the judge reads the pinned commit from `$LAIR_REPO`.
`PRUVC_RS`, `RUSTC` and `CLANG` override tool paths.
