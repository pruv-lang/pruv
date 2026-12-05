# Send gates

Lair reference commit `16373fdf`. The judge checks each selected source line in
the supplied tree before stripping TypeScript annotations and executing it with
fixture-backed dependencies.

| Piece | Lair source | Host responsibility |
| --- | --- | --- |
| `attention_rank`, `sort_attention` | `attention-order.ts` | Concatenate items and extras, encode kinds, parse dates, guard NaN, and apply the returned indices. |
| `hidden_ok` | `screen-command-visibility.ts` | Resolve the screen and command tables, including grade fallback. Unknown commands use `(0, 0)`. |
| `participant_code` | `participant-send.ts` | Encode ID absence as empty strings, project membership inputs as strings, and option flags using the source truthiness or presence checks. Map codes 1–3 to wire errors and call `busy()` only for code 4. |
| `from_schedule` | `schedule-credit-stop.ts` | Number session/turn pairs, resolve run and budget flags, and emit recovery, AI send, and delivered delegation edges in source order. |

Sort uses bottom-up stable merge sort over indices in O(n log n) time and O(n)
space. Pruv proves output length and index bounds. The differential judge checks
adjacent order, permutation, and stability by comparing the full index list.
The graph walk uses a visited vector and an explicit stack with one link slot
per node. Its contract proves that a flagged root succeeds and that success
requires a flag somewhere in the table. Full reachability is tested against
the recursive reference.

| KD | Spec judge |
| --- | --- |
| None | Exact results from the pinned TypeScript excerpts. |

From the repository root:

```sh
python3 bench/l3/sendgates/run.py --only cases --hand-only
python3 bench/l3/sendgates/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/sendgates/run.py --only mutants --lair-copy /path/to/pinned/lair
python3 bench/l3/sendgates/run.py --only perf --rounds 3
```

Without `--lair-copy`, the four sources are read with `git show 16373fdf:<path>`
from `/Users/spica4345/Projects/lair` into a temporary tree. Hand-only uses Rust and
Node. Full runs use a prebuilt compiler (set `PRUVC_RS` if needed) with the Rust
and LLVM backends. The five mutants run on the Rust backend. Perf uses identical
inputs per lane and reports the median Pruv/hand ratio after alternating lane
order.

## Results

3,351 cases with 0 unexplained differences for hand Rust and Pruv on rs/rust and
rs/llvm; 5/5 mutants killed (three by the verifier, two by cases).

Perf is a smoke, PC Linux (median Pruv/hand; first run 3 rounds / re-run 5
rounds). It is not a counted measurement; every cell over 1.0x is owed to
REMEAS-n.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `sort_attention` L (1,000 items) | 0.87 / 0.74 | 1.04 / 1.26 |
| `from_schedule` M (10,000 nodes) | 1.07 / 1.23 | 1.20 / 1.00 |
| `participant_code` + `hidden_ok` | 1.25 / 1.34 | 4.40 / 3.77 |

Splitting the last cell (diagnostic run, 5 rounds): `participant_code` alone is
1.05x rs/rust and 5.03x / 5.34x rs/llvm; `hidden_ok` alone is 1.30x rs/rust and
1.23x / 1.25x rs/llvm. With `#[inline(never)]` on hand `participant_code` the
rs/llvm ratio is 1.09x: the cost is the entry in a separate object plus its
per-call length checks, while hand is inlined into the loop with constant
arguments (LMAPEH-P1 / LMAPEN-P1).
