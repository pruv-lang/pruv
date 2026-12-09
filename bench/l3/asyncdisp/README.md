# asyncdisp: the screen text of an async question reply (LMAP-XI)

Lair `dc75b4738` `src/shared/async-reply.ts` lines 41-96: `parseAsyncReply`, `answerLines`, `asyncReplyDisplay`, with `OPEN` / `CLOSE` / `ITEM_KIND` (6-8) and the message `asyncQuestion.answerLine` (`src/shared/i18n/async-question.ts` 13 and 33, filled by `fill` in `src/shared/i18n/core.ts` 98-101). `bench/l3/asyncreply` lists these three as not ported.

## Entries

- `parse_async_reply(text: str) -> Option<Vec<Row>>`, `Row { question: String, answer: String, item_id: Option<String>, index: Option<usize> }`
- `async_reply_display(text: str, lang: Lang) -> String`, `Lang { Ko, En }`

The host keeps `uiLanguage()` (it passes `lang`) and the `typeof text !== 'string'` guards.

## Copied code

- `bench/l3/jsonredact/root.pruv` from line 379 up to the string writer: `quoted_ok`, `token_ok`, the tape walk, `has_escape`, `hex_value`, `hex4`, `decode`.
- `bench/l3/jsonredact/hand/jsonredact.rs` 19-141 (tape reader) and 416-469 (`body`, `has_escape`, `hex4`, `decode`). The hand reader also stops at 1048576 records, the pkgs/json limit.
- Packages `bench/l3/pkgs/json`, `lex`, `parse` (`pruv.json`).

## Shape

- One byte test for the full JS white space set (`space_len`), used by `trim_start` / `trim_end`.
- Object members are walked once, keeping the last `answer` / `question` / `questionItemId` value. No map.
- `Number.isInteger` is an exact integer test on the number token text, with no float.
- `split('\n\n').map(..).join('\n\n')` is one pass that copies the unchanged runs into one buffer.
- Pruv only: char boundary tests before a cut, range guards before pushes, and a `let found: Option<Row>` local so the `match` moves the row (a `match` on the call result clones it).

## Known differences (judged by the spec lane of `judge.mjs`)

- KD-1: JSON nested deeper than 128, longer than 16 MiB or with more than 1048576 values is not read (the paragraph stays as written); JS reads it.
- KD-2 (domain): a lone surrogate escape decodes to U+FFFD.
- KD-3: `index` is read exactly up to 2^53 - 1. Past that, or where JS rounds a fraction to an integer, the port leaves `itemId` / `index` out.

## Run

```sh
python3 run.py                      # structure, cases (rs/rust and rs/llvm), mutants
python3 run.py --only perf --rounds 9
```

`--lair-copy DIR` reads the pinned Lair files from a folder; `--cells-file F` takes perf inputs saved from `node judge.mjs --print-cells`. `PRUVC_RS` names the compiler.
