# Codex activity streams at Lair a7f495457

Use a release compiler, Node with TypeScript and module hooks, rustc and LLVM 22.
Set `PRUVC_RS` to the compiler and `LAIR_REPO` to a local Lair checkout if needed.
Run from this directory.

```sh
python3 run.py --only streams
python3 run.py --only streams --lane commands --timing
python3 ../codexact/shape.py codexact
python3 run.py --only cases
```

The streams runner archives the pinned source under /tmp and removes it on exit.
Pass `--lair-copy DIR` to reuse an archive. It imports the activity factory and
its display dependencies with a synthetic clock, and isolates the unused account
imports. Each *_cases.mjs builds sequences of raw calls. Each *_test.rs only decodes
the corresponding typed projections and serializes snapshots. Host fixture transport,
time injection, comparison, reference code and timing are outside the Pruv product.
No tool is invoked. All command inputs and account values are synthetic.

`work/<lane>_hashes.json` contains the SHA-256 of compact sorted-key JSON per case
for TS, hand Rust and the verified Rust and LLVM backends. Array order matters.
ISO times are compared as milliseconds. Each timing sample uses a predecoded batch
and 10 iterations, with 9 alternating pairs per backend. The shape check compares
generated and hand parameter/result ownership and types, treating borrowed vectors
and slices as read-only sequences. It also checks explicit loops. Small inline
operations are inventoried in shape.py. Allocation sites are reviewed manually.

## Expected results

635 sequences, all raw hashes equal. The activity lane covers commentary, reasoning,
live updates, timer ordering, close and limits (77). Native agent snapshots and
observations (89) and collaboration activity rows (110) are judged separately.
The collaboration stream lends only the model map to child updates. Cases
check replacement and retention across distinct threads and at the 200-ID limit.
Commands (93) include output deltas, read paths, plain search and shell delegation.
Tools (103) cover dynamic calls, MCP, browser and app display. Media (136) covers
web actions, file changes, image views, generated images and compaction. Notices
(27) cover plan, retry and rerouting with a string reason.

The oracle checks all 21 EngineEvent kinds against engine-contract.ts. These are
output records. Replay cases inject each populated record between valid calls to
check that it does not become an extra raw item. The input side uses the actual
factory methods. The dictionary fixtures exercise all 820 bilingual action names.
The browser projection uses canonical HTTP(S) fixtures. It does not implement full
WHATWG URL normalization. The tool argument type supports ordered scalar members,
records and lists of records, with safe integers and string arrays. Arbitrary
recursive JSON and the mixed emission type have compiler repros in gaps/.
The tool lane is limited to 200 distinct accepted IDs. Each family owns its state.
Cross-family ID collisions, a shared mixed limit and interleaving all output types
are outside this check.

A draft or summary part that splits a pair at 4,000 UTF-16 units keeps a
full-buffer flag. Its visible text contains only complete scalars. Later deltas
cannot fill the discarded half, and replacing a draft compares against its raw
trimmed length. Tests also split pairs in native task, answer and error text,
command tails, browser arguments, web queries and image prompts.

The separate decision suite has 7,305 cases with no UTF-16 cut exceptions.
It uses extracted ranges and stubs. The default seed still exercises 25 inherited
object keys and one path collision at the UTF-8 input boundary, as described below.

---

# LMAP-HG · Codex activity verdicts (re-pinned by LMAP-AAN)

Source: Lair commit **a7f495457**, **src/backend/codex-activity.ts** (`createCodexActivity` and its module tables)
with `ACTIVITY_READ_PATHS_MAX` from **src/shared/session-run.ts** line 139.
run.py checks every judged range by line number and sha256 (`RANGES`); the Node judge strips TypeScript syntax and
runs the source with host stubs. It records real item emissions, draft writes, and agent transitions. The harness
compares the oracle with hand Rust and both Pruv back ends. The numbers of the case file exist only in the harness.

## Entries

| Source | Entries and conventions |
| --- | --- |
| Limits and states | Eight limit functions (`usize`; `read_paths_max` is 20). `ActivityState` has Starting, Running, Completed, Failed, Interrupted, Closed, Unconfirmed, Declined; an absent state is `None`. `native_terminal(Option<ActivityState>)`. |
| Titles and detail | `title_cut_range` returns `Span { start, end, cut }` (UTF-8 byte positions). `title` adds an ellipsis when cut. `head_len` and `tail_start` return byte positions. `text_entry_needs_detail` also checks for an existing title ellipsis. |
| Content and tables | `content_text(Vec<ContentPart>)`, a part being `{ text: Option<String>, kind: Option<String> }`. `status` gives `Option<ActivityState>` (Declined only comes from here). `plan_mark` gives `PlanMark`. |
| Web | `web_kind` gives `Option<WebKind>`, `web_status` a `WebStatus`, `web_query_source` an `Option<QuerySource>`, `web_result_shape` an `Option<WebResultShape { title, snippet }>` (None when the URL is not kept). `web_cut` returns the byte end of a clipped query or find pattern. |
| Agent | `agent_accept` checks the ID, closed flag and capacity. `agent_next` returns `None` for capacity refusal, else `AgentStep { state, reset, completed_at, drop_error, ended }`. `result_truncated_patch` gives `TruncatedPatch`. |
| Item | `item_accept`, commentary phase, `MessageSource`, trimmed body and draft replacement; `ReasoningSource`, body and `BodyStatus`. |
| Command | The actions are `Vec<CommandPart { kind: PartKind, other: String, command: Option<String>, path: Option<String> }>`; `Other` keeps its text in `other`, `Absent` is a missing or empty type. `command_action -> Option<CommandAction>`, `command_shown_source -> ShownSource`, `command_join`, `command_search_precondition`, `command_output_source -> Option<OutputSource>`, `command_cut`, and `read_paths -> Vec<usize>`: for a read command, the indices of the first occurrence of each non-empty path, at most 20. The case file compares those indices. |

