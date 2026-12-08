# LMAP-UI — work scan budget, pages and checkup picks (Lair `src/backend/migrate/work-scan.ts` + `work-checkup.ts`)

Lair commit `18e452470`. The pure parts of the work scan (`ScanBudget` spend / renew / release, `insideRoot`, the
`inspectFolder` order, the `toRow` other and name, the `add` merge, the `publish` log decision, `page`, the `mainPage` order
and window) and of the checkup (`addTo`, `mergeEntry`, `verdictOf`, `scopeDirs`, `listed`, `claudeRulesMode`,
`extraAccounts`, the `fileView` / `mcpOtherView` display, `opencodeMcp`, the `mcpOtherView` order and the `factsOf` picks).
Timers, Promises, AbortSignal, fs / stat / git reads, the `Map`s keyed by folder, ISO time text, sha256 keys, JSON reads and
object assembly stay on the host.

## Entries (`hand/scanpage.rs`, `root.pruv`, same 24 functions in the same order)

`spend`, `renew`, `release`, `inside_root`, `in_temp`, `inspect_order`, `row_other`, `row_name`, `add`, `publish`, `page`,
`main_order`, `main_window`, `add_to`, `merge_entry`, `verdict_of`, `scope_dirs`, `listed`, `claude_rules_mode`,
`extra_accounts`, `display_of`, `opencode_mcp`, `mcp_other_order`, `facts_of`.

* The budget is a value record (`Budget { left, time_up, gate }`); `spend` returns the new budget plus `wait` (blocked at
  the gate) and `pause` (`onPause` fired); `renew` / `release` return `woke` (a gate was opened).
* `page` / `main_window` return windows (`at`, `next`, `more`); the host looks rows up. `main_order` returns row indices in
  `lastAt` desc / id asc order plus the folded count (ISO text order = ms order for 0..=9999 years).
* `listed`, `extra_accounts`, `mcp_other_order` return indices; `facts_of` returns `agents_at` (index of the folder's
  AGENTS.md entry, which the host uses to look up `judged.states`).
* `claude_rules_mode` takes per-plugin facts (`Files`, `disabled`) that the host reads from settings.json; `opencode_mcp`
  takes `live` per server entry (`isRecord(raw) && enabled !== false && (command | url is a string)`).

Hand Rust walks `u8` / `usize` (LMAPHE-S1). Entry `requires` stay on the judged range; there is no per-element `forall`.

Shape differences (GAPFIX-11 is not on this base):

* `add` / `merge_entry` / `add_to`: hand `&mut`, Pruv `take` + return (`merge_entry` edits the found entry in place with
  `vec_at_mut`); `add_to` reads and rebuilds the list (LMAPUI-G2).
* `merge_entry`: `has_folder: bool, folder: &str` for `Option<&str>` (LMAPPLAN102-G1; excluded from the structure diff).
* `extra_accounts`: Pruv takes `Vec<EngineOf>` (one-field wrapper; LMAPPLAN97-G1 / GAPFIX7-B); the harness wraps.
* `MainKey.last_ms` is `Option<u64>` on both sides (LMAPUI-G1).
* `named_in(e, name)` helper instead of passing `vec_get(..).rels` (LMAPUI-G3, rs/rust emit).

## Not ported (host)

`arm` / `disarm` timers, the gate Promise, `goneView`, `readGitInfo`, `stat`, `resolve`, `isAbsolute` of the raw folder,
`keyOf`, `toISOString`, `isRecord` / `Object.hasOwn` JSON reads, `importSources`, `deps.mcpServers`, the `imported` count.

## Known differences

None. The judge runs the exact Lair lines; the only edit is the `ScanBudget` constructor (TypeScript parameter properties
spelled out as fields, because Node strips types only).

Gaps cited: LMAPPLAN97-G1, GAPFIX7-B, LMAPPLAN102-G1, LMAPHE-S1, LMAPIW-P1. New: GAPS LMAPUI-G1, LMAPUI-G2, LMAPUI-G3.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/...` holding `backend/migrate/work-scan.ts`, `work-checkup.ts`, `engine-rule-files.ts`,
`checkup-io.ts` and `shared/mcp-types.ts` at the pin; never committed).

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 3000] [--seed N]
MUTANTS_ONLY=name1,name2 python3 run.py --only mutants
```

Smoke cells: `spend_M` (200000 spends), `page` M (20000 log slots) / L (200000), `inside_root_M` (20000 paths),
`merge_entry` M (2000 merges) / L (20000), `verdict_of_M`, `main_order_M`, `add_M`, `display_of_M` (2000 each),
`row_other_tiny`, `inspect_order_tiny`; allocation count and peak heap come from the counting allocator in `harness.rs`.
