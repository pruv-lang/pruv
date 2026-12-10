# LMAP-ACP · Work material filters and placement

Source pinned to Lair `dc75b4738`: 147 judged lines of
`src/renderer/work-materials.ts` and `src/shared/file-types.ts`. `run.py` cuts
them by line number, checks each range's sha256 and hands the cut text to the
judge, which evaluates the TypeScript with small host stubs. No Lair source
line is kept in this folder; the extension list for the cases is read from the
cut kind table. The TS names judged from file-types.ts are `fileExt`,
`fileKind`, `normalizeQuery` and `matchesFileName`.

| Lair lines | Entries | TS behaviour |
| --- | --- | --- |
| 316, 457–461 | `base_filter`, `search_filter` | Intent. Defaults are empty source and kind, with broken items visible. Search selects source for attachment/result and file kind for image. The host owns the query field. |
| 434–450, 463 | `kind_matches`, `filtering`, `visible_indexes`, `search_key` | Intent. Inactive filtering selects every base index. A current server list uses kind alone. An absent or stale server list uses kind and the **untrimmed** name query. Selection preserves order and duplicates. JS Unicode trim is KD-1. |
| 487–549 | `bucket_of`, `placeholder_needed`, `last_fields_applied`, `group_shown` | Intent. Pending and queue take precedence. In turn mode an active last turn can get a placeholder when filters are off. An existing or synthesized last-turn group takes the last-turn fields when filters are off. Only the first ordered turn may be empty. For pending and queue, the host emits a group only when it has items. |
| 47, 551–564 | `problem_of` | Intent. Explicit denial wins. An unavailable item with a note is denied unless explicitly missing. Missing active results with a turn status are preparing. An available non-SVG image is unsupported only above 20 MiB with a known size. |
| 584–588 | `relative_in` | Intent. Strip trailing separators from the root and require a case-sensitive prefix with a separator boundary. Return the suffix with backslashes replaced by slashes. Empty bases return empty. The operation is lexical and preserves repeated separators and dot components. |
| 590–597 | `version_eligible`, `version_key` | Intent. Eligible files are available, non-generated results with a nonempty turn ID and an added or modified change. The host obtains the session root, calls `relative_in` and treats an empty relative path as undefined. The key joins the original folder, relative path and turn ID with newlines. |

The host supplies the current server-list decision and the selected arrays.
For the name scan it supplies NFC names and an NFC, untrimmed query. The search
key and filtering entries accept the original query. The host owns DOM,
fetch/tickets, labels, `active(status)`, `sessionRoot`, group identities, the
grouping map and sorting with `localeCompare`.

## Shape

Pruv follows the hand Rust fn by fn and type by type (29 functions, 12 types;
`run.py --only structure`).

- `file_kind` returns `enum FileKind` and does not allocate. A name without a
  dot is its own extension, as in `split('.').pop()`.
- `search_filter(KindFilter) -> Filter { source: SourceFilter, kind:
  Option<FileKind>, hide_broken }`.
- `visible_indexes` takes `Vec<Item { name: String, kind: ItemKind }>` and
  returns `Vec<usize>`.
- `bucket_of(Option<Via>, GroupBy) -> Bucket`; `Via` is steer, queue, pending
  or generated.
- `problem_of(Option<ItemProblem>, available, has_note, ItemKind,
  turn_running, name, Option<usize>) -> Option<Problem>`. `turn_running`
  stands for "has a turn status and it is active"; TS only uses the two
  together.
- `version_eligible(ItemKind, Option<Via>, has_turn_id, available,
  Option<Change>)`.
- Bytes are `u8`, positions `usize`. `relative_in` keeps returning an empty
  `String` for "outside", because the caller tests it with `!rel`.
- The integer codes of the judge protocol exist only in `harness.rs`.

The host supplies the current server-list decision and the selected arrays.
For the name scan it supplies NFC names and an NFC, untrimmed query. The host
owns DOM, fetch/tickets, labels, `active(status)`, `sessionRoot`, group
identities, the grouping map and sorting with `localeCompare`.

The relative path work is linear in input bytes. The index loop visits each
item once. The byte substring search has worst-case work proportional to name
bytes times query bytes per name.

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
python3 bench/l3/matfilter/run.py                      # structure, cases, perf, mutants
python3 bench/l3/matfilter/run.py --only structure
python3 bench/l3/matfilter/run.py --only cases
python3 bench/l3/matfilter/run.py --only mutants
python3 bench/l3/matfilter/run.py --only perf --rounds 5 --k 5
```

The Lair files are read with `git show` from `LAIR_REPO` (default
`~/Projects/lair`), or from `--lair-copy DIR` holding the same relative paths.

## Gap rows

- LG-19 keeps NFC on the host. LMAPDR-G1 keeps locale ordering on the host.
- LGCF-E1 / LMAPGS-E1 limit contracts that would call the loop-based name
  classifiers and matcher. Cases cover image and filename semantics.
- LMAPACP-G1: the Rust back end cannot emit a runtime `requires` that reads a
  field of a `Vec<record>` element, so the name length bound is a body check
  in `matches_file_name`, the same in the hand Rust.
- LMAPYK-G1: contracts write the whitespace and separator tests out where they
  state them over positions.

## Results

5902 cases (23 fixed boundaries), 0 unexplained differences on hand Rust and
Pruv, both back ends; 170 cases where the spec and the pinned TS differ
(KD-1..KD-3). Mutations: 21/21 killed (by the verifier or the judge).

Perf smoke, PC Linux, 2026-12-11, K=5 alternating x 5 rounds. Ratio =
Pruv / hand. Allocations per round, peak heap and max RSS are equal in every
cell.

| back end | cell | time ratio |
|---|---|---|
| rs/rust | visible_indexes, 100000 items | 1.204 |
| rs/rust | relative_in, 100000 calls | 1.031 |
| rs/llvm | visible_indexes, 100000 items | 0.933 |
| rs/llvm | relative_in, 100000 calls | 0.956 |
