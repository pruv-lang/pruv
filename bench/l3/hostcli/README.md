# LMAP-UF — host CLI decisions (Lair `src/server/cli.ts`)

Lair commit `18e452470`. The judged pieces of `src/server/cli.ts` (line numbers at the pin, asserted by `run.py` on every run):
`parseArgs` 68-81, `requireFlag` 83-89, `parseAddressFlag` 145-159, `VIA_HELP` 161, `checkVia` 171-180, `AddressOp` ..
`dropBindingsTransform` 182-279 (`effectiveVia`, `hasCloudflareTunnelOrigin`, `planAddresses`, `newlyOpenedStop`),
`readConfiguredAddresses` 281-303, `offlineCleanupView` 305-331, `isHostNotRunning` 861-864, `describeEngineSteps` 977-994,
`judgeBackupAfterLoss` 1240-1273. The judge also runs the real `channelOrigin` (shared.ts 1149-1163), `tunnelOfAddress`
(shared.ts 877-881) and `ENGINE_LABELS` (contracts.ts 472, 474).

## Entries (`hand/hostcli.rs`, `root.pruv`, same 16 functions in the same order)

`channel_origin` (copied unchanged from `bench/l3/origins`: hand lines 9-193, Pruv lines 7-56 and 97-362), `parse_args`,
`require_flag`, `address_list`, `check_via`, `effective_via`, `has_cloudflare_tunnel_origin`, `plan_addresses`, `newly_opened`,
`newly_opened_stop`, `drop_bindings`, `configured`, `cleanup_reason`, `is_host_not_running`, `describe_engine_steps`,
`backup_verdict`.

Redesign (Step 0, the full list is in the work NOTES):

* `Map<string, string | true>` → `Vec<FlagRow{key, value: FlagVal{On, Text}}>`, first place / last value, built in two passes
  over a borrowed `HashMap<&str, usize>` + `HashSet<&str>` (no in-place edit of a record Vec).
* throws → result enums (`AddrErr`, `ViaErr`, `PlanErr`, `Reason`, `BackupKind`) or `Option`; the host writes the fixed messages.
  Texts built from parts (via notices, the newly-opened stop text, engine lines, backup errors) are ported.
* `address_list` returns `AddrOut{err, item, origins}` (not `Option<Vec<String>>`: LG-11 / GAPFIX-11 is not on this base).
* `RemoteSettings` → `Current{addresses, via, enabled, binding_origins, cf_origin}`; `JSON.stringify(cloudflare)` → via / enabled
  compare (the port is never changed by the plan).
* `newlyOpened` is its own entry over host-given `before` / resolved origin lists; the reason text is `OpenReason`.
* `dropBindingsTransform` returns the verdict `Dropped{action: Untouched | Kept | Removed, kept}`.
* `isHostNotRunning` regex → two byte substring searches. `trim` / `[\s,]+` = JS white space (U+0009-000D, 0020, 00A0, 1680,
  2000-200A, 2028, 2029, 202F, 205F, 3000, FEFF) as UTF-8 byte patterns.

Hand Rust walks bytes as `u8` / `usize` (LMAPHE-S1); no regex crate, no per-element `forall` on entries, no sort.

## Not ported (host)

`resolveWebBindings` (the host runs it on the Fine list / plan and writes its problem text), `tunnelOfAddress` (not ported by
`bench/l3/wizardsteps` either; the host passes one `TunnelRow` per address), `effectiveWebOrigins`, `webOriginIdOf`, `webOpenUrl`,
file / JSON reads, `typeof` / truthiness of registry fields (host passes bools / options), `process.env.USER ?? LOGNAME`, `stat` /
`inspectRecordsBackup` and the error `code ?? message` pick (host passes fact enums + the `why` text).

## Known differences

| id | kind | Lair | here |
| --- | --- | --- | --- |
| KD-1 | inherited | `channelOrigin` trims / lowercases with Unicode rules (origins KD-1) | ASCII, as in `bench/l3/origins`. Address items never hold white space (the `[\s,]+` split removes it), so only a non-ASCII letter that lowercases to ASCII (e.g. U+212A) differs; not generated |
| KD-2 | bound | unbounded strings / arrays | Pruv pushes stop at 1e9 bytes / 2^40-1 items (`push_s`, `push_text`); not reachable, not judged |
| KD-3 | host | `ENGINE_LABELS[engine]` on a prototype key (`constructor`, `__proto__`) or an integer-like key (Object.entries reorders it) | not judged: engine keys in cases are non-integer, non-prototype |

Gaps cited: LG-11 (owned `Option<Vec<String>>` result), STR-COPY-1 (String copies at the boundary). New rows: LMAPUF-P1 (rs/llvm `via_tiny` 7.4x: typed entry calls `pruv_owned_check_v1` twice per
`Vec<record>` param; rs/rust 1.47x entry guard), LMAPUF-P2 (rs/llvm borrowed-key set / map peak heap: `opened_M` 3.63x,
`plan_remove_M` 1.62x, `parse_M` 1.47x), LMAPUF-P3 (tiny cells 1.0-1.5x: text helpers, entry guard).

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/server/cli.ts`, `DIR/src/remote/shared.ts`, `DIR/src/shared/contracts.ts` at the pin; never committed).

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed N]
```

Case kinds: `A` parseArgs → requireFlag, parseAddressFlag, checkVia; `P` planAddresses (+ newlyOpened, newlyOpenedStop,
dropBindingsTransform on remove); `C` readConfiguredAddresses; `R` offlineCleanupView; `H` isHostNotRunning; `S`
describeEngineSteps; `B` judgeBackupAfterLoss; `D` dropBindingsTransform on settings read again at save time (no `web`,
`web` without `bindings`, or a bindings list). `harness.rs` plays the host (`host_tunnel` = tunnelOfAddress over the ported
`channel_origin`).

Smoke cells: `parse_args` M (2000 argv, half flags, repeating keys) / L (20000), `plan_addresses` remove M (8 addresses, 200
binding origins, remove 100), add / via tiny, `newly_opened` M (2000 resolved, 1000 before), `describe_engine_steps` tiny (6
engines), `check_via`, `cleanup_reason`, `backup_verdict` tiny; allocation count and peak heap come from the counting allocator.
