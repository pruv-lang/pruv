# viewerrows (LMAP-KW, re-ported in LMAP-ACO)

This bundle ports the viewer tab and editor row decisions in Lair commit **dc75b4738**,
`src/renderer/panels/viewer.ts` lines 462–519 and 533–546. Hosts supply facts and
retain the text, keys, targets, closures, editor handles, and mode lists. For
`viewer_tab_info` and `shown_viewer_info`, the facts describe the requested tab,
including whether the editor belongs to that tab.

## Pieces and structure

The hand Rust implementation came first. The Pruv port has the same 13
functions and 16 types in the same order. `run.py` checks names, order, type
members, and each function's loops, reservations and pushes.

| Pruv functions / types | Ports (TS) | Result |
| --- | --- | --- |
| `save_info`, `file_info`, `viewer_info_of` | `viewerInfoOf` (its `ViewerTabInfo` result) | `ViewerInfo { .., save: Option<SaveInfo>, file: Option<FileInfo> }` |
| `viewer_tab_info`, `shown_viewer_info` | `viewerTabInfo`, `shownViewerInfo`; `viewerTabCount` is the `count` input | `Option<ViewerInfo>` |
| `info_line` | the `file.line` closure | `Option<i64>` |
| `kind_of_tab`, `label_choice` | `kindOfTab`, `labelOfTab` | `TabKind`, `Label` |
| `viewer_tab_rows`, `TabRow` | `viewerTabRows`, `ViewerTabRow` | one row per tab |
| `abs_from`, `modes_source`, `editor_mode`, `editor_row_of`, `EditorRow` | `editorRowOf` (its `ActiveEditorRow` result) | `EditorRow` |

Host glue, not ported: `FileTab` (the host reduces a tab to the fact records),
`currentDoc` (its presence and mode are `doc_mode`), `textDoc` (the guessed
document is `guess_mode` / `guess_markdown` / `guess_html`), `joinFolder`
(`AbsFrom::Joined` tells the host to call it).

Every Pruv function has postconditions that pin each field and each enum variant. An enum-returning function cannot be called in a
contract (GAPS LMAPYK-G1), so the properties are written out. The batch and info
entry bounds are 10,000 tabs.

## Shapes

| Field | Type |
| --- | --- |
| Kind | `TabKind { File, Tool, Source, Preview }` |
| Label (the host renders the text) | `Label { Tool, ProjectRel, Path, Name }` |
| Save | `Option<SaveInfo { busy }>` |
| File | `Option<FileInfo { source: FileSource { Files, Path }, target: Option<TargetFrom { Tab, Workspace }>, attach_busy }>` |
| Editor absolute path | `Option<AbsFrom { TabPath, Joined }>` |
| Mode | `Mode { Preview, Code, Canvas }`; absent inputs are `Option<Mode>` |
| Mode list source (`None` = `[]`) | `Option<ModesFrom { Doc, View, Guess }>` |
| Counts and positions | `usize`; Lair's `preview.active == -1` is `None` |

The harness turns these back into the integer rows the Node judge prints.
A negative requested index never reaches Pruv: the harness answers `None`.
Line numbers stay `i64` inside the `Option` because the judge feeds negatives.

## Running

Use Node with native TypeScript stripping, Python 3, Rust, the Rust Pruv compiler,
and clang for the LLVM lane. Set `PRUVC_RS` if the compiler is outside the default
checkout paths and `PRUV_CLANG` to select a matching clang when available.

```sh
python3 bench/l3/viewerrows/run.py
python3 bench/l3/viewerrows/run.py --only cases
python3 bench/l3/viewerrows/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/viewerrows/run.py --only perf --cells M,L,editor_row --k 5 --rounds 5
python3 bench/l3/viewerrows/run.py --only structure
```

Without `--lair-copy`, the judge reads the pinned commit from `$LAIR_REPO` with
`git show`. The runner cuts the two ranges by line number and checks their
sha256 before writing the judge's temporary `lair.ts`; no Lair text is stored in
this folder. Node runs the cut functions
with host fakes. Distinct marker values identify text and mode list sources.
The line test calls a single closure before and after changing the front tab.
The source copy, generated bindings, executables, and new `CARGO_TARGET_DIR`
live in a temporary directory under this benchmark and are removed on exit.

Cases sweep tab and view flags in front and background contexts, every row and
editor flag combination, line presence, index boundaries, and mode selection.
The largest judged batch has 10,000 rows. `--seed` and `--random` control the
additional random info and row cases. Fifteen fixed boundary cases are listed
in `run.py` (`FIXED`). The eleven mutants run on rs/rust after the baseline.
A mutation counts as killed on a verifier rejection or a difference from Node.

## Intent, bugs, and incidental behavior

- Intent: tool and source tabs get the minimal info record. Editor save
  requires a front tab and its writable, dirty editor. Project tabs get
  attachment state and a fallback workspace target.
- Intent: a front editor row uses its current document when present. A
  background row uses its saved document view or, for a project text file,
  a guess. A remembered tab mode overrides only Markdown and HTML guesses.
- Incidental behavior retained from Lair: an empty tab path counts as present
  for labels and editor absolute paths (nullish checks), and counts as empty
  for the outside file menu (truthiness check). The project line closure
  consults the front editor line even when it is zero, and reevaluates the
  front tab on every call.
- Bugs: the judged decision outputs showed no mismatches.

## Known differences

- `viewer_tab_rows` takes `Vec<RowFacts>` (a record slice is not an entry
  spelling, GAPS LMAPKW-G1); hand Rust takes `&[RowFacts]`.

## Results

- Cases: 199,429 per implementation on each backend (15 of them fixed), zero
  differences from Node. Mutants: 11 of 11 rejected by the rs/rust verifier.
- Perf smoke (PC Linux, 2026-12-11, K=5 alternating processes x 5 rounds,
  ratio = Pruv / hand). Max RSS is equal in every cell.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs | rs/llvm peak heap |
| --- | ---: | ---: | ---: | ---: |
| rows_M (20 tabs) | 1.03x | 1.74x | 2.0x | 5.8x |
| rows_L (10,000 tabs) | 1.00x | 1.84x | 2.0x | 5.8x |
| editor_row | 0.41x | 0.80x | none on either | none on either |

rs/rust allocations and peak heap equal hand Rust. On rs/llvm the binding
re-collects the `Vec<TabRow>` result into its own element layout (GAPS
LMAPACO-P2 / P3). Older figures measured the integer-code shape and are in git
history.
