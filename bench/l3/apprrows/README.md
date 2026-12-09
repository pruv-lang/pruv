# apprrows: the auto-approvals that show no tool row

Port of Lair `src/logic/approval-rows.ts` (whole file, 39 lines: `TOOL_KINDS`, `approvalRowIndex`,
`approvalShownInRow`, `unlistedAutoApprovals`) at Lair commit **dc75b4738**, in Rust shape (enums, records in `Vec`,
`usize` positions, borrowed-key tables). `bench/l3/approvalrow` is the older column port of the same text.

## Entries

| Pruv / hand | Lair | result |
|---|---|---|
| `unlisted_auto_approvals(activity, approvals)` | `unlistedAutoApprovals` | positions of the kept approvals, in order |
| `approvals_shown_in_rows(activity, approvals)` | `approvalRowIndex` once + `approvalShownInRow` per approval | one flag per approval |
| `is_tool_kind(kind)` | `TOOL_KINDS.has` | bool |

Design lines (not behaviour differences):

- The host passes empty `Vec`s for a missing `activity` / `approvals`.
- Lair compares approval objects by identity. Approvals come from JSON, so each element is its own object: identity is
  the position.
- `Appr.item_id` is a `String`, empty when Lair has no `itemId`. Lair only tests it for truthiness, so absent and `''`
  are the same input. `Option<String>` is refused as a borrowed-table key from a `match` binding (`type/borrow_escape`).
- The two tables are built inline in each entry on both sides: Pruv refuses a record with table fields and a helper
  that returns a borrowed set over a `Vec` of records.

Known differences: none.

## Contracts

`is_tool_kind` is pinned exactly. `unlisted_auto_approvals` returns strictly increasing positions inside `approvals`,
and keeps a final accepted auto-approval that has no item id. `approvals_shown_in_rows` returns one flag per approval,
false for every approval without an item id. Table membership itself is not in a contract; the Node judge covers it.

## Run

```
python3 run.py [--only structure|cases|mutants|perf] [--random N] [--seed N] [--rounds N] [--lair-copy DIR]
```

Without `--lair-copy` the judge reads the source with `git -C $LAIR_REPO show dc75b4738:src/logic/approval-rows.ts`
(`LAIR_REPO` defaults to `~/Projects/lair`). `PRUVC_RS` selects the compiler.

## Results (2026-12-10)

- cases (Mac): 3396 (396 fixed: all kinds and statuses, empty lists, U+0000-U+001F and `"` `\` U+2028 U+2029 astral
  characters in ids, duplicate activity ids, repeated item ids), 0 unexplained differences on rs/rust and rs/llvm.
- mutants (Mac): 6/6 killed (2 by proof, 4 by the judge).
- perf smoke (PC Linux, 9 alternating rounds, medians; smoke only), Pruv / hand:

| cell | rs/rust | rs/llvm | memory |
|---|---|---|---|
| unlisted S (20 / 4 / no candidate) | 1.540 | 4.693 | rs/llvm 1 alloc (160 B) per call, hand 0 |
| unlisted M (200 / 40 / 10) | 1.005 | 0.442 | rs/llvm peak 33328 B, hand 6560 B |
| unlisted L (5000 / 1000 / 250) | 1.009 | 2.444 | rs/llvm peak 532528 B, hand 108080 B |
| shown M | 0.998 | 0.449 | rs/llvm peak 33328 B, hand 6560 B |

rs/rust allocations and peak heap equal hand in every cell. Causes: rs/rust S is the entry's string length scan (0.875x
without it); rs/llvm S is the entry building a view of `approvals`; rs/llvm L is glibc returning and re-faulting the
heap on every call because the tables are larger (1.034x when the heap is kept).
