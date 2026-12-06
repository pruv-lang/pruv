# Tab copy pure logic

Ported from Lair `src/desktop/browser/tab-copy.ts` at commit `8bd72631`: body cutting, project key choice, access and read decisions, the retry condition, usability, markdown assembly, attachment table update and pruning, and the pre-send check branches.

- `hand/tabcopy.rs` is the hand-written Rust baseline. `root.pruv` uses the same function order, loops and builders. `pruv.json` is the compile manifest.
- `judge.mjs` runs contiguous line ranges of the Lair source in Node. `run.py` checks the hashes of the four source files and the ten line ranges it executes. Translation, tab reads and time are stubbed. The single-item check runs the check loop with an injected hash count; the retry condition is the condition expression of the source loop.
- `harness.rs` calls both implementations. For `remember` sequences, each step of the real Lair `Map` judges the plan, and Node applies both plans to separate tables and compares the final session and attachment order.
- `run.py` compares edge and random cases on rs/rust and rs/llvm. Three mutants must be caught by the verifier or the judge. Perf cells alternate run order per round, take the median of 300 calls and print the Pruv/Rust ratio as `smoke`.

## How to run

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR]
```

Needs Node with `stripTypeScriptTypes`, Rust, the Pruv compiler and Clang for LLVM linking. The compiler is found through the shared bench driver's search path or `PRUVC_RS`. `--lair-copy DIR` holds the four files of the pinned commit at their original relative paths: `src/desktop/browser/tab-copy.ts`, `src/desktop/browser/read-limits.ts`, `src/shared/session-run.ts`, `src/shared/no-folder-names.ts`. Without the option they are read with `git show` from `/Users/spica4345/Projects/lair`. Generated files go into a temporary directory inside the bench folder, removed on exit.

## Source intent and edge behavior

- **Intent.** Empty body lines are dropped and one blank line separates the rest. Over 65,536 bytes, the body is cut at a UTF-8 character boundary. The table keeps 32 entries per session and 50 sessions in recent insertion order. The check walks only the first 16 items of a request and reads at most 5 times; a failed read still uses up budget. A neutral folder is recognized from the last or second-to-last path segment, and an exact match with a real project makes it a normal folder.
- **Bug-like behavior kept.** On overflow, the U+FFFD from a broken UTF-8 sequence is removed together with any run of U+FFFD that was already there just before the cut. This also applies when an extra line makes the cut fall exactly at a line end. It does not apply to a body that took any separator newline or that fits the cap exactly.
- **Type and representation effects.** A lone JS UTF-16 surrogate cannot be passed as Rust/Pruv `str`, so the comparison covers valid UTF-8 strings. An empty `ownerSessionId` counts as no owner in access and check. Usability keeps the source equality comparison with the owner and shared sessions. In the check loop the host samples tab state per item and collects the real read and hash results; the batch function takes those samples.

## Host boundary

`browserTargetOf` is already ported in `bench/l3/browsetgt`; `project_key_choice` here only returns whether to use the folder itself or the target key computed by the host. Redaction, secret scan, SHA-256, URL parsing, clock, translation, tab reads and async control stay in the host, as does the `COPY_CHECK_MS` 1000 timer value. Following `remember_plan`, the host removes the existing position, appends at the end, then drops the overflow from the front. `prune_plan` positions refer to the original vector, so remove from the back or filter in one pass.

## Contracts and language gaps

- Constant contracts pin 65,536, 32, 50, 5 and 16. The `body_of` contract checks the cap and cut flag, and the pre-cut length for empty and single-line input. Joined content of several lines, the prefix after a cut and the U+FFFD removal are checked by the source cases. The length pass sums to the end when the total is within the cap and stops as soon as it exceeds it.
- The `project_key_choice` contract pins the results for an explicit host flag and an empty path. Splitting, normalizing and project matching of arbitrary paths are checked by cases. The `copy_text` contract checks a length lower bound and the exact length for two combinations; translated line and separator order and full content are checked by cases.
- The `remember_plan` contract checks drop amounts by match and cap, with real `Map` keys (no duplicates) as input. The `prune_plan` contract checks order, range and full removal for an empty keep list; completeness for arbitrary keep lists is checked by cases.
- `check_item` branches and the hash cap have contracts. `check_states` pins output length, code range and one first-read-succeeds case. A quantified contract relating every result element to its flags timed out in the verifier with this compiler, so order and hash budget across items are checked by cases.
- **LMAPKO-G1.** Byte views and `[i64]` index with `usize`. Pruv string boundary checks, `subview` ranges, string and vector indexes in contracts and `vec_get` use `i64`. Rust bytes are `u8` and positions `usize`. Only the drop indexes returned to the host are kept as `Vec<i64>` in both.
- Contracts do not allow a value `if`, so they are written as per-condition implications. Direct `String` and `Vec<i64>` returns of the LLVM binding are read through the `PruvOwned` view in the harness.
