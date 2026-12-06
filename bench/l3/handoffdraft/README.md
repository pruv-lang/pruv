# Local handoff draft (LMAP-MJ)

Port of the pure parts of Lair `src/backend/requests/local-handoff.ts` at Lair commit `b7af0679`: `tokensOf`, `handoffBudget`, `keptLines`, `localHandoffDraft` (pins: TEXT l10-19, tokensOf l21, handoffBudget l24-31, keptLines l33-58, localHandoffDraft l60-81).

- `root.pruv` — Pruv entries `tokens_of`, `handoff_budget`, `kept_from` (layout `[dropped, s0, e0, s1, e1, ...]`, byte offsets into the joined line text, newest-first walk), `draft_text` (lang 0 = ko, 1 = en).
- `hand/handoffdraft.rs` — hand-written Rust with the same function structure.
- `judge.mjs` — runs the real TypeScript function bodies (types stripped) from the pinned commit as the oracle. Host fakes: `RETAIN` is `/./su` (the line filter is host-side; the entries take already-filtered lines), engine/context lookups are stubbed.
- `harness.rs` — stdin case driver (text is hex UTF-8, empty is `-`).
- `run.py` — structure comparison (hand vs Pruv), case comparison on hand, rs/rust, rs/llvm, 6 hand mutants, and the smoke perf cells.

Token estimate: UTF-16 units are counted over UTF-8 bytes (lead byte <128 or >=192 -> 1, >=240 -> 2, continuation -> 0); tokens = ceil(units / 2). A line is dropped when units > 500 or used + tokens > budget.

## Run

From the repository root (`--lair-copy` is a directory holding `src/backend/requests/local-handoff.ts`; without it the pinned commit is read with `git show` from `LAIR_REPO` or `~/Projects/lair`):

```sh
python3 bench/l3/handoffdraft/run.py --lair-copy <lair-copy>
python3 bench/l3/handoffdraft/run.py --only perf --rounds 4 --lair-copy <lair-copy>
```

On the PC Linux cell: `bash work/gate/linuxrun.sh -C "$PWD" -- '<cmd above>'`.
Default cases: 42 edge cases (500/501 unit boundary, zero and exact budgets, multilingual, duplicates, newest-first priority, attachments, plural of dropped note, max input) plus 100 seeded random cases.