Text scans and joins take linear time in the input bytes; `read_paths` compares each part with at most 20 kept paths.
`reasoning_body` takes at most 1,000,000 parts of at most 1,000,000 bytes. `command_join` and `content_text` skip a
piece only when it or the text built so far is over 2^38 bytes, which no real input reaches; the guard is in hand Rust
too (a run-time `requires` cannot read an `Option<String>` field of a record). Host effects and event assembly stay in
Lair. The port uses Node's whitespace set and counts UTF-16 units over borrowed UTF-8 data.

## Decision-only boundary cases

| ID | Pinned Lair behavior | Spec oracle |
| --- | --- | --- |
| KD-2 | Lookup tables inherit names such as `toString` from Object.prototype. | Apply the same fallback as for an unknown key. |
| KD-3 | Two read paths that differ only in lone surrogates are two `Set` members. | The host passes UTF-8, where both are U+FFFD: dedupe by host bytes. One fixed case; random paths hold no lone surrogate. |

## Run

```sh
python3 bench/l3/codexact/run.py
python3 bench/l3/codexact/run.py --only cases --seed 7 --random 3000
python3 bench/l3/codexact/run.py --only mutants
python3 bench/l3/codexact/run.py --only perf --rounds 11
python3 work/gapfix14c7/prep_lair_copy.py bench/l3/codexact   # a host without the Lair repository
python3 bench/l3/codexact/run.py --lair-copy DIR --only cases
```

Lair is read from `$LAIR_REPO` (default `~/Projects/lair`) with `git archive`. `--lair-copy DIR` must hold both
`DIR/src/backend/codex-activity.ts` and `DIR/src/shared/session-run.ts`. Use a Node version with
`stripTypeScriptTypes` and a built Rust compiler for Pruv (`PRUVC_RS`). Perf cells: 1,000,000 calls of `agent_next`
and `web_kind`, 100,000 of `title_cut_range`, 200 of `read_paths` and 2,000 of `command_action` over 1,000 parts.
Timings are smoke samples, owed to REMEAS-n. There is no performance gate.

## Contracts

Limits, state tables, enum verdicts and every `agent_next` state pair are pinned
exactly. The scans that return text or a long/multi-line verdict are pinned only
on literal shapes (empty, one printable ASCII byte, two one-byte lines, `**a**`).
Their general values are checked by the Node judge, not by contracts: spans and
titles over longer or non-ASCII input, the over-300-unit and bold-with-title paths
of `command_cut` and `text_entry_needs_detail`, joined and trimmed string bytes,
and the unit comparison in `draft_replace`.

## Results (2026-12-10, LMAP-AAN)

Checks (main e74c5b16, Lair dc75b4738):

- Structure: 0 differences between hand Rust and Pruv (58 fns, 18 types).
- Cases, seed 1: 7305 (435 fixed), 0 unexplained differences on rs/rust and rs/llvm (KD-1 118, KD-2 25, KD-3 1).
- Cases, seed 7 `--random 3000`: 24805 (435 fixed), 0 unexplained on both (KD-1 122, KD-2 25, KD-3 1).
- Mutants: 10 of 10 killed on both backends (6 rejected by `ensures`, 4 killed by cases).

Perf smoke (PC Linux, main e74c5b16, 11 alternating rounds, Pruv / hand). Max RSS is equal in every cell.

| cell | rs/rust time | rs/llvm time | allocs, peak heap |
|---|---|---|---|
| agent_next | 1.400x | 2.139x | 0 / 0 on both |
| title_cut_range | 0.948x | 0.813x | 0 / 0 on both |
| web_kind | 0.819x | 0.816x | 0 / 0 on both |
| read_paths | 0.986x | 1.434x | rust equal (800, 384 B); llvm 1000 vs 800, 96384 vs 384 B |
| command_action | 3.618x | 28.327x | rust 0 / 0; llvm 2000 vs 0, 96000 vs 0 B |

The cells over 1.0x are rows LMAPAAN-P1..P5 in the gap list. command_action: the rs/rust entry makes one extra pass to
check every string length, and the rs/llvm binding rebuilds the whole `Vec<CommandPart>` on each call.

## History: results at Lair 50cca85c (LMAP-HG)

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
Unicode trim and cut behavior.
