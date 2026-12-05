# Model and request selection

The Node judge runs source from Lair commit `7ef7449c`. The runner pins each range by line number, first-line prefix and the first 16 hex digits of SHA-256. It compares both hand Rust and Pruv on `rs/rust` and `rs/llvm`.

| Lair source | Entries |
|---|---|
| `src/shared/engine-model.ts:28` | `fallback_from`, `fallback_to` |
| `src/logic/listed-model.ts:1–12` | `listed_index`, `stored_row_index` |
| `src/backend/requests/common.ts:71` | `request_id_ok` |
| `src/backend/find-requests.ts:1–21` | `items_gate`, `item_found` |

The harness handles row copying, session-map lookup, list concatenation, output order and duplicates, and the wire error key and message. The judge stubs imported types, `wire` and `WireError`. Fixtures use valid model rows and sessions and treat undefined models as an empty list.

Prototype keys such as `constructor`, `__proto__` and `toString` have no observable difference for string model IDs. An exact match still wins, and the inherited fallback object or function cannot equal a string. Fixture text uses UTF-8 and covers Unicode scalar values. Both table getters return owned strings because the Pruv entry ABI materializes a string result. Both lookup loops use literal borrows and allocate no strings.

## Run on Linux

```sh
python3 bench/l3/modelpick/run.py --only cases --lair-copy /path/to/lair
python3 bench/l3/modelpick/run.py --only mutants --lair-copy /path/to/lair
python3 bench/l3/modelpick/run.py --only perf --cells M,L --rounds 11
```

Use Node with TypeScript stripping and a built `pruvc-rs` (`PRUVC_RS` can point to it). `--lair-copy` reads the four source files at the pinned revision from that directory. The default source is `git show` in the Lair checkout configured in `run.py`. Cases include fixed boundaries and 3,000 random inputs. `--seed`, `--random`, `--mutants a:b` and `--no-verify` support focused runs. Generated files go to `work/`.

Cell M measures 1,000,000 calls each for `listed` over 20 models and `reqid` over valid and invalid IDs. Cell L measures 1,000 `found` calls alternating a final-position hit and a miss over 10,000 IDs. Both lanes alternate order, compare every returned value and report median time plus allocation counts.
