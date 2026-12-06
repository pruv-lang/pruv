# sessmove (LMAP-OV): the pure parts of Lair session moves

Port of Lair commit **ebf521df** `src/backend/session-moves.ts`. The host maps session ids to indexes in `Map`
insertion order (parent = index of the parent session or -1; temporary = 0 for a normal session, anything else
for a temporary one).

| function | behaviour | Lair source |
|---|---|---|
| `descendants` | Breadth-first walk from the root. Normal children are queued in session-list order, a session already queued is skipped, temporary children (and what is reachable only through them) are skipped. | `session-moves.ts` l15-28; the one-line `childrenOf` filter (`sub-sessions.ts` l337-339) is inlined as the parent / temporary params |
| `move_verdict` | 0 set, 1 target missing (error), 2 clear. A null id clears without looking the target up. | `session-moves.ts` l41-44, l47-50 |
| `applied_prefix` | Number of targets applied before a failing save: all of them when `fail_at` is negative or >= n, else `fail_at`. | `session-moves.ts` l30-39 |

Not ported (host): `Session` objects and spreads, `saveHead` / `changed` / `hasFolder` / `hasProject`, `WireError`
texts, `delete target.folderId`.

Hand Rust walks positions as `usize` and never widens bytes to `i64` (LMAPHE-S1). This module has no byte input:
the walk indexes the session arrays with `usize`, and only the session indexes exchanged with the host are `i64`.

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
python3 bench/l3/sessmove/run.py --lair-copy DIR
python3 bench/l3/sessmove/run.py --only cases --seed 1 --random 1000 --lair-copy DIR
python3 bench/l3/sessmove/run.py --only mutants --lair-copy DIR
python3 bench/l3/sessmove/run.py --only perf --rounds 5 --cells M,L
```

`DIR/src/backend/` holds `session-moves.ts` and `sub-sessions.ts` from `ebf521df`
(`git show ebf521df:src/backend/<file>`). Without `--lair-copy` the runner reads them with `git show` from a local
Lair checkout. `PRUVC_RS` selects the compiler.

The runner checks the Lair lines one by one and writes them to `work/lair/lair.ts`. The Node judge runs the real
Lair functions and prints the visit order, the move verdict, the number of live objects changed and the number of
notifications. Hand and Pruv results are compared with Node on both backends (`rs/rust`, `rs/llvm`); mutants must be
rejected by the verifier or caught by a result difference on `rs/rust`.

Perf smoke: chain, wide tree and cycle forests of 256 (M) and 4096 (L) sessions. The walk scans the session arrays
once per visited session, so the worst case is O(n^2). The two scalar functions are timed in a short loop.

## Proof note

`vec_push` requires `len(v) < 2^40`. The queue holds distinct indexes below n, but the solver cannot do the pigeonhole
step, so `descendants` requires `len(parent) <= 1000000` and carries the linear bound
`len(queue) <= 1 + head * 1000000` (the inner loop adds at most one entry per child scanned). The bound is a judged
range for the proof only; it does not change the code.
