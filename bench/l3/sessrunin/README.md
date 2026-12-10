# sessrunin: session-run input readers

The input-shape checks of Lair's session-run readers at commit `dc75b4738`, in hand Rust (`hand/sessrunin.rs`) and
Pruv (`root.pruv`) with the same types and functions in the same order. The judge runs the real Valibot over the
pinned Lair lines and compares every case.

Pinned ranges (path, lines, sha256 in `run.py`'s `RANGES`): `src/backend/requests/common.ts` 71,
`src/shared/contracts.ts` 135, `src/shared/schedule-lists.ts` 27 and 35, `src/shared/session-run.ts` 7,
`src/backend/accounts.ts` 10 and 13, `src/backend/inputs/common.ts` 28, 33, 39, 42, 89-91, 94, 96, 105,
`src/backend/inputs/session-run.ts` 17, 19-89, 91-195. The Valibot module is pinned by hash in `judge.mjs`.

## Shapes

- Picklists are enums (`RequestMode`, `Decision`, `Scope`, `BudgetSize`, `Signal`, `ByFrom`). A field that may be
  absent or have the wrong JSON type is an enum too (`TextField`, `IdField`, `AccountField`, `BudgetField`,
  `RevisionField`, `Flag`, `BoolField`, `ListShape`, `AnswersShape`, `ContentField`). The words of a picklist are
  parsed in `root.pruv` (`mode_of`, `decision_of`, `scope_of`, `signal_of`, `by_from_of`, `budget_of`).
- Lists are `Vec<String>`, `Vec<Document>` and `Vec<AnswerLen>`; a missing text is `Option<String>`.
- Verdicts are `bool`; `restart_session` returns `RestartRead` (`TooMany` comes before any other rejection);
  `request_ids` returns the first-occurrence positions as `Option<Vec<usize>>`.

## Files

- `root.pruv`, `hand/sessrunin.rs`: the two implementations.
- `harness.rs`: wire parsing, case replies, perf cells with allocation count and peak heap. Packets exist only here.
- `judge.mjs`: cuts the oracle lines from the Lair copy, generates the cases, runs a lane and compares.
- `run.py`: structure check, cases, mutants, perf smoke and max RSS.

## Run

```sh
python3 bench/l3/sessrunin/run.py                    # everything
python3 bench/l3/sessrunin/run.py --only structure   # or cases, mutants, perf
python3 bench/l3/sessrunin/run.py --only cases --hand-only
```

The pinned sources are read with `git -C $LAIR_REPO show dc75b4738:<path>` (default `~/Projects/lair`), and Valibot
from that checkout's `node_modules`. Where that checkout is not usable, stage a copy with
`work/gapfix14c7/prep_lair_copy.py bench/l3/sessrunin` and pass `--lair-copy DIR`. `SESSRUNIN_NODE` selects a Node
with `stripTypeScriptTypes`.

## Host responsibilities and known differences

The host maps reader kind strings to functions, builds the output objects, and handles retry-save and
list-prepared-all. It classifies each field by JSON type into the field enums, including: a safe non-negative
integer for `draftRevision`; an integer or a string for `budgetSize`; the literal `true` / `'session'` / `'agent'`
for the flags; POSIX absoluteness per document (a non-string document is sent as not absolute); the key and value
lengths of `answers` (a value that is not a string makes the whole field the wrong shape); and the key count and
serialized length of `content`.

Sparse array holes are encoded by the host: ID arrays use one unused UUID for every hole, so only one hole can pass
attachment uniqueness and the first hole survives request ID deduplication. Document holes use an absolute
stand-in. Lone surrogates become the replacement character, which keeps the UTF-16 length and these checks' answer.

JSON serialization of `content` can throw for non-wire values (cycles, BigInt, custom `toJSON`). The length-based
shape has no exception channel; the judge counts these four as known differences.

## Contract coverage

- Exact: ID, account ID, topic, 64-hex, optional ID, revision, content, answers, the word parsers, and the verdicts
  of session, session pair, repeat turn, compact, request receipt, continue with account, terminal signal and send
  cancel.
- Request IDs: acceptance and a nonempty bounded result. First-occurrence order is checked by the judge.
- Attachment IDs: empty is accepted, more than 16 is rejected. Item validity and uniqueness are checked by the judge.
- Send, prepare send, respond approval, restart session and settings topic start: partial contracts (the plain
  accepted request, the prepared-ID mismatch, the raise-to-full conflicts, `TooMany`).
- Gaps: `utf16_fits` states only the byte-length and ASCII cases, and the JS whitespace set is covered by the judge
  (LMAPKF-C1, LGCF-E1). Contracts spell byte ranges on `i64` (`id_code`, `hex_code`) because `u8()` on bytes of a
  `String` payload is outside the contract domain (LMAPABD-L1).

## Results (2026-12-11, base main 18b3f8bd)

- Structure vs hand: 0 differences (19 types, 67 functions).
- Cases (Mac): 2211 (1631 generated and earlier boundary cases + 580 fixed) on hand, rs/rust and rs/llvm, 0
  unexplained, 4 known.
- Mutants: 11 / 11 killed (8 by the verifier, 3 by cases).
- Perf smoke (PC Linux, 9 alternating rounds, median time Pruv / hand):

| cell | rs/rust | rs/llvm | memory |
| --- | --- | --- | --- |
| text_fits L | 0.93 | 0.83 | no allocations |
| attachment_ids_ok M | 1.03 | 0.60 | peak llvm 5.15x |
| attachment_ids_ok L | 0.95 | 0.57 | peak llvm 4.53x |
| request_ids L | 1.16 | 0.72 | peak llvm 4.80x |
| terminal_signal tiny | 1.20 | 0.87 | no allocations |
| restart M | 1.00 | 1.19 | no allocations |
| respond_approval tiny | 0.98 | 0.92 | no allocations |

  rs/rust allocations and peak heap equal the hand. rs/llvm peak heap on the three set cells comes from the runtime
  string set layout. Max RSS 1.00x in every cell. Rows: LMAPABE-P1..P7.
