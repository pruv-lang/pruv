# LMAP-D tables: const tables and enum decisions from Lair

The table lookups and enum decisions of four Lair pieces, ported from the Lair source at commit **dc75b47387aa08588e86098859d61bbf3e1d59a4**
(`dc75b4738`, read with `git -C $LAIR_REPO show`). The shape comes from hand Rust (`hand/tables.rs`, written first). The
Pruv port (`root.pruv`) has the same structure. Node only judges the output. There are no Electron APIs and no IO.

| Lair source (dc75b4738) | Port | What it decides |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` | `engine_of` | an engine id string becomes `Engine` (10 ids, in order) |
| `src/backend/delegation/capabilities.ts` | `effective_capabilities` | the files / shell / write / web access and the command output limit for an engine and a worker mode |
| `src/backend/settings-compare/keys.ts` | `setting_key_of`, `group_of`, `parse_value`, `parse_budget` | a public settings key and its group (18 keys; `autoCompactTokens` takes 150000, 200000, 250000 or null); whether an incoming value fits the key, and its normalized value |
| `src/desktop/update/asset-keys.ts` + `verify.ts:81` | `asset_key_of`, `is_desktop_asset`, `executable_allowed` | the 6 update asset keys and which are desktop assets; the executable names a platform may replace |
| `src/desktop/remote-routes/tunnels.ts:349-364` | `after_run`, `backoff_ms` | after a tunnel run ends: stop (`failed`) or retry after `BACKOFF_MS[min(retries, 4)]` with the count raised by one |

Boundary decoding (not ported, done by the caller or the harness):
- An `unknown` settings value becomes `Value` plus a `text` argument. A number becomes `Int(n)` when it is an exact
  integer in i64 range (`-0` is 0), and `Num` otherwise.
- A budget object becomes `key_count` plus five `(items[i], ints[i])` pairs, in `BUDGET_UNIT_RANGE` order.
- `process.platform` becomes `Platform` (`Other` for anything but darwin / win32 / linux).
- `result.terminal === true` and `spec.permanent?.(code) === true` become two bools.

Not ported. Each one has a row in `work/lmapd/NOTES.md`:
- `abilityLine`: text building that goes through engineText.
- keys.ts `read` / `write` / `needs` / `savedMap` / `sameValue`: settings-object IO.
- The engine maps (`newChat.models` / `newChat.efforts`) are not walked. `parse_value` hands an object over as
  `Parsed::Object`, so the cases give these two keys non-objects and `{}` only (gap LMAPD-G2).

## Run

```
python3 bench/l3/tables/run.py --only cases     # generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/tables/run.py --only mutants   # 18 string mutants of root.pruv (rs/rust)
python3 bench/l3/tables/run.py --only perf --rounds 15 --sizes 10000,1000000   # M/L cells vs hand, memory included
```

`cases` needs:
- Node 26, because it strips the types of the .ts files and imports them;
- the Lair checkout, to read dc75b4738 with `git show`, or `--lair-copy DIR` (from
  `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/tables`; never commit it).

What the judge runs:
- `capabilities.ts`, `keys.ts` and `asset-keys.ts` run as written.
- From `tunnels.ts`, it cuts out the exact text of the retry test (line 358) and the delay expression (line 362) and
  evaluates them.
- From `verify.ts`, it cuts out the `allowed` expression (line 81).
- `run.py` checks the port's tables against the TS lists:
  - engine ids;
  - setting keys and groups;
  - asset keys;
  - the 45 tunnel codes, in type order;
  - `BACKOFF_MS`.

Outputs go to `work/` (ignored).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `same_text` | two `&str`, byte compare | one index loop | none |
| `engine_position` / `setting_key_of` / `asset_key_of` | `&str -> Option<usize / enum>`, local `[&str; N]` table (N 10, 18, 6) | one index loop over the table | none (static strings) |
| `engine_at` / `setting_key_at` / `asset_key_at` | `usize -> enum` by `match` (the last arm takes the last entry; LMAPD-G1) | none | none |
| `engine_of` | `match engine_position(name)` | through `engine_position` | none |
| `caps`, `effective_capabilities` | 5-field Copy struct with `Option<u64>`; nested `match` on `Option<Engine>` and `Mode` | none | none |
| `group_of`, `is_desktop_asset` | enum to enum / bool by `match` with or-patterns | none | none |
| `choice<N>` | `[&str; N]` by value, `Value` + `&str` in, `Parsed` out (Pruv monomorphises N = 3 and 6) | one index loop | none |
| `parse_value` | `match key`, then `match value` with guards | through `choice` / `engine_position` | none |
| `parse_budget` | `usize`, `&[i64]`, `&[bool]` in, two local `[i64; 5]` tables (`items` stays `i64`: a value can be negative, and `[usize]` arrays are refused, P3-1) | one loop over 5 | none |
| `executable_allowed` | three local `[&str; 2]` tables, `match Platform` | through `same_text` | none |
| `backoff_ms`, `after_run` | `u64` count, delay by `match` (`[u64; N]` arrays are refused, P3-1); `Step` payload enum with `u64`; wildcard guard arm | none | none |

TS allocates:
- the capabilities object per call;
- the normalized budget object;
- the `{ code, stderr }` run result.

The ports return Copy values. TS looks keys up in object maps (`SETTING_KEYS[name]`, `UPDATE_EXECUTABLE_NAMES`); the
ports scan small static tables.

## Intent / bug / accident

- Capabilities.
  - Intent: a fixed matrix per engine and mode. Engines without an arm (qwen, gemini, copilot) and unknown ids take
    the `default:` arm.
  - The ACP engines (agy, opencode, kiro, cursor) never get web, and Grok research gets web.
  - Every field matches TS. TS's `appTools` / `priorResults` / `followup` are always false, so they are not fields.
    The judge asserts that.
- Settings keys.
  - Intent: an own key of `SETTING_KEYS`. `Object.hasOwn` makes `toString` / `__proto__` / `constructor` "not a
    key", and the cases include them.
  - `parse` keeps every TS rule:
    - `-0` is accepted as 0;
    - `1.0` is an integer;
    - `NaN` / `Infinity` are not integers;
    - a number above 2^63 is outside i64, which is outside every range anyway;
    - `newChat.engine` accepts `null`.
- Budget.
  - Intent: exactly five keys, each an integer within its range.
  - Accident kept as TS does it: the key count is checked before the names, so five keys with one wrong name fail
    on the missing name.
- Assets.
  - Intent: the desktop keys are the first four. The `.deb` keys are link-only.
  - The executable names compare exactly (case-sensitive) on every platform.
- Tunnel retry.
  - Intent:
    - auth / hostkey / negotiate always stop;
    - a terminal run or a code that the spec marks permanent stops;
    - every other run retries with 2 s, 4 s, 8 s, 16 s, then 30 s.
  - `Other` is in the type (from `SshFailureCode`), but runOnce turns it into `exited` / `not-ready` before the
    decision. The port takes it like any other code.
  - Dead code: the `?? 30000` fallback, because `Math.min` keeps the index inside the table for a count of 0 or more.

## Known differences (judged by the spec, not by TS)

| Id | TS | Port | Spec judge |
|---|---|---|---|
| KD-1 | negative `retries` reads `BACKOFF_MS[-1]` = undefined, so the delay is 30000 | the count is a `u64`, so there is no negative input; the harness parses it as `u64` and `after_run` requires `retries < u64::MAX` for the `+ 1` | the count starts at 0 and only goes up (`retries = 0`, `retries += 1`), so negative counts are not generated |

No generated case needs the spec judge.

## Results (2026-12-10, PC Linux)

- Cases: 13386 (3856 of them fixed), split as E 761, C 80, S 6549, A 461, X 1485 and T 4050. rs/rust and rs/llvm
  both have 0 unexplained differences, for hand and for Pruv.
- Mutants: 18 of 18 killed. `verify` rejects the contract-covered ones, including 200000 dropped from the
  auto-compact arm. The judge catches engine list order, the `full` choice entry, the `recovery.onLimit` key text,
  the old Windows executable name and the `autoRestart` name kept in the name table (286 cases). The `run.py` table
  check also fails when `autoRestart` stays in the expected key list. String tables have no exact contract
  (LMAPA-G2), so the judge covers them.
- Perf (smoke only): 5 alternating processes x 15 rounds, median, load 7-11. The ratio is Pruv / hand. Allocations
  and peak heap are 0 / 0 in every cell, and the check sums match.

| Cell | rs/rust M (1e4) | rs/rust L (1e6) | rs/llvm M (1e4) | rs/llvm L (1e6) |
|---|---|---|---|---|
| lookup (engine / key / asset / exe by name) | 0.951 | 0.933 | 1.031 | 1.027 |
| caps (`effective_capabilities` over engines x modes) | 1.031 | 1.018 | 1.605 | 1.421 |
| parse (`parse_value`) | 0.936 | 0.912 | 1.697 | 1.527 |
| retry (`after_run` over codes x counts) | 0.933 | 1.052 | 1.884 | 1.183 |
| process max RSS | 1.000 | 1.017 | 1.000 | 1.000 |

- Every cell over 1.0x is open and has its own gap row (LMAPYI-P1 to P12).
- rs/llvm caps, parse and retry: the ABI entries are inlined, but each call still packs enum parameters into `i64`
  arrays, writes the result as a flat struct of all variant fields into an out array, and decodes it by `match`.
  This was read from the generated bindings and IR, not profiled. Same family as LMAPYE-P1 / P2.
