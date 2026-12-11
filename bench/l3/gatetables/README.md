# LMAP-CH / LMAP-XX: remote gate tables

Port of the remote gate tables in Lair (commit `dc75b4738`):

| Lair source | Port (`root.pruv`, same items in `hand/gatetables.rs`) |
|---|---|
| `src/shared/remote-channels.ts:6` `REMOTE_APP_COMMAND_REPLY` | `remote_app_command_reply()` |
| `REMOTE_REQUEST_CHANNELS` (:9-49, 39 names) | `remote_request_channels() -> Vec<String>`, `is_remote_request_channel(name)` (= `includes`) |
| `DOOR_ACTIONS` (:54-62, 7 names) | `door_actions() -> Vec<String>`, `is_door_action(name)` (= `includes`) |
| `src/shared/host-admin.ts:3-28` `HOST_ADMIN_ACTIONS` (22 keys) | `host_admin_level(action) -> Option<AdminLevel>`: `None` not an own key, else `View` / `Change` |

Constants are fns (see "Shape"). Each table is one fixed `[str; N]` local and the lookups
compare the name against the entries directly in one loop (STRCOPY-F1): no HashSet / HashMap, no per-element text fn.
`host_admin_level` returns `None` for inherited Object keys (`toString`, `__proto__`, `constructor`, `hasOwnProperty`,
...), as the callers use `hasOwnProperty` / `Object.hasOwn` (`src/host/request-gate.ts:203`,
`src/host/remote-channels/host-admin.ts:64`, `src/desktop/guest-mode.ts:1214`).

Not ported: the other changes of `request-gate.ts` since the earlier pin (the two theme channels in
`REMOTE_CHANNEL_GROUPS`, the full-permission kind list) are host gate tables / host refusals. `OidcSetInput`
(`host-admin.ts:31-38`) is a type only.

## Shape

Structure diff against the hand Rust: 0 (6 fns, 1 type).

| item | hand | Pruv | difference |
|---|---|---|---|
| level | `enum AdminLevel { View, Change }`, `Option<AdminLevel>` | same | 0 |
| level tables | `views: [&str; 5]` loop, then `changes: [&str; 17]` loop | `[str; 5]` / `[str; 17]`, same loops | 0 |
| list lookups | one `[&str; N]` local, one `while` with a `usize` index | same | 0 |
| lists | `-> Vec<String>`, reserved, one push per entry | same, `ensures len(result) == N` | 0 |

Language-forced shapes, taken by both hand and Pruv:

- Plain Rust would export the lists as `pub const REMOTE_REQUEST_CHANNELS: [&str; N]`. Pruv refuses a `pub const` of
  `str` / `[str; N]` (GAPS P7-4 / LMAPAL-G2), so the lists are fns returning owned strings.
- A fixed array of a unit enum (`[AdminLevel; 22]`) is refused (GAPS LMAPPLAN136-G1), so there is one key table per level.

Contracts: the reply length and both list lengths. The level range needs no contract (the enum is the range). Table
membership is not stated in a contract (`string_eq` is not usable in contracts, LMAPBZ-C1); the judge covers it.

## Pieces the judge runs

`run.py` builds `work/lair/` from the Lair checkout (`$LAIR_REPO`, or `--lair-copy DIR`) and asserts each piece:

- `remote-channels.ts`: `src/shared/remote-channels.ts` whole (64 lines, sha256
  `0cee26a236ac97f1dfc63307ff09ccf9a02b141034cda99ae74444f282a146b2`)
- `host-admin.ts`: `src/shared/host-admin.ts` whole (39 lines, sha256
  `559942c883d367353fc101f016f1404c595fef0251cc7661f6decc653351c067`)
- `gate.ts`: from `src/host/request-gate.ts`, each line asserted by number and sha256: line 18 (the import of
  `host-admin.ts`, `c5e4583046a91094ac75c75c252b996b59221e43c31ecc71d6ef9675b6c0884e`; its path is edited to the copy),
  line 98 (`kindOfAction`, `bb4d70a2fb793765799d31a9481176fcb2d8b8291d9d5bf0eae177254ddbb6b6`) and line 203 (the
  `remote:host-admin` entry, `f02da602974b11e3f42082a84d0e7882359178525cb148107a5cf39c64a5357b`) inside a one-entry
  table

`judge.mjs` answers each case from those files (`includes` for the lists; `hasOwnProperty` and `Object.hasOwn` must
agree, the gate line must say `view` exactly for a view action, and the port's two key tables must be exactly the own
keys of `HOST_ADMIN_ACTIONS` with their levels).

## Run

```
python3 bench/l3/gatetables/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 bench/l3/gatetables/run.py --only cases    # or mutants / perf
python3 bench/l3/gatetables/run.py --lair-copy DIR # DIR holds src/shared/remote-channels.ts, src/shared/host-admin.ts,
                                                   # src/host/request-gate.ts at dc75b4738 (lanes without the Lair repo)
```

Cases: every table entry against all three lookups, one-byte-off near misses (changed, dropped, added), prefix-only,
case changes, trailing space / NUL, empty, inherited Object keys, cross-table names, and `--random` (default 4000)
random names. Fixed cases: every table name with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF
appended and prepended, those characters alone, the empty name, and near misses of the two theme channels added at
this pin (a lone surrogate cannot be a Rust `str`: host side); every table entry as is, with one byte added,
dropped or case-changed, `constructor` / `toString` / `__proto__`, and the first and last entry of each list. Perf cells: `is_remote_request_channel` and `host_admin_level` over M = 100 names (1000 passes a round)
and L = 100,000 names, hand and Pruv timed in alternating rounds. Node 22.6+ (type stripping) runs the judge.


## Results (LMAP-ADP, 2026-12-11)

Structure diff against the hand Rust: 0. Cases (Mac): 32933 (16899 fixed, 16034 generated), 0 differences on rs/rust
and rs/llvm. Mutants (Mac): 15 of 15 killed or rejected.

## Perf smoke (PC Linux, 9 alternating rounds)

`run.py --only perf --rounds 9`, one run; ratio = Pruv / hand. No lane allocates in a timed round and peak heap is
equal in every cell; max RSS is that of a process running one lane alone.

| back end | cell | time | max RSS |
|---|---|---|---|
| rs/rust | chan M | 1.016 | 1.000 |
| rs/rust | admin M | 0.539 | 1.000 |
| rs/rust | chan L | 0.974 | 1.000 |
| rs/rust | admin L | 0.910 | 1.000 |
| rs/llvm | chan M | 0.952 | 0.923 |
| rs/llvm | admin M | 1.633 | 1.000 |
| rs/llvm | chan L | 0.992 | 1.000 |
| rs/llvm | admin L | 1.098 | 1.000 |

`admin M` on rs/llvm: rustc folds the string compares over both key tables into one length jump table with constant
operands; the LLVM back end keeps one compare-chain length dispatch per loop and loads the literal bytes from memory.
