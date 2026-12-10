# sessmove (LMAP-OV): the pure parts of Lair session moves

Port of Lair commit **dc75b4738** `src/backend/session-moves.ts` (and `childrenOf` from
`src/backend/sub-sessions.ts`). The host hands over the sessions in `Map` insertion order as
`Node { parent: Option<usize>, temporary: bool }`; a parent that is not in the list is any index past the end.

| function | behaviour | Lair source |
|---|---|---|
| `descendants(Vec<Node>, usize) -> Vec<usize>` | Breadth-first walk from the root. Normal children are queued in session-list order, a session already queued is skipped, temporary children (and what is reachable only through them) are skipped. | `session-moves.ts` l15-28; the `childrenOf` filter (`sub-sessions.ts` l341-343) is the parent / temporary fields |
| `move_verdict(bool, bool) -> MoveVerdict` | `Apply`, `Missing` (error) or `Clear`. A null id clears without looking the target up. | `session-moves.ts` l41-44, l47-50 |
| `applied_prefix(usize, Option<usize>) -> usize` | Number of targets applied before a failing save: all of them when no save fails (`None`, or an index past the end), else that index. | `session-moves.ts` l31-39 |

Not ported (host): `Session` objects and spreads, `saveHead` / `changed` / `hasFolder` / `hasProject`, `WireError`
texts, `delete target.folderId`.

## Behaviour classification

- Intent: temporary children, and sessions reachable only through them, are skipped. A temporary root is still the
  first result and its normal children are walked. Self references and parent cycles queue each id once.
- Intent: the host saves a copy first and changes the live object only after the save succeeds. A failing save stops
  the loop and `changed()` fires once in `finally`. A missing target errors before anything is applied, so there is
  no notification then.
- Accident: order within one depth follows the session `Map` insertion order. The port keeps it.
- Bug: none found.

## How to run

Needs Node 22.18+ (native type stripping), Rust, the Pruv Rust compiler and LLVM tools.

```sh
python3 bench/l3/sessmove/run.py                               # structure, cases, mutants, perf
python3 bench/l3/sessmove/run.py --only structure
python3 bench/l3/sessmove/run.py --only cases --seed 1 --random 1000
python3 bench/l3/sessmove/run.py --only mutants [--no-verify]
python3 bench/l3/sessmove/run.py --only perf --rounds 9 --cells M,L
```

The Lair sources are read with `git show` from `LAIR_REPO` (default `~/Projects/lair`). A machine without that
repository passes `--lair-copy DIR` (`DIR/src/backend/` holds the two files at the pin;
`work/gapfix14c7/prep_lair_copy.py bench/l3/sessmove` makes one). `PRUVC_RS` selects the compiler.

The runner cuts the judged lines by number, checks each range against its sha256 (no Lair text is stored here) and
writes them to `work/lair/lair.ts`. The Node judge runs the real Lair functions and prints the visit order, the move
verdict, the number of live objects changed and the number of notifications. Hand and Pruv results are compared with
Node on both backends (`rs/rust`, `rs/llvm`); mutants must be rejected by the verifier or caught by a result
difference on `rs/rust`. `--only structure` compares fns, types and each fn's loop / if / match / `==` / push counts.

Spelling difference from the hand (not structure): the hand takes `&[Node]` where the bindings take `&Vec<Node>`.

Perf smoke: chain, wide tree and cycle forests of 256 (M) and 4096 (L) sessions. The walk scans the session list
once per visited session, so the worst case is O(n^2). The two scalar functions are timed in a short loop.

## Proof note

`vec_push` requires `len(v) < 2^40`. The queue holds distinct indexes below n, but the solver cannot do the pigeonhole
step, so `descendants` requires `len(nodes) <= 1000000` and carries the linear bound
`len(queue) <= 1 + head * 1000000` (the inner loop adds at most one entry per child scanned). The bound is a judged
range for the proof only; it does not change the code.

## Results 2026-12-11 (main eec04644)

- Cases: 1459 generated (seed 1, 1000 random) + 98 fixed, 0 unexplained differences on hand, rs/rust and rs/llvm
  (Mac).
- Mutants: 7. With the verifier 5 are rejected and 2 are killed by cases (`temporary`, `none-is-root-child`); with
  `--no-verify` all 7 are killed by cases.
- Structure diff vs hand: 0 (3 fns, 2 types).

Perf smoke (PC Linux, main eec04644, 9 rounds; Pruv / hand, ns per call, allocations per round, peak heap bytes,
max RSS KB). `descendants` allocates exactly as the hand does on rs/rust (an earlier push-loop `seen` list made 832
vs 512 on M, replaced by `[bool]` from `alloc`). Every cell over 1.0x has a GAPS row (LMAPACC-P*).

| backend | cell | Pruv ns | hand ns | time | allocs | peak heap | max RSS |
|---|---|---|---|---|---|---|---|
| rs/rust | chain M | 29908.59 | 24653.38 | 1.213 | 512/512 | 3328/3328 | 10932/10940 |
| rs/rust | wide M | 28391.30 | 24001.77 | 1.183 | 512/512 | 3328/3328 | 10944/10944 |
| rs/rust | cycle M | 30161.06 | 24361.91 | 1.238 | 512/512 | 3328/3328 | 10948/10948 |
| rs/rust | tiny M | 1.52 | 1.52 | 1.000 | 0/0 | 0/0 | 10948/10948 |
| rs/rust | chain L | 6358244.00 | 5519070.25 | 1.152 | 48/48 | 53248/53248 | 10948/10948 |
| rs/rust | wide L | 5946106.50 | 5819805.75 | 1.022 | 48/48 | 53248/53248 | 10948/10948 |
| rs/rust | cycle L | 6342346.50 | 5538286.75 | 1.145 | 48/48 | 53248/53248 | 10948/10948 |
| rs/rust | tiny L | 1.56 | 1.53 | 1.021 | 0/0 | 0/0 | 10948/10948 |
| rs/llvm | chain M | 33899.47 | 31040.03 | 1.092 | 448/512 | 3072/3328 | 10972/10972 |
| rs/llvm | wide M | 30827.05 | 30194.36 | 1.021 | 448/512 | 3072/3328 | 10976/10976 |
| rs/llvm | cycle M | 34254.39 | 31011.38 | 1.105 | 448/512 | 3072/3328 | 10976/10976 |
| rs/llvm | tiny M | 1.54 | 1.67 | 0.921 | 0/0 | 0/0 | 10976/10976 |
| rs/llvm | chain L | 7359289.50 | 7327202.50 | 1.004 | 48/48 | 53248/53248 | 10976/10976 |
| rs/llvm | wide L | 7314416.25 | 7274893.25 | 1.005 | 48/48 | 53248/53248 | 10976/10976 |
| rs/llvm | cycle L | 7349523.00 | 7293124.50 | 1.008 | 48/48 | 53248/53248 | 10976/10976 |
| rs/llvm | tiny L | 1.50 | 1.53 | 0.979 | 0/0 | 0/0 | 10976/10976 |
