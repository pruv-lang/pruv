# taskdeliver (LMAP-PG)

Ports two pure functions of `src/backend/automation/deliver.ts` at Lair commit `509849fc`. The size limit constant is on line 9. `run.py` compares each line of the real source with a pinned sentence before the Node judge runs it.

| Pruv entry | Lair lines | Behaviour |
| --- | --- | --- |
| `request_id_shape(hex: str) -> String` | 15–18 | Cuts the first 32 bytes of the host-supplied ASCII SHA-256 hex into 8-4-4-4-12 and builds 36 bytes. The slice-boundary precondition always holds for ASCII input. |
| `delivery_text(kind: i64, a: str, b: str, c: str, d: str, prefix: str) -> String` | 21–34 | Writes the prefix and the per-event body into one string and cuts it at 40,000 UTF-16 units. The input-length precondition reflects the builder's catalog limits. |

| `kind` | Event | `a` | `b` | `c` | `d` |
| --- | --- | --- | --- | --- | --- |
| 0 | tick | task id of the event | event id | | |
| 1 | delegation | delegation id | state | title | excerpt |
| 2 | task | task id of the material | event id of the material | result | |
| 3 | webhook | | | content type | body |
| 4 | connector | connector id | | | JSON text |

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

1. SHA-256, TaskEvent parsing and connector JSON serialisation run in the host.
2. Both implementations walk bytes as `u8` and positions and unit counts as `usize` (LMAPHE-S1). Only positions needed by Pruv catalog calls are converted at the argument.
3. Capacity including separators is computed and everything is written into one String. When the byte length exceeds 40,000, one pass finds the start of the first character that overflows and the existing buffer is truncated. `cut_offset` reads the String directly (`cut_offset(out)`), as the hand Rust does with `&out`; `cut_offset(string_to_str(out))` copied the buffer on rs/llvm and ran 2.3x on the L cell.
4. Proof scope: `delivery_text` proves only an upper bound on the result length, and `cut_offset` only that its result is a char boundary within the text; exact lengths for the empty-input case and the 39,999 lower bound were not provable (solver gave up), and are covered by the cases and mutants.

## Gaps

| ID | Applied |
| --- | --- |
| LMAPFN-P1 / LMAPJW-P1/P2 | Pruv String builders are passed by value. The driver marks this ID when an M or L cell exceeds 1.5x of hand Rust. |
| LMAPIQ-G2 | Whether the solver times out after the last push is seen in the Pruv verification. |
| LMAPKP-C1 | The request id contract states exactly 36 bytes. |

## Running

```sh
python3 bench/l3/taskdeliver/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/taskdeliver/run.py --only mutants --lair-copy DIR
python3 bench/l3/taskdeliver/run.py --only perf --rounds 5 --cells M,L
```

`DIR` holds `src/backend/automation/deliver.ts` from the pinned commit. Without it the commit is read from the default Lair repository. Without `--only` all three modes run. Generated files use a temporary directory in this folder.

The judge prints `lair<TAB>spec` as two JSON strings so lone surrogates are compared too. The Rust harness passes UTF-8 results as hex. Fixed cases cover the five event kinds, optional fields and prefixes, 32 and 64 digit hashes, 39,999/40,000/40,001 units of ASCII and 2- and 3-byte characters, and emoji boundaries. There are seeded random cases and 8 mutants that each change one place. M is 100,000 mixed events plus short request-id loops, and L is a repeated 100 KB webhook body. The harness prints median time, time per call, allocations per round and a checksum for each cell and implementation.
