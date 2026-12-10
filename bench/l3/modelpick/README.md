# Model and request selection

The Node judge runs source from Lair commit `dc75b4738`. The runner pins each range by line number, first-line prefix and the first 16 hex digits of SHA-256. It compares both hand Rust and Pruv on `rs/rust` and `rs/llvm`.

| Lair source | Entries |
|---|---|
| `src/shared/engine-model.ts:35` | the `claude-sonnet-5-5` -> `sonnet` fallback inside `listed_model` |
| `src/logic/listed-model.ts:1–29` | `family_of`, `listed_model`, `engine_listed_model`, `with_stored` |
| `src/backend/requests/common.ts:71` | `request_id_ok` |
| `src/backend/find-requests.ts:1–21` | `items_gate`, `item_found` |

The harness handles row copying, session-map lookup, list concatenation, output order and duplicates, the engine-id string and the wire error key and message. The judge stubs imported types, `wire` and `WireError`. Fixtures use valid model rows and sessions and treat undefined models as an empty list. The `-1` of `indexOf` exists only on the case wire.

Prototype keys such as `constructor`, `__proto__` and `toString` have no observable difference for string model IDs. Fixture text uses UTF-8 and covers Unicode scalar values; lone surrogates stay host-side. The lookups allocate nothing, including the `[1m]` strip (a sub-view).

## Shape

Hand Rust and Pruv have the same functions in the same order (`run.py` checks it); structure differences: 0.

| before (pin `7ef7449c`) | now (pin `dc75b4738`) |
|---|---|
| `fallback_from() -> String`, `fallback_to() -> String` | removed; literals in `listed_model` |
| `exact_index -> i64` (-1) | `exact_index -> Option<usize>` |
| none | `family_of -> Option<Family>` with `enum Family`; helpers `digit`, `word_at`, `word_then_version`, `family_name` |
| `listed_index -> i64` | `listed_model -> Option<usize>`: exact, fallback, family alias |
| none | `ends_1m`, `engine_listed_model(engine: Engine, ..) -> Option<usize>` with `enum Engine` (10 ids) |
| `stored_row_index(ids, has_current: bool, current: &str) -> i64` | `with_stored(ids, current: &Option<String>) -> Option<usize>` |
| `items_gate(bool, i64) -> i64` (0 / 1) | `items_gate(bool, usize) -> bool` |
| `request_byte_ok(i64, i64)` | `request_byte_ok(usize, u8)` |

`with_stored` takes `&Option<String>` because that is the Pruv entry binding of a read `Option<String>`; hand Rust takes the same.

## Copied code

`exact_index`, `digit`, `word_at`, the version walk, `family_name`, `listed_model`, `ends_1m` and `engine_listed_model` come from `bench/l3/startpick` (`root.pruv:351-493`, `hand/startpick.rs:261-345`), adapted to `Vec<String>` ids, with `enum Family` instead of an integer code and `enum Engine` instead of `claude: bool`. `startpick` is unchanged.

## Run on Linux

```sh
python3 bench/l3/modelpick/run.py --only cases --lair-copy /path/to/lair
python3 bench/l3/modelpick/run.py --only mutants --lair-copy /path/to/lair
python3 bench/l3/modelpick/run.py --only perf --cells M,L --rounds 9
```

Use Node with TypeScript stripping and a built `pruvc-rs` (`PRUVC_RS` can point to it). `--lair-copy` reads the four source files at the pinned revision from that directory. The default source is `git show` in `$LAIR_REPO`. `--seed`, `--random`, `--mutants a:b` and `--no-verify` support focused runs. Generated files go to `work/`.

Cell M measures 1,000,000 calls each for `listed` over 20 models, `engine_listed` (Claude, `[1m]` ids) over 21 models and `reqid` over valid and invalid IDs. Cell L measures 1,000 `found` calls alternating a final-position hit and a miss over 10,000 IDs. Both lanes alternate order, compare every returned value and report median time, allocation counts and peak heap.

## Results

Cases: 4,943 (3,000 random; 728 of the fixed ones put control characters, quotes, backslashes, U+2028 / U+2029, empty texts and empty lists into every text input), 0 differences on `rs/rust` and `rs/llvm` (PC Linux, 2026-12-10).

Mutants: 20, all stopped. Rejected by the verifier: `table_from`, `table_to`, `exact_skip_first`, `exact_ignored`, `fallback_reversed`, `gate_100`, `dash_shift`, `reject_upper`, `skip_regex`, `allow_temp`, `family_before_exact`, `strip_every_engine`, `strip_before_plain`. Killed by cases: `stored_exact`, `drop_haiku`, `one_digit_run`, `trailing_dash`, `digit_no_nine`, `prefix_unchecked`, `case_sensitive_1m`. Moving the family step before the fallback step changes no result (the one fallback id is itself a sonnet-family id), so the mutant moves it before the exact step instead.

Perf smoke (PC Linux, 9 rounds, not counted; ratio = Pruv / hand):

| cell | rs/rust | rs/llvm | allocations, peak heap |
|---|---|---|---|
| listed M | 0.83 | 1.46 | 0 both; rs/llvm one 3-byte allocation in one round |
| engine_listed M | 0.79 | 1.59 | 0 both |
| reqid M | 0.65 | 0.69 | 0 both |
| found L | 0.88 | 1.05 | 0 both; rs/llvm one 3-byte allocation in one round |

Cells over 1.0x are GAPS rows LMAPXN-P1..P3 and LMAPXN-M1; counted perf is owed.
