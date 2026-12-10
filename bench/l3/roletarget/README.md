# LMAP-TF · roletarget

Pure port of the role-policy target choice in `src/backend/role-policy-resolve.ts` from Lair commit `6fc47362c` (read-only source), plus `withinKey` from `src/backend/path-compare.ts`. Base: Pruv `f3f5ffa2`.

## Step 0 · design

- The host passes facts, not Lair objects. Per target it supplies a `Slot` row (usable verdict, skip flag, engine, model, `Option<String>` effort/speed, account, running count); the verdict for each row comes from `target_readiness`, which the host calls with a flag record (`ReadyIn`).
- Reason text, i18n wires and the `Session` / `Map` reads are the host's. Reasons are the `Ready` enum. A fallback reason is `Pick.fallback` plus the index of the lead row (`Pick.lead`, 0 when no fallback).
- `spread_role_targets` returns `Vec<Idx>`, one row index per delegate, not `Vec<usize>` (no `Vec<usize>` entry on rs/llvm: LG-USIZE-G1 / LMAPLA-G1).
- `parse_delegate_target` takes the object already split into per-key entries (`TEntry` key enum, value state, text), because JS key order and "not text" values are host facts. UTF-16 length (`> 200`) is counted from UTF-8 once (`units_over`); `trim()` is the JS whitespace set (`trim_*` copied from [appsettings](../appsettings/)).
- Engine is non-optional in `Slot` and `Matcher` (LMAPSC-G1). No `Option<usize>` anywhere (LMAPQN-G1): `found` plus `usize`.
- `DEFAULT_ACCOUNT` (`role-policy-resolve.ts:137`) is the constant cited by [aitgtin](../aitgtin/) (README line 28, there at line 158 of its newer pin). `within_key` is the `allowSame = true` copy of [pathcmp](../pathcmp/) `form.pruv`.
- Hand Rust walks bytes as `u8` / `usize` and never widens them to `i64`.

Entries: `containing_project`, `target_account_id`, `target_readiness`, `select_role_target`, `spread_role_targets`, `mode_default_role`, `parse_delegate_target`, `parse_delegate_folder`, `target_matches`, `target_allowed`. `resolveDelegationTarget` (340-427) is not ported.

The oracle is Lair's own code: Node checks the SHA-256 of the exact line ranges of `role-policy-resolve.ts` (20-29, 43-48, 94-108, 137, 143-150, 153-183, 186-192, 199-236, 239-241, 247-258, 261-263, 265-293, 296-303, 306-316) and `path-compare.ts` 98-102, then runs them. Host stubs supply engine workers, account info, limit flags and `within`.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`) or `--lair-copy DIR` holding the two files under `src/backend/` at the pinned commit.

```sh
python3 bench/l3/roletarget/run.py --only cases --seed 1 --random 20000
python3 bench/l3/roletarget/run.py --only mutants
python3 bench/l3/roletarget/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, input construction included, with the ratio to hand Rust.
