# turndisp (LMAP-XH)

The display text of one request, from Lair `dc75b4738` `src/logic/narration.ts` 127-239: whether the progress-marker promise
applies (`narrationOn`), whether a short note between tool calls folds into the progress line (`foldsAsProgress`, 4 lines /
400 UTF-16 units, never before a tool that asks the user), the public notes, body, `live` / `last` progress line and removed
progress lines (`turnDisplay`), and the joined text used by copy / notifications / phone summaries (`displayText`).

Entries: `turn_display(ref Turn, growing) -> Display`, `display_text(ref Display) -> String`,
`folds_as_progress(ref Turn, at) -> bool`.

Host side: reads `turn.rules?.app?.narration === true` into `narration`; absent `activity` / `approvals` are empty lists;
a note is passed as its index (the TS finds it with `indexOf`). An approval kind other than question / elicitation is `OtherKind`.

## Copied modules

| file | from | change |
| --- | --- | --- |
| `narration.pruv`, `hand/narration.rs` | `bench/l3/narration` (LMAP-AA, Lair 657ef63e; `narration.ts` splitter lines unchanged at the pin) | `scan`, `body_of`, `ends_of`, `progress_of` made `pub` (Pruv; already `pub` in hand) |
| `replyblocks.pruv`, `hand/replyblocks.rs` | `bench/l3/replyblocks` (LMAP-Z, Lair 657ef63e) | `units` made `pub`; copied, updated: `chip_block` follows `chipBlock` of dc75b4738 (a blank line between bulleted chips is skipped while fewer than 3 chips were counted, a gap followed by a non-bullet line ends the block) |

The copied modules keep their older i64-offset shapes; they are not re-shaped here.

## Known differences (the spec lane of `judge.mjs`)

- KD-1: `trim()` / `\s` are ASCII 9..13 and 32, in the new lines too (the TS uses Unicode white space).
- KD-2: a 200-unit report cut never splits a surrogate pair.
- A reply, or an activity list, over 2^30 gives an empty display; a note text over 2^30 is skipped (outside the judged range).

## Shape gap

A `ref str` result cannot borrow a field of a non-borrowing `ref` record parameter, and there is no `let mut` view, so
`item.detail || item.title` (hand `note_text(&Act) -> &str`) is matched at each reader, which passes the text on
(`folds_text`, `recent_text`, `push_text`, `text_is`); `turn.reply ?? ''` goes through `display_of` the same way.

## Contracts

`folds_as_progress` true implies `at` is in range; `turn_display` gives at most one note per activity item, and neither notes
nor removed progress lines when `narration` is false. The text itself is pinned by the Node judge and the mutants only.

## Run

    python3 run.py                       # structure, cases (rs/rust + rs/llvm), mutants
    python3 run.py --only perf --rounds 5
    python3 run.py --lair-copy DIR       # DIR holds the pinned src/ tree (no Lair repo)
