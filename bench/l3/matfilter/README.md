# LMAP-HL · Work material filters and placement

Source pinned to Lair `6e7cbdaa`. The judge asserts the selected
`src/renderer/work-materials.ts` and `src/shared/file-types.ts` lines before
evaluating the TypeScript expressions with small host stubs. The input fields
follow `SessionFileItem` in `src/shared/contracts.ts` at the same commit.

| Lair lines | Entries | TS behaviour |
| --- | --- | --- |
| 316, 457–461 | `base_filter`, `search_filter_codes` | Intent. Defaults are empty source and kind, with broken items visible. Search selects source for attachment/result and file kind for image. The host owns the query field. |
| 434–450, 463 | `kind_matches`, `filtering`, `visible_indexes`, `search_key` | Intent. Inactive filtering selects every base index. A current server list uses kind alone. An absent or stale server list uses kind and the **untrimmed** name query. Selection preserves order and duplicates. JS Unicode trim is KD-1. |
| 487–549 | `bucket_of`, `placeholder_needed`, `last_fields_applied`, `group_shown` | Intent. Pending and queue take precedence. In turn mode an active last turn can get a placeholder when filters are off. An existing or synthesized last-turn group takes the last-turn fields when filters are off. Only the first ordered turn may be empty. For pending and queue, the host emits a group only when it has items. |
| 47, 551–564 | `problem_code` | Intent. Explicit denial wins. An unavailable item with a note is denied unless explicitly missing. Missing active results with a turn status are preparing. An available non-SVG image is unsupported only above 20 MiB with a known size. |
| 584–588 | `relative_in` | Intent. Strip trailing separators from the root and require a case-sensitive prefix with a separator boundary. Return the suffix with backslashes replaced by slashes. Empty bases return empty. The operation is lexical and preserves repeated separators and dot components. |
| 590–597 | `version_eligible`, `version_key` | Intent. Eligible files are available, non-generated results with a nonempty turn ID and an added or modified change. The host obtains the session root, calls `relative_in` and treats an empty relative path as undefined. The key joins the original folder, relative path and turn ID with newlines. |

The host supplies the current server-list decision and the selected arrays.
For the name scan it supplies NFC names and an NFC, untrimmed query. The search
key and filtering entries accept the original query. The host owns DOM,
fetch/tickets, labels, `active(status)`, `sessionRoot`, group identities, the
grouping map and sorting with `localeCompare`.

## Codes and shape

- Filter kind uses 0 empty, 1 attachment, 2 result, 3 image. Filter results
  use these same codes for source and kind. Item kind uses 0 attachment,
  1 result.
- Via uses 1 pending, 2 queue, any other value for ordinary placement.
  Bucket results use 0 pending, 1 queue, 2 turn, 3 file.
- Problem input uses 0 other/none, 1 denied, 2 missing. Output uses 0 empty,
  1 preparing, 2 denied, 3 missing, 4 unsupported. Pass a whole byte count
  and a separate size-presence flag.
- Change uses 0 none, 1 added, 2 modified. The turn ID flag represents a
  nonempty ID. Group positions and counts are nonnegative.

The complete `bench/l3/filetypes` implementation is copied unchanged at
the start of `root.pruv` and `hand/matfilter.rs`, including the private
callees of `file_ext`, `file_kind` and `matches_file_name`.
Port code uses explicit scalar inputs instead of global state, one index
vector for filtering, and one builder per assembled string. Relative paths
scan the root suffix, compare the prefix, and scan the relative suffix once,
appending borrowed spans. The relative path work is linear in input bytes.
The index loop visits each item once. The inherited byte substring search
has worst-case work proportional to name bytes times query bytes per name.

## Known differences

| Row | Class | Lair behaviour and spec judge |
| --- | --- | --- |
| KD-1 | Accident | JS trim handles Unicode whitespace. The spec trims only ASCII space and bytes 9–13 for filtering and search keys. The local name query stays untrimmed. |
| KD-2 | Accident | JS extension and name matching use Unicode lowercase. The copied filetypes spec lowercases ASCII only after host NFC for name matching. |
| KD-3 | Bug | The original extension table can return inherited object properties for names such as `x.constructor`. The copied filetypes spec returns `other`. |

The judge computes both pinned and spec answers, reports their differing
case count, and requires exact spec answers on every case.

## Run

From the repository root, with Python 3, Node, rustc, clang and an existing
`pruvc` (`PRUVC_RS` can point to it):

```sh
python3 bench/l3/matfilter/run.py --only cases --lair-copy DIR
python3 bench/l3/matfilter/run.py --only cases --hand-only --lair-copy DIR
python3 bench/l3/matfilter/run.py --only mutants --lair-copy DIR
python3 bench/l3/matfilter/run.py --only perf
```

`DIR` is a plain folder with `src/renderer/work-materials.ts` and
`src/shared/file-types.ts` from the pinned commit at those relative paths.
Omitting it reads the pinned files with `git show` from the local Lair repo.
The driver checks ordered function names and uses a temporary directory
inside this bundle. The 18 mutations target filter defaults, kind and query
routing, server-list matching, group placement and visibility, missing and
oversize precedence, path separators and version rules. Each must fail
verification or disagree with the judge. Perf alternates hand and Pruv
order every round and reports median ratios for a filtered 100,000-item
`visible_indexes` scan and 100,000 calls to `relative_in`.

## Gap rows

- LG-19 keeps NFC on the host. LMAPDR-G1 keeps locale ordering on the host.
- LGCF-E1 / LMAPGS-E1 limit contracts that would call the copied loop-based
  name classifiers and matcher. Cases cover image and filename semantics.
  The visible-index contract pins the empty-query, no-kind case and proves
  range and order. The relative path contract pins the empty-root case and
  exact result length for a valid separator prefix.
- LMAPHE-S1 records the native `u8`/ `usize` hand walk and Pruv byte/index
  representation. LMAPGH-P1 / LMAPGE-P1 apply to the name length precondition
  required by the unchanged matcher. Its runtime cost is unmeasured.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 15.0-18.0 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | visible_indexes L: median | 1.180 (1.157-1.198) | over hand in every run |
| rs/rust | relative_in M: median | 1.049 (1.044-1.053) | over hand in every run |
| rs/llvm | visible_indexes L: median | 0.950 (0.931-0.980) | at or under hand |
| rs/llvm | relative_in M: median | 1.102 (1.099-1.113) | over hand in every run |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 3.5-3.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | visible_indexes L: median | 1.174 (1.149-1.182) | over hand in every run |
| rs/rust | relative_in M: median | 1.050 (1.047-1.071) | over hand in every run |
| rs/llvm | visible_indexes L: median | 0.983 (0.972-1.374) | noise band (under median) |
| rs/llvm | relative_in M: median | 1.096 (1.088-1.357) | over hand in every run |
