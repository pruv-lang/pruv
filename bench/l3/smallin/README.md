# smallin

This benchmark ports the readers of 14 request kinds in seven Lair input files
(session-parent, command-allows, attachment-clips, cli, settings-compare, budget,
session-approval) from Lair commit `dc75b4738`. `hand/smallin.rs` and
`root.pruv` use the same types, functions, parameters and branches in the same
order (`run.py --only structure` checks this). The identifier and UTF-16
helpers follow [viewinput](../viewinput/).

## Shape

- A request kind is an enum picked from the raw string inside the module:
  `parent_kind_of` (`ParentKind`), `allow_kind_of` (`AllowKind`), `clip_kind_of`
  (`ClipKind`), `settings_kind_of` (`SettingsKind`). Readers take
  `Option<..Kind>`; `None` fails with `Kind`. cli, budget and approval have one
  request each and take no kind.
- Each reader returns `Result<(), ..Fail>` with the first failure of its schema:
  `ParentFail`, `AllowFail`, `ClipFail`, `CliFail`, `SettingsFail`,
  `BudgetFail`, `ApprovalFail`.
- Fields: `NumberField { Absent, Number(value, integer), Other }` for offset and
  limit (NaN and non-numbers are `Other`), `included: Option<bool>`,
  `confirmed: bool`, the raw budget choice string (`""` for a non-string) read by
  `choice_of`, `SizeField { Absent, Size(BudgetSize), Other }`,
  `ApprovalField { Null, Text(value), Other }` (absent is `Other`) read by
  `approval_of`, and `Vec<ChangeEntry { shape, key: Option<String>, has_value }>`
  for the settings changes. The contents of a present value are not restricted.
- The host tells objects, arrays, types and field presence apart and builds the
  returned object. As in the Valibot object check, an array is also an object
  candidate. A non-string id is passed as `""`. An integer outside the i64 range
  is passed as a same-signed value beyond the checked boundary.
- Lengths and positions are `usize` in hand Rust. Pruv indexes `str` and `Vec`
  with `i64`, so its limit functions return `i64`.

The numbered packet and verdict exist only in `harness.rs` and `judge.mjs`.

## Oracle

`judge.mjs` cuts 17 ranges (97 lines) from 13 Lair files, erases the types and
runs them with a small Valibot stand-in. `run.py` checks the sha256 of each range
first (`RANGES`). If `SMALLIN_VALIBOT` is set to the absolute path of a Valibot
ESM file, acceptance is also compared against the real Valibot.

Limit sources under `src/`: CLI 200 (`shared/cli-door.ts:108`), 64 changes and
100 UTF-16 units per key (`backend/inputs/settings-compare.ts`), offset 2⁵³−1
(`Number.isSafeInteger`, `backend/inputs/command-allows.ts`), sizes
(`shared/schedule-lists.ts:35`, re-exported by `shared/request-budget.ts:2,5`),
approval (`shared/core-types.ts:2`, `backend/inputs/common.ts:99`), ids
(`backend/requests/common.ts:71`).

## Run

From the repository root with Node, Rust, Clang for LLVM and a built `pruvc`
(set `PRUVC_RS` when needed).

```sh
python3 bench/l3/smallin/run.py                        # structure, cases, perf, mutants
python3 bench/l3/smallin/run.py --only structure
python3 bench/l3/smallin/run.py --only cases           # add --hand-only for rustc + Node only
python3 bench/l3/smallin/run.py --only mutants
python3 bench/l3/smallin/run.py --only perf --rounds 11
```

The sources are read with `git show` at `dc75b4738` from `LAIR_REPO` (default
`~/Projects/lair`); `--prepare-lair <new dir>` writes them out for another
machine. On a machine without a usable Lair repository, extract them first with
`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/smallin` and pass
`--lair-copy bench/l3/smallin/gapfix14c7_lair`.

## Results

2026-12-11, main `8d7f3073` plus this re-port.

- Cases: 1743 (999 fixed), 0 differences for hand and Pruv on rs/rust and rs/llvm (Mac).
- Structure: 19 types, 23 fns, 0 differences.
- Mutants: 11/11 rejected by the verifier or killed by the cases.

Performance smoke, PC Linux, 11 alternating rounds, median Pruv/hand (min-max).
rs/rust allocated nothing in either lane and max RSS was equal.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs (Pruv/hand) | rs/llvm peak heap B | rs/llvm max RSS KB |
|---|---|---|---|---|---|
| `settings-M` | 1.015 (0.911-1.099) | 1.029 (1.012-1.040) | 0/0 | 0/0 | 11648/11648 |
| `settings-L` | 0.974 (0.963-0.982) | 0.997 (0.930-1.030) | 0/0 | 0/0 | 11648/11648 |
| `cli tiny` | 0.946 (0.934-0.962) | 1.056 (1.044-1.072) | 0/0 | 0/0 | 11648/11648 |
| `budget tiny` | 0.985 (0.968-1.007) | 1.014 (0.922-1.030) | 0/0 | 0/0 | 11648/11648 |
| `parent tiny` | 0.931 (0.917-1.104) | 1.201 (1.037-1.231) | 0/0 | 0/0 | 11648/11648 |

Over 1.0x cells are recorded in GAPS LMAPABG-P1..P5; the largest is `parent` tiny on rs/llvm.
