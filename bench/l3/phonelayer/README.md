# Phone policy layers (LMAP-NK)

Pure decisions from Lair commit `d0be5789`, file `src/remote/phone-policy.ts` (identical to `417befa1`). The Node oracle runs the exact pinned source lines (SHA-256 asserted line by line: 16-19, 46-55, 61-68, 71-80, 83-89, 92-95, 102-146) with fakes for the valibot schemas (`v.safeParse`, `RolePolicy`, `ResolvedPolicy`), `resolvePolicy` and an async `PolicyHost`. Pass a directory holding that one file at `src/remote/phone-policy.ts` as `--lair-copy` (untracked, ignored while not running on the PC; the PC has no Lair checkout).

| Entry | Lair lines | Result |
|---|---|---|
| `layer_verdict(state, has_policy, parse_ok)` | `layerOf` 61-68 | state 0 none / 1 retired / 2 unknown / 3 invalid; 0 ok-null, 1 ok, 2 unreadable, 3 mismatch |
| `resolution_verdict(ok_flags, resolved_ok)` | `resolution` 83-89 | 0 ok, 1 unavailable (any layer not ok, or resolved value fails the wire schema) |
| `layers_for(scope, has_project)` | `policyGet` parents / all | parents mask * 8 + all mask (global 1, project 2, session 4) |
| `revision_pick(scope, g, p, s)` | `policyGet` revision | 0 none, 1 global, 2 project, 3 session |
| `edit_verdict(ok_flags, reasons, revision_code, literal_unavailable, can_change)` | `blocked` / `editable` / `reason` | reason * 2 + editable; reason of the FIRST not-ok layer in `all` order |
| `rule_field_kept(index)` | `wireResolved` 71-80 | first six rule fields kept, `delegationAccounts` (index 6) and `accountSources` dropped |

Host: async reads, `soft`, `policySet`, valibot schemas, `resolvePolicy`, object spreads building the wire result. The revision strings reach the entries as codes (`unavailable` as a flag), no `Vec<String>` entry (LMAPIZ-P1).

## Run
```sh
python3 bench/l3/phonelayer/run.py --lair-copy bench/l3/phonelayer/.lair-copy [--perf --rounds 3]
```
Seed 2026 gives 8,030 rows (L 16, Z 4000, Y 5, P 2000, E 2000, F 9; the Z / P / E rows come from 2,000 random `policyGet` scenarios). All rows match on hand and Pruv, rs/rust and rs/llvm (home PC Linux), 7/7 runtime mutants killed.
