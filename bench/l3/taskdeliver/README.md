# taskdeliver (LMAP-PG)

Ports two pure functions of `src/backend/automation/deliver.ts` at Lair commit `dc75b4738` (`deliveryRequestId`, `deliveryText`). The size limit constant is on line 9. `run.py` pins the three line ranges by line number and sha256 and checks them before the Node judge runs the real source.

| Pruv entry | Lair lines | Behaviour |
| --- | --- | --- |
| `request_id_shape(hex: str) -> String` | 15–18 | Cuts the first 32 bytes of the host-supplied ASCII SHA-256 hex into 8-4-4-4-12 and builds 36 bytes. The slice-boundary precondition always holds for ASCII input. |
| `delivery_text(event: Event, prefix: str) -> String` | 21–34 | Writes the prefix and the per-event body into one string and cuts it at 40,000 UTF-16 units. The input-length precondition reflects the builder's catalog limits. |

| `Event` variant | Fields |
| --- | --- |
| `Tick` | task id of the event, event id |
| `Delegation` | delegation id, state, title, excerpt |
| `Task` | task id of the material, event id of the material, result |
| `Webhook` | content type, body |
| `Connector` | connector id, JSON text |

An empty title or content type omits its line. A missing prefix is the empty string. Connector JSON serialisation and the default from `undefined` to `"null"` stay in the host.

## Behaviour classes

- Intended. The same task id and event key give the same request id, and the same event material gives the same delivery text.
- Intended. Title and content type are printed only when present. The blank separator line is kept for an empty excerpt or webhook body.
- Bug. None fixed in this port.
- Implementation detail. JS `slice` counts UTF-16 code units. The UTF-8 port applies the same limit.

| KD | Lair | Port spec | Cases |
| --- | --- | --- | --- |
| UTF-16 surrogate cut | An emoji straddling unit 40,000 leaves its high surrogate. | The whole emoji is dropped and the text is cut at 39,999 units. | 1 |
| Unicode prefix whitespace | `trim()` also removes NBSP, EM SPACE, BOM and others. | Only the six ASCII whitespace bytes are trimmed. | 2 |

## Step-0 redesign

1. The event kind is `enum Event` with one variant per kind, replacing an `i64` code and four positional strings. The hand Rust has the same enum and Pruv follows it function by function.
2. SHA-256, TaskEvent parsing and connector JSON serialisation run in the host.
3. Both implementations walk bytes as `u8` and positions and unit counts as `usize` (LMAPHE-S1). Only positions needed by Pruv catalog calls are converted at the argument.
4. Capacity including separators is computed and everything is written into one String created with `string_with_capacity` (`string_new` plus `string_reserve` measured 1.27x on rs/rust M, `string_with_capacity` 1.01x). When the byte length exceeds 40,000, one pass finds the start of the first character that overflows and the existing buffer is truncated. `cut_offset` reads the String directly (`cut_offset(out)`), as the hand Rust does with `&out`.
5. Proof scope: `delivery_text` proves an upper bound on the result length, and the exact length `base_len(event)` when every payload string and the prefix are empty. `cut_offset` proves only that its result is a char boundary within the text; the 39,999 lower bound is covered by the cases and mutants.

`payload_len` and `base_len` are functions so the Pruv contracts can name them. The hand Rust has both so the function lists match.

## Results (2026-12-11)

- Structure: diff vs hand 0 (7 functions, 2 types). Pinned lines: 19 in 3 ranges match.
- Cases: 4043 (4033 as before plus 10 added fixed cases), 3 known-difference cases, 0 unexplained differences for hand and Pruv on rs/rust and rs/llvm.
- Mutants: 10/10 killed, 2 of them by the compiler. With `--no-verify` the judge cases kill all 10.

Performance smoke: PC Linux, main `9cd349c1` plus this port, 11 rounds, load 1.5. Pruv / hand Rust time:

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| M delivery_text | 0.985 | 2.372 |
| M request_id_shape | 0.969 | 0.908 |
| L delivery_text | 0.964 | 1.006 |

Allocation count and peak heap are equal to hand Rust in every cell, and so is max RSS.

## Gaps

| ID | Applied |
| --- | --- |
| LMAPABZ-P1 | rs/llvm M delivery_text 2.372x. The typed entry checks every String payload slot of every `Event` variant on each call (read from IR, share not timed). |
| LMAPABZ-P2 | rs/llvm L delivery_text 1.006x, within noise. |
| LMAPFN-P1 / LMAPJW-P1/P2 | Pruv String builders are passed by value. |
| LMAPIQ-G2 | Whether the solver times out after the last push is seen in the Pruv verification. |
| LMAPKP-C1 | The request id contract states exactly 36 bytes. |

## Running

```sh
python3 bench/l3/taskdeliver/run.py --only structure
python3 bench/l3/taskdeliver/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/taskdeliver/run.py --only mutants --lair-copy DIR
python3 bench/l3/taskdeliver/run.py --only perf --rounds 5 --cells M,L
```

`DIR` holds `src/backend/automation/deliver.ts` from the pinned commit. Without it the commit is read from the repository in `LAIR_REPO` (default `~/Projects/lair`). Without `--only` all modes run. `--no-verify` builds the mutants without the verifier. Generated files use a temporary directory in this folder.

The judge prints `lair<TAB>spec` as two JSON strings so lone surrogates are compared too. The Rust harness passes UTF-8 results as hex. Fixed cases cover the five event kinds, optional fields and prefixes, 32 and 64 digit hashes, 39,999/40,000/40,001 units of ASCII and 2- and 3-byte characters, and emoji boundaries. There are seeded random cases and 10 mutants that each change one place. M is 100,000 mixed events plus short request-id loops, and L is a repeated 100 KB webhook body. The harness prints median time, time per call, allocations per round and a checksum for each cell and implementation.
