# Sync owner home pick and owner stamps

This LMAP-NS piece ports the pure decisions of Lair `src/backend/sync-owner.ts` at commit `ec8f9b03` (read only, via
`git show`). Pinned lines: `transferSyncOwner` 19-36 and `stampSyncOwners` 48-59. The Node judge asserts each copied line
against the Lair copy, then runs the real TypeScript (types stripped) with fake `within` / deps and compares every entry.

Host (not ported): `within(project.path, target)` (path semantics), spreading and `delete` of the session / sync
objects, `saveHead`, `forgetPlan`, `changed`, the session iteration, the `temporary` / `terminal` skips and the flag
computation (owner / previous / name compares on strings). `previous` undefined equals owner undefined, handled by the
host flag.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `home_pick(within, lens) -> i64` | `within[i]` is 1 when project i contains the target (host), `lens[i]` is its path length in UTF-16 units (host, KD-2). Result is the index of the deepest flagged project, the first one on ties, `-1` when none. One strict-`>` scan equals `filter(...).sort(by length desc)[0]` because the sort is stable. |
| `stamp_verdict(...6 flags) -> i64` | Host flags for one session; result 1 means stamp (save a head), 0 means skip. Equals the two `continue` guards of lines 52-53. |
| `stamp_batch(...6 flag arrays) -> Vec<i64>` | The same verdict for every session, one per element. |

Hand Rust walks `usize` indices and never widens to `i64` (LMAPHE-S1). Entry requires are lengths only; no per-element
`forall` requires on entries.

## Known differences (KD)

- KD-1: `within` is the host's; the judge passes a deterministic fake and compares on the same results.
- KD-2: path length is UTF-16 units computed by the host (the judge uses `path.length`).
- KD-3: "first wins on ties" is judged by Node against the real stable sort (LMAPJR-V1); the proof states the strict-less
  prefix, not stability.

## Gaps cited

LMAPJR-V1 (first-max order judged by Node), LMAPKF-C1 (ensures pin the flag set and max length), LMAPJE-P1 / LMAPKR-P1 /
LMAPJP-P1 (tiny cell smoke only), LMAPKG-S1 (no `sort_by`: single scan).
