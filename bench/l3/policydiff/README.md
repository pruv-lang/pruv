# Policy diff benchmark (LMAP-RH / LMAP-YC)

Lair commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (`dc75b4738`).
The oracle uses the pinned slices of `src/renderer/role-policy-view.ts` listed
in `source-lines.json`. The ordered role and rule tables are from
`src/shared/role-policy.ts:9, 68-69`. The engine labels are from
`src/shared/contracts.ts:472, 474`.

`hand/policydiff.rs` is the Rust baseline and `root.pruv` the checked port;
all entries, `policy_diff` included, are gated on rs/rust and rs/llvm.
`harness.rs` implements the hex-token protocol and allocation meter.
`judge.mjs` evaluates exact, line-hashed TypeScript with host fakes.
The host keeps canonical JSON strings, account labels, translation and the
context lookup.

## Structure (hand vs Pruv)

| Item | hand | Pruv |
| --- | --- | --- |
| `chat_account`, `inherited_account`, `empty_account_kind`, `engine_label`, `target_text`, `entry_text`, `policy_diff` | same order and visibility | same |
| role / rule tables | const arrays `ROLE_IDS` / `RULE_KEYS` | `role_at` / `rule_at`, one arm per index: `[E; N]` of a unit enum is refused (GAPS LMAPPLAN136-G1) |

No difference in the decision functions. LMAPRH-G1 (`Vec<RoleId>` / `Vec<RuleKey>` fields refused) is lifted:
the result compiles and verifies on both back ends.

`Vec<String>` params bind as `&Vec<String>` on rs/rust and `&[String]` on llvm (K14G2-S1); the harness passes `&v`.

## Known differences

| Row | Difference from Lair | Judged against |
| --- | --- | --- |
| KD-1 | The boundary spells an absent id as `""`, so an empty-string chat account reads as the default (Lair would return `""`). | `""` read as default |

## Run

With Node supporting `stripTypeScriptTypes`, Rust, clang and the rs compiler:

```sh
cd bench/l3/policydiff
export PRUVC_RS=/path/to/pruvc
python3 run.py                       # cases, mutants, perf (Linux with GNU /usr/bin/time)
python3 run.py --only cases
python3 run.py --stage-lair .staged  # then --lair-copy .staged on a machine without Lair
```

Pinned sources are read with `git show` from `LAIR_REPO` (default `~/Projects/lair`) unless `--lair-copy` is given.

## Perf

Smoke, PC Linux, 2026-12-10, compiler of main a6de6f3, 15 rounds, load 0.08 at start. Ratio = Pruv / hand.

| cell | rs/rust time | rs/llvm time | allocs and peak heap |
|---|---|---|---|
| target_text M | 1.017 | 0.997 | equal |
| policy_diff M | 0.980 | 2.437 | rs/rust equal; rs/llvm 7 vs 3 allocs per call, 201 vs 24 B |
| inherited_account tiny | 1.004 | 1.047 | equal |

Max RSS is at or under hand in every cell. The rs/llvm `policy_diff` cost is the result conversion: the two
`Vec<fieldless enum>` fields are built 8 bytes per element and collected again into the 1-byte Rust enums
(GAPS LMAPYC-P1). The `Vec<String>` params are passed without allocating.
