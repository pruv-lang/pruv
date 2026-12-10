# LMAP-GB action settings (re-ported by LMAP-YJ)

This benchmark ports the task action validation and per-field merge choice from
Lair commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (pin `dc75b4738`). The
Pruv base commit is `bda64ef0`. The judge reads
`src/backend/automation/action-requests.ts` (lines 11-17 and 23-51),
`src/shared/task-actions.ts` (7-14, 18-22, 28-37) and `src/shared/schedules.ts`
(11), and checks each range by line count and sha256 prefix before running it.
No Lair source text is stored in this folder.

## Types

- `Check`: `Ok`, `CommandLength`, `CommandOneLine`, `Range(Field)`,
  `DeliverSession`, `DeliverPrefix`. The host formats the wire key from the
  variant, the field name from `Field`, and the limits from `field_min` /
  `field_max`, `command_max`, `session_max` and `value_max`.
- `Numbers` and `Chain` hold `Option<i64>`; `None` means the raw value is not a
  safe integer (the host keeps the `Number.isSafeInteger` test). The chain
  parameter is `Option<Chain>`: `None` means the property is `undefined`; a null
  chain is `Some` with all fields `None` and fails at `chain.maxDepth`.
- `Deliver` is `Absent` or `Given(Prefix)`, with `Prefix` one of `Absent`,
  `NotText`, `Text`. `session` and `prefix` are separate strings, read only under
  `Given` / `Text`. A null deliver, or a non-string session, is an empty session.
  Rust would take `Option<&str>`; Pruv refuses `Option<str>` parameters, so both
  sides use this shape.
- `Patch` is `Absent`, `Value` (including an explicit `undefined`) or `Null`
  (deletion; the host sends it for deliver and chain only). `Pick` is `Default`,
  `Stored`, `Patch` or `Removed`. The host performs the actual merge and rebuild.
- `trim_span` returns UTF-8 byte positions for the host to slice.

The full check runs command, numbers, delivery and chain in that order, and the
first failing field wins. Lengths are UTF-16 units counted over valid UTF-8; lone
surrogates are outside the host contract. KD-1 limits trimming to ASCII bytes 9
through 13 and 32; the judge compares the original Unicode trim with the ASCII
specification and reports the differences.

## Structure (hand Rust and Pruv)

Same types and the same functions in the same order: `command_max`,
`session_max`, `value_max`, four defaults, `field_min`, `field_max`, `within`,
`is_space`, `trim_start`, `trim_end`, `trim_span`, `width`, `units`,
`control_at`, `has_control`, `command_check`, `deliver_check`, `numbers_check`,
`chain_check`, `check_all`, `keep_prefix`, `merge_pick`. Structure differences: 0.
`width` is `pub` in Pruv only because a public contract cannot name a private
function. Pruv additionally declares the contract predicates `trim_bounds`,
`control_byte`, `command_length_ok`, `session_ok` and `prefix_fits`.

A contract cannot pass `Option` values to a function, so the number contracts say
`exists v in min..max + 1: field == Some(v)`. For the same reason the whole
`check_all` result is specified exactly when the chain is `None`; with a chain
present the contract only states what `Ok` implies about the other fields.

## Run

Needs Node, Rust and a built Rust Pruv compiler (`PRUVC_RS`); the LLVM lane also
needs Clang. The oracle source comes from `git show dc75b4738:<path>` in the Lair
checkout, or from `--lair-copy DIR`.

```sh
python3 run.py
python3 run.py --only cases --seed 77 --random 4000
python3 run.py --only cases --hand-only
python3 run.py --only mutants
python3 run.py --only perf --rounds 9
```

The performance smoke alternates hand Rust and Pruv each round, reports median
time ratios per back end, then runs each cell once per lane in its own process
for allocation count, peak heap and max RSS.

Status (2026-12-10): 0 failures for the handwritten Rust and Pruv on rs/rust and
rs/llvm (3208 cases at seed 1, 5208 at seed 77; 740 of them are fixed odd-input
cases), and 10 of 10 mutants are killed (8 by proof, 2 by cases). Perf is a smoke
run only; counted numbers are owed to a quiet remeasure.

## Perf smoke after the re-port (PC Linux, tree bda64ef0, 9 rounds, 2026-12-10)

Pruv / hand time. Allocations and peak heap are 0 / 0 and max RSS is equal in every cell.

| back end | command_L | check_all_M | merge_pick | numbers_M |
|---|---|---|---|---|
| rs/rust | 0.934 | 0.852 | 0.996 | 1.034 |
| rs/llvm | 1.068 | 0.929 | 1.003 | 1.135 |

## Perf before the re-port (PC Linux, REMEAS-5, K=5, 2026-12-05/06, tree a7aae6ab)

These numbers are for the old i64 shape at pin `2572645e`.

| back end | cell | ratio |
|---|---|---|
| rs/rust | command_L | 0.932 |
| rs/rust | check_all_M | 0.866 |
| rs/rust | merge_pick | 1.168 |
| rs/llvm | command_L | 1.065 |
| rs/llvm | check_all_M | 0.857 |
| rs/llvm | merge_pick | 0.921 |
