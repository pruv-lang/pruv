# vt

A headless terminal, written in Pruv: the parts of `@xterm/headless` 6.0.0 (with `addon-serialize` 0.14.0 and
`addon-unicode11` 0.9.0) that Lair's session model uses. Add the package as a dependency named `vt` and `mod vt;` to the
root.

## Use

| Call | Does |
| --- | --- |
| `term::new_terminal(cols, rows, codex)` | a terminal; sizes are clamped to 2..1000 by 1..500; `codex` turns on the OSC 9 signals |
| `input::step(inout t, data, at)` | reads program output from `at` until `data` is used up or an event needs the caller; returns `Step { at, event }` |
| `term::set_size(inout t, cols, rows)` | resize, with reflow of soft-wrapped lines |
| `term::set_color(inout t, slot, rgb)` | a colour that colour queries answer with |
| `serialize::serialize(t, cap, live, inout out)` | the screen and history as terminal output, at most `cap` bytes (4..64 MiB); returns the history lines written, or -1 |
| `term::mode_value`, `line_count`, `base_line`, `cursor_x`, `cursor_y`, `line_is_wrapped`, `line_text` | mode and row queries |

The events of `step` are `term::REPLY` (send `t.reply` to the program), `term::TITLE` (`t.title` changed),
`term::NOTIFY_DONE` and `term::NOTIFY_ASKING` (codex), and `term::DONE` when the input is used up. Input may be split
anywhere, inside a UTF-8 character or an escape sequence.

`serialize` writes what the xterm.js addon writes, then the modes that restore a session, then `ESC[0m`. With `live` the
current style and the unfinished escape sequence follow, for a reader that goes on reading the output.

## Bounds

Scrollback is 1000 lines. An answer buffer holds 1 MiB (later queries in the same step go unanswered), a title 600
bytes, an unfinished sequence kept for a snapshot 65536 UTF-16 units, an OSC payload 65536 bytes (a longer command is
ignored), one cell 32 code points and the combined characters of the normal and of the alternate screen 16 MiB each
(when they do not fit, about the newest 12 MiB stay and the oldest lines lose theirs first). Decomposed Hangul in every
cell of the largest buffer fits. The store of a screen stays within 2 MiB or twice what its last compaction kept.

## Proved

No input, split, size or call order makes the code index out of bounds, overflow or panic. The serialized text is at
most `cap` bytes.

## Tested only

That the screen, answers and serialized text are the ones xterm.js produces is checked by `tests/vt/` (fixed cases,
seeded random and hostile input, each case also split into pieces, and the width of every code point). That the same
input split differently gives the same result, and that the text ends in a reset, is checked there and by
`tests/runtime/b9_vt`, not proved.

## Differences from xterm.js

- Columns are limited to 2..1000 and rows to 1..500.
- An OSC payload over 65536 bytes is ignored. A cell keeps at most 32 code points, and a mark that does not fit the
  combined character store is dropped.
- The cursor column never passes the right margin. In xterm.js a zero width character printed alone at the margin does,
  and a second one wraps.
- Narrowing the alternate screen drops the cells right of the new width. xterm.js keeps them hidden and serializes them.
- A row that holds nothing before a soft-wrapped one is erased from its first column. The addon moves one column there
  and leaves the `-` it forced the wrap with.
- With the alternate screen active, the normal screen's text ends in the pen `?1049h` saved (the one `?1049l` brings
  back), not in the current pen; the alternate screen is cleared to the default style before its text, its trailing
  rows that hold only a background are written, a soft-wrapped row that starts with no character keeps its wrap (not
  after a row ending in a lone mark or in a wide character cut by narrowing), and a cursor waiting to wrap is restored
  by writing the last character of its row again. With the addon's output a reader gets another screen, saved pen or
  cursor.
- A cursor waiting to wrap is otherwise restored in the last column, as with the addon: on the normal screen when it is
  not where the text ends, with a scroll region set, and on the alternate screen when its row no longer ends in a
  character. With origin mode and no region the reader's cursor ends at home: `?6h` is written after the cursor moves.
- An alternate screen entered after the terminal lost rows has no history. xterm.js keeps the old height as hidden
  scrollback.
- A resize that makes xterm.js corrupt a reflowed line is done correctly.
- What depends on how output is split into writes is decided as if consecutive text were one write: after a wide
  character dropped at the margin with autowrap off, a combining mark stays on the character before it.
- A DEL inside a DCS string is always ignored. xterm.js keeps one that follows other payload in the same write.
- A repeat count (`CSI n b`) above what fills the whole buffer is reduced; very large insert and delete counts are
  applied once. xterm.js loops over them.
- OSC 4 slot numbers are decimal digits only. OSC 8 trims only ASCII white space.
- Some input makes xterm.js 6.0.0 throw (`CSI 1 J` with the cursor in the last column of the last row, for one); this
  package goes on.

## Sources

The behaviour follows xterm.js, and `serialize.pruv` follows its serialize addon. `width.pruv` and `charset.pruv` are
generated from its tables by `tests/vt/gen_width.js` and `gen_charsets.js`. See THIRD_PARTY_NOTICES.md.
