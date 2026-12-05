# LMAP-FQ work-memory decisions

Source: Lair `0441a2dc`, `src/backend/migrate/work-memory.ts`. Pruv worktree base: `4486d7a6` (e60).

| Lair piece | Core entries | Host facts and work |
| --- | --- | --- |
| Limits, `pasteItemsOf`, `readPaste` | `paste_limit`, `candidate_limit`, `item_limit`, `paste_over`, `paste_keep` | Split text, generate keys, forward dropped count and splitter truncation. |
| `hasLink`, `notesOf` | `has_link`, `notes_code` | Pass sensitive and hidden flags. Notes bits are 1 sensitive, 2 hidden, 4 link. |
| `usageOf` | `usage_code` | Pass engine presence, facts (0 off, 1 on, 2 unknown), and whether the engine reads the source. Output 0 none, 1 used, 2 unknown. |
| `candidateOf` | `candidate_already`, `candidate_state`, `candidate_group` | Pass scope membership and the host's `memoryChars` result. Scope hint directly follows the presence of a project hint. State codes are ready/already/too-long and group codes candidate/noise/in-use, each in order from 0. |
| `readRow` | `dedup_pick` | Resolve paths, collect sources, compute usage and project hint, and OR source/collector truncation with the result prefix. |
| `pageOf` | `page` | Coerce non-finite offset to zero and floor before passing the integer. Slice by the returned `[at, next_offset, more]`. |
| `summary` | `summary_counts` | Pass tool/state/group columns plus guide and problem counts. Decode `[0]` or `[1, pending, in_use, (tool, count, ready, in_use)...]`. |
| `apply`, `applyItems` | `apply_gate`, `pre_verdict`, `store_verdict`, `apply_finish` | Manage concurrency, re-read candidates, normalize and measure text, check registration, call the store and ledger, and assemble the returned objects. |

Tool codes 0–5 are Claude, Codex, Qwen, Gemini, Grok, Windsurf. Summary tool `-1` means absent.
Dedup accepts contiguous source ranges with nondecreasing ends and matching source columns. Every text must
belong to a source. It returns `[-1]` for malformed columns or a negative cap, or `[truncated, kept indices...]`.
Use cap 200 for production. The explicit cap parameter exposes the boundary to fixtures. The host domains for
the vector entries bound text count and summary row count below one billion. Page totals are nonnegative.

| Code | Pre-store and store verdict | Result class |
| ---: | --- | --- |
| 0 | Proceed | Continue to store lookup |
| 1 | Already | already |
| 2 | memory-stale | failed |
| 3 | empty | failed |
| 4 | too-long | failed |
| 5 | project-unregistered | failed |
| 6 | sensitive | needs_action |
| 7 | write-failed | failed |
| 8 | Written | written |
| 9 | limit | failed |

Gate codes are 0 go, 1 busy, 2 scan-gone. Store inputs encode 0 success, 1 scope limit, 2 other refusal,
3 throw. The host increments its item counter after a successful ledger insert and before calling the
store. The finish bits are 1 notify memory changed, 2 finish the run, 4 return refused `none`.

## Intent, bugs, and accidents

- Intent. Paste limits count UTF-16 units from UTF-8. Dedup prefers engine-read sources and preserves source order
  within each pass. Only a fresh key beyond capacity sets truncation, and that key still enters the set.
  A matching key under a different tool is distinct. Summary preserves first appearance after filtering, including
  too-long candidates in the pending count when their group is candidate.
- Intent. Apply gives duplicate keys priority over item validation. A stale key, missing text, length, project
  registration, and sensitive confirmation are checked in that order. Store failure after inserting an item
  still leaves an item to finish in the run.
- Bugs. No Lair behavior change classified as a bug.
- Accident and known difference KD-1. JavaScript `\s` includes non-ASCII whitespace after `://`. The port
  uses ASCII whitespace (9–13 and 32). The Node judge executes the verified source fragment and a spec variant
  with that regex character class changed. This can also change the link bit of `notes_code`.

