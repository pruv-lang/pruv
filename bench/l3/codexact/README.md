# LMAP-HG · Codex activity verdicts

Source: Lair commit **50cca85c**, **src/backend/codex-activity.ts**. Pruv base: **716fd8e4**.
The Node judge checks the pinned source digest, strips TypeScript syntax, and runs the
source functions with host stubs. It records real item emissions, draft writes, and
agent transitions. The test harness compares the oracle with hand Rust and both Pruv back ends.

## Entries

| Source | Entries and conventions |
| --- | --- |
| Limits and terminal states | Seven limit functions, plus `native_terminal`. State codes 0–7 mean absent, starting, running, completed, failed, interrupted, closed, and unconfirmed. |
| Titles and detail | `title_cut_range` returns a half-open UTF-8 byte range and a cut flag. `title` adds an ellipsis when cut. `head_len` and `tail_start` return byte offsets. A host can derive truncation from the offset and omit detail for empty input. `text_entry_needs_detail` also checks for an existing title ellipsis. |
| Content and tables | `content_text` takes aligned presence flags and string columns. `status_code` adds code 8 for declined. `plan_mark_code` gives 0/1/2 for blank/completed/in progress. `command_action` gives 0/1/2/3 for none/read/search/list. |
| Web | Kind codes 0/1/2/3 mean none/search/open/find. Status codes 1/2/3/4 mean failed/ok/empty/unknown. Query sources 0/1/2/3 mean absent/action/value/first string query. Result masks add 1 for a retained URL, 2 for a title and 4 for a snippet. `web_cut` returns the byte end of a clipped query or find pattern. |
| Agent | `agent_accept` checks the ID, closed flag and capacity. `agent_next` returns −1 for capacity refusal or the next state plus flags 8/16/32/64 for reset, completion timestamp, error removal and end observation. `result_truncated_patch` gives 0/1/2 for keep/set/delete. |
| Item | `item_accept`, commentary phase, message source (1 text, 2 draft), trimmed body and draft replacement; reasoning source (1 final, 2 collected), body and status; command source (0 fallback, 1 joined actions), join, title cut, action and search precondition, and output source (0 none, 1 aggregated, 2 collected). Empty note and reasoning bodies suppress emission. |

Text scans and joins take linear time in the input bytes. The three list builders
use a proof domain of at most 1,000,000 entries and 1,000,000 bytes per string,
which keeps the owned result below the Pruv string capacity. Host effects and
event assembly stay in Lair. The port uses Node's whitespace set and counts
UTF-16 units over borrowed UTF-8 data.

## Known differences

| ID | Pinned Lair behavior | Spec oracle |
| --- | --- | --- |
| KD-1 | A UTF-16 slice can retain one half of a supplementary character. | Remove only the orphaned surrogate at the cut, keeping the truncation flag. Includes both directions and search/find clipping. |
| KD-2 | Lookup tables inherit names such as `toString` from Object.prototype. | Apply the same fallback as for an unknown key. |

## Run

```sh
python3 bench/l3/codexact/run.py
python3 bench/l3/codexact/run.py --lair-copy DIR --only cases --seed 7 --random 500
python3 bench/l3/codexact/run.py --only mutants
python3 bench/l3/codexact/run.py --only perf --cells M --rounds 3
```

Use a Node version with `stripTypeScriptTypes` and a built Rust compiler
for Pruv (`PRUVC_RS`). On hosts without the Lair repository, place the pinned
source at `DIR/src/backend/codex-activity.ts`. The script also accepts individual
performance function names via `--cells`. The M cells run 1,000,000 calls each
for `agent_next` and `web_kind` and 100,000 for `title_cut_range`.
Timings are local smoke samples, owed to REMEAS-n. There is no performance gate.

## Contracts

Limits, state tables, code verdicts and every `agent_next` state pair are pinned
exactly. The scans that return text or a long/multi-line verdict are pinned only
on literal shapes (empty, one printable ASCII byte, two one-byte lines, `**a**`).
Their general values are checked by the Node judge, not by contracts: spans and
titles over longer or non-ASCII input, the over-300-unit and bold-with-title paths
of `command_cut` and `text_entry_needs_detail`, joined and trimmed string bytes,
and the unit comparison in `draft_replace`.

## Results (PC Linux)

The structural comparison found zero differences after syntax and proof annotations
were normalized. rs/rust and rs/llvm each had zero unexplained differences on 6,370
cases (seed 1) and 21,370 cases (seed 7, `--random 3000`). Each killed all three
mutants: the completion-timestamp and query-source mutants by contract, the
line-terminator mutant by one differing case.

| M cell | rs/rust, 3 runs | rs/llvm, 3 runs |
| --- | --- | --- |
| agent_next | 0.94× / 0.97× / 0.96× | 0.79× / 0.85× / 0.80× |
| title_cut_range | 1.09× / 1.02× / 1.08× | 1.06× / 1.08× / 1.06× |
| web_kind | 1.01× / 1.11× / 1.00× | 1.10× / 1.11× / 1.08× |

Ratios are Pruv over hand Rust, 11 rounds per run: smoke, PC Linux. No cell reached
1.5×. The target stays 1.0×, so every cell above it is owed to REMEAS-n.

LMAPFR-G2 applies to the Unicode proof boundary. The verifier cannot infer
all UTF-8 byte relationships from a str parameter. The spans use explicit UTF-8
boundary checks where needed (mirrored in hand Rust), and the oracle covers exact
Unicode trim and cut behavior, including KD-1.
