# Checkpoint size policy

Shadow of Lair `src/backend/checkpoint-size-policy.ts` at `83dad069e`.
The Rust backend covers the entire synchronous policy. On LLVM,
SHADOW-CKPT1-G1 blocks `take_large_notice` at the oldest-session removal.
No trusted functions or compiler changes are used.

## Reproduce

Run here with Python 3.9+, Node 26, Git, tar, rustc and LLVM 22 clang.
Set CLANG to override the clang path. Omit --smoke to skip timing.

```sh
python3 run.py --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --lair "$HOME/Projects/lair" --smoke
```

The runner archives only the policy and shared i18n wire module. Node strips
their types, loads the original wire constructor in isolation and imports
a fresh policy instance for every sequence. Three extra exports expose the
actual private collections for final inspection. No application startup,
disk records or user inputs are needed.

The ordinary verified build of root.pruv uses --emit rs --also-llvm.
The driver also checks the exact LLVM diagnostic in gaps/take_large_notice.json
and verifies a Rust build including the unchanged function from gaps/ and
the test dispatch fragment. To reproduce the diagnostic alone, run

```sh
pruvc gaps/take_large_notice.pruv --lib . --emit ll -o work/gap.ll
```

Expect `codegen/unsupported_type` at 12:29, `set_remove needs the Rust backend`.
After LLVM supports string set removal, move the function into policy.pruv,
qualify the test call, and use the full corpus for both targets.

## State and boundary

The caller owns one State. Each table has a companion order vector where
order matters. Updating a timestamp keeps its slot. An absent accepted key
evicts the first key at capacity 256. An expired lookup removes both entries.
Time is an explicit integer millisecond input in the JS safe range. The
comparison uses the equivalent cutoff to avoid subtraction overflow.
A new session consumes a slot even when shownBefore is true. At capacity
2048 the oldest session is removed before insertion. The caller supplies
the history flag. No callback side effects are simulated.

Input reason is the optional WireText key. Its args are irrelevant to the
policy. A returned notice is the owned wire key with zero parameters.
The oracle asserts the complete object shape. Strings are UTF-8 Unicode
scalar sequences. The first revision (8e70bd1b2) already used these calls
and in-memory state. There is no persisted policy format to migrate.

Promise scheduling and waiting are outside this synchronous port. A fresh
probe id represents each promise. begin_probe returns the captured ownership
bit, pending_probe returns the current owner's id or None, and done_probe
uses the captured bit, including on repeated completion. The TS driver
retains real callbacks and maps promise identity to begin-operation index.
The final probe map is compared in owner creation order.

## Judge

Each sequence includes every return, the three numeric exports, table
cardinalities, ordered folder timestamps, session membership in insertion
order and outstanding probes. Rows encode kind, scalar result and hex UTF-8
key. Notice result -1 means undefined and 0 denotes an empty parameter list.
Comparison checks per-sequence SHA-256 and exact stream bytes including LF.

| Targets compared with TS | Sequences | Operations | Stream SHA-256 |
| --- | ---: | ---: | --- |
| Hand and generated Rust | 149 | 82,319 | `15b7b5f2b2a1d0e61ea9151a4c139ecbc50380b2959dd3c16a3c2cd729155743` |
| Hand, generated Rust and LLVM | 118 | 41,221 | `64500699969389abc5e0355c660a2ad950ebd23b54c6b5efbe8ee2351f83fac8` |

The second group is the subset of complete sequences without notice calls.
Cases span 0 to 6,000 operations, both limits, first and middle deletions,
re-insertion, repeated and competing probes, time reversal and the 30-minute
boundary at -1/0/+1 ms. Fixtures include missing reasons, bare keys and full
string/number args, unrelated failures, both history flags, empty keys,
Korean, emoji, long input, combining marks, newline and NUL.

## Rust shape and smoke, loaded

State has two HashMap<String, i64> fields, one HashSet<String> and two
Vec<String> fields in both sources. The runner checks declarations and
operation counts. Manual review of ownership, loops and allocation sites
found zero differences in the following functions on the supported targets.

| Function | Pruv / hand line | Ownership and work |
| --- | --- | --- |
| new_state | 17 / 17 | Return five owned empty collections, no loop |
| is_large_folder | 27 / 27 | Mutable state, borrowed key, one usize scan only on expiry, no allocation |
| note_large_folder | 54 / 45 | Borrow key and optional reason, mutate existing value or insert two key copies, no loop |
| pending_probe | 80 / 63 | Read state and key, copy optional id, no allocation or loop |
| begin_probe | 84 / 67 | Mutable state and borrowed key, one key copy on first insert, no loop |
| done_probe | 95 / 75 | Conditional removal by borrowed key, no allocation or loop |
| take_large_notice | gaps 4 / 81 | Rust only, two copies per new session, one key per emitted notice, no loop |

With rustc 1.99.1 and clang 22.1.8 on a loaded arm64 Mac, ten alternating
pairs measured 20 replays after three warm-ups per process. Replay includes
the test driver, state snapshot and backend bindings, excluding text I/O.
For 6,000 operations without notices the median paired ratios to hand Rust
were 1.314x (Rust) and 1.010x (LLVM). For 6,000 mixed operations with
notices Rust measured 1.046x. No sample median reached the 1.5x flag.
