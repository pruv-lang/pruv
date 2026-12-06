# LMAP-MY — transferchoice

This benchmark ports four pure transfer decisions from Lair `417befa1`.

| Entry | Pinned source |
| --- | --- |
| `choices_for`, `choice_ok` | `src/backend/transfer/preview.ts:17–20` orders the offered choices and lines 61–62 use the first as the default |
| `item_state` | `preview.ts:55–63`, with the state decision at line 60 |
| `card_decision` | `preview.ts:68–77` applies the size and capacity limits and updates capacity |
| `chosen_valid` | `src/backend/transfer/requests.ts:278–282` rejects duplicate request keys and checks membership with an existential item match |

The host owns preview dispatch, store access and matching, manifest reads, byte totals and
size-limit comparisons, async plans, apply and undo, and `copyTitle`. The host maps key text
to integer IDs. Validation covers the modeled choice lists. State 4 represents a card
restricted to skip. The hand implementation keeps counts and indexes as `usize`.
See [NOTES-DRAFT.md](NOTES-DRAFT.md) for the encoding and oracle coverage.

## Run

Use Python 3, Node with `stripTypeScriptTypes`, a built Rust Pruv compiler, Z3, Rust,
and Clang. Point `DIR` at the pinned source copy containing `src/backend/transfer/`.

```sh
python3 run.py --lair-copy DIR --perf --rounds 3
```

Set `PRUVC_RS` and `PRUV_CLANG` to select tools explicitly. The oracle checks a SHA-256
per executed TypeScript source line and uses fixed grids and seeded random cases.
`--seed` changes the seed and `--random` sets the case count per random group.
The runner checks the hand and Pruv lanes on rs/rust and rs/llvm, then builds
six Pruv mutants with `--no-verify` and requires runtime mismatches. Timing covers
one tiny cell per public entry and a `chosen_valid L` nested-scan cell.

Gap rows — none.