## Structure

| Area | Hand Rust | Pruv | Structural differences |
| --- | --- | --- | ---: |
| Paste and links | Borrowed UTF-8, byte walks, early exit | Same | 0 |
| Scalar decisions | Same ordered branches and bit sums | Same | 0 |
| Dedup | Validate ends, two stable passes and six owned-text sets, copy kept indices after the status prefix | Same | 0 |
| Page and summary | Clamp before adding, fixed tool slots and order, owned result | Same | 0 |

Rust uses `usize` for byte and slice indexing. Pruv uses verified integer ranges. The harness normalizes
owned result buffers at the test boundary.

## Running

Use Node 22.13 or newer and the repo's rs compiler, rustc and clang. The shared runner honors `PRUVC_RS`.
The default Lair input is the local checkout queried with `git show`. On another lane supply `--lair-copy DIR`
with the three files below at their original relative paths and at commit `0441a2dc`.

- `src/backend/migrate/work-memory.ts`
- `src/shared/requests/migrate.ts`
- `src/shared/common-memory.ts`

```sh
python3 bench/l3/workmem/run.py --only cases --lair-copy DIR
python3 bench/l3/workmem/run.py --only mutants --lair-copy DIR
python3 bench/l3/workmem/run.py --only perf
```

Cases compare hand Rust and Pruv on rs/rust and rs/llvm against Node. The judge asserts the exact Lair
lines before execution, substitutes host facts, and uses a fixture rule for malformed dedup columns.
Five mutants must fail verification or produce a judged mismatch. Perf alternates lane order per round and
reports smoke timings for 100,000 dedup texts, 1,000,000 link scans, and 1,000,000 pre-store verdicts.

## Gap rows

- LMAPEX-P1 / LMAPFJ-P1 and LMAPFA-G1. Dedup passes a `Vec<String>` element straight to the owned-key helper,
  mirrored in Rust. The owned copy would use LG-BORROW-F.
- LMAPDT-G2. Loop invariants track set lengths, but set membership is not carried across a loop and a set of
  length 0 gives no fact that the next `set_insert` is fresh. So no contract pins a non-empty `dedup_pick` result:
  "nonempty single source implies a kept index (or truncation at cap 0)" was tried with loop invariants and
  rejected (`invariant_preserved`, counterexample with `fresh == false` on an empty set). The contracts alone
  would accept a result that keeps nothing. The Node-judged cases and the order and tool-set mutants check
  membership behavior.
- LMAPEZ-C2 and LMAPBF-G1. Dedup returns a status-prefixed vector. Both lanes accumulate kept indices and
  copy them after the prefix is known.
- LG20-L1. Floating-point offset normalization remains in the host.
- LGLLVM6-V1 / LMAPFB-P1 and LMAPEK-P1 apply to the `Vec<String>` input shape (the entry scan would use
  LG-LLVM-DEBT-3). No smoke cell reached 1.5x, including the byte-walk cell (LMAPEV-P1, LMAPEP-P1 family).
  Smoke ratios are not counted numbers.
- LMAPEZ-C1 / LGCF-L1. Dedup checks source ends at runtime, with no per-string runtime contract.
  LMAPEU-J1 is covered by the Node oracle.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.0-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | dedup_pick L | 0.989 (0.971-1.009) | noise band (under median) |
| rs/rust | has_link L | 0.834 (0.805-0.843) | at or under hand |
| rs/rust | apply_verdict M | 0.922 (0.878-0.994) | at or under hand |
| rs/llvm | dedup_pick L | 0.870 (0.857-0.914) | at or under hand |
| rs/llvm | has_link L | 1.186 (1.172-1.234) | over hand in every run |
| rs/llvm | apply_verdict M | 0.984 (0.921-1.004) | noise band (under median) |
