# Budget card display plans

This benchmark ports 23 display decisions from Lair commit `8bd72631`.
`hand/budgetcard.rs` is the Rust reference and `root.pruv` contains the
equivalent Pruv entries and contracts. The Node judge asserts each line of
`lair-lines.ts` against the supplied pinned copy, strips TypeScript annotations,
and executes those lines with recording fakes for DOM, texts, and host calls.
The pinned snippets retain their original comments.

## Running

From the repository root, with Python 3, Node 22.13 or later, Rust, and a built
`pruvc-rs`:

```sh
python3 bench/l3/budgetcard/run.py --lair-copy bench/l3/budgetcard/_lair
```

The compiler defaults to `pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` or
pass `--pruvc /path/to/pruvc` to use an existing binary. The LLVM lane also
needs clang; set `PRUV_CLANG` to select it. The default run checks both lanes,
kills four mutants on the first selected lane, and runs the three performance
cells. Use `--only cases|mutants|perf`, `--backend rust|llvm|both`,
`--hand-only`, `--seed`, `--random`, or `--rounds` to select a smaller run.
Build outputs and generated cases stay in this benchmark's `work/`.

## Entry encodings

| Decision | Encoding |
| --- | --- |
| Counters and limits | Time, delegations, commands, reviews, checks are codes 0–4 in order. Reason -1 means absent. `Limits` is a flat five-field record in that order. Missing unit uses (120, 24, 3, 2, 1). |
| Extensions | Size indices 0–4 map to 1, 2, 4, 8, -1; -1 means unlimited. Each plan item contains the size value, lead counter (-1 when absent), and lead value (0 when absent). |
| Work card | Verification codes are 0 planned, 1 done, 2 skipped; `verify_state_code` takes the code and returns 0 for any other value. Chosen collapse codes are -1 unset, 0 expanded, 1 collapsed. Detail levels 0–2 are simple, full, other. Sections follow incomplete, collapsed, body, done, verify, targets, note, conflicts. |
| Visibility and render | States 0–2 are open, halted, closed. Visible part codes 0–3 are hidden, bar, bar + card, card. Render returns clear, usage, bar, card. Redraw codes 0–2 are skip, remember object, redraw. |
| Navigation and fold keys | Indices are zero-based; -1 denotes absence or fallback to the current session. Fold keys are unique and in insertion order. The toggle result reports the original index, new flag, and original eviction index. Action codes 0–2 are none, jump, reveal and jump. |
| Bar and menu | Bar field order is full usage, title, stopped link, after line, after value, overrun, actions, buttons disabled, blocked title. Menu groups 1–4 are extend, end, expand card, collapse card. An empty plan corresponds to a null menu. |

The harness writes comma-separated scalar results in field order. Inputs carry
booleans as 0/1, variable lists with their length, limit records as five integers,
and UTF-8 strings as hex tokens prefixed with `x`.
Contracts cover judged limits and units from 0 to 1,000,000, extension
multipliers from 0 to 8, and last cursors from -1 to 1,000,000. List inputs
are borrowed and parallel arrays must have equal lengths.

## Scope and proof notes

- An empty `owner_pick` target always falls back. Lair can match an explicit
  empty delegation ID; the judge executes that branch, counts those differences,
  and compares the ports against the specified -1.
- In `renderBudgetBar`, line 376 is unreachable after the early return at
  line 370 with stable inputs. The port uses one visibility result.
- Lair's option presence, text, callbacks, and UI objects are host concerns.
  A detail-gate fixture with a card always has a budget, as in Lair. Card-section
  cases also exercise independent plan flags using a fake card read where needed.
- Both verified backends accept all entry contracts. The ports keep UTF-8
  strings and borrowed lists. The direct borrowed-element calls in the Pruv
  string scans use the form described by `LG-14` and `LMAPFA-G1` in
  `work/lgapplan/GAPS.md`; no temporary borrowed-element local is needed.
  These contracts use string comparisons in ensures and invariants, so the
  open runtime-requires and predicate issues `LGCF-F2` and `LGCF-F3` are
  outside this benchmark's proof surface.
- The performance smoke alternates lanes by round, compares checksums, and
  prints median ns/call and the Pruv/hand ratio. It covers visible parts, a 200-key toggle
  with hits and misses, and menu group construction.
