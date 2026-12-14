# Engine request text

Shadow of Lair `src/backend/engine-input.ts` at
`83dad069e3e24d5f852730adfaa91eec2cee399d`. The two entries return the localized
branch heading and the request's mode note, approved plan, prompt, context
and app tools context. The product has 333 Pruv lines and zero custom trusted
lines. No app, model, account or service starts in the harness.

## Reproduce

Use Python 3.9+, Git, tar, Node 26, rustc, clang 22 and a built pruvc.
Run from this directory. Set `CLANG` to override clang discovery.

```sh
python3 run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

The optional smoke runs after the shape checks and the full correctness run.
The driver extracts the pinned paths with git archive into an ignored temporary
directory under `work/`. Node strips TS types. The complete engine-input,
engine-text, engine-text-service, engines, wire and localized text modules run
from the archive. To avoid unrelated backend services the loader selects the
original engine ID arrays, deliveryOnlyText, DELIVERY_ONLY_LINE, restartLines
and their imports. No output text is supplied by the generator except the
request fields and callback responses.

The normal verified `--emit rs --also-llvm` build supplies the Rust code,
LLVM IR and Rust bindings. The harness encodes each optional string as
`-` for absent or `s` followed by UTF-8 hex for present, including empty.
Each row contains the heading and the five output fields. All 5,444 synthetic
rows must agree by SHA-256 per row and exact bytes for the entire stream.
The expected digest including the final LF is
`f363a99319490dd674b04b8b2fb2eb4c794973199802a94d8836712eaad0ccf7`.

## Boundary and coverage

* Inputs project fields visible to the module. Prior turns hold ID and
  optional plan text. Parent and handoff use the session ID and optional text.
  Delivery retains object presence independently from its optional text.
  Settings assistant presence is a boolean. Missing tools and folders read
  as empty slices. Attachment identity travels with each item, only length is
  read. Strings are Unicode scalar text within Pruv's length limit.
* Deps holds per-call answers. The TS oracle checks callback arguments,
  including source ID, resume thread, mode and app tools. Only appActionsOn
  has two order-dependent answers. The child and stop sites are independent.
  The selected memory, rules and output flags describe the subset returned
  by pickBlocks. Both product implementations apply that choice inline and
  write only retained output to the builder. ACP rules bypass this subset.
  Participant context contains only the answer line when present.
* Each instruction language has a full fixture and 16 single-block cases.
  Coverage includes three modes, four answer languages, all ten engine IDs,
  absent and unknown engines, eight block subsets, empty and missing rules,
  parent origin, both action gates, restart tool name and duplicates, and
  counts through 1,024 attachments. Old inputs include the pre-folder shape
  (12aaad4ea), absent optional turn data and delivery with and without inline
  text (format 49, store-turn-details.ts).
* Plan tests include missing and duplicate IDs, empty approved text, revision
  precedence, either heading at offset zero or after two LF bytes, invalid
  separators, repeated headings, every JS trim character, U+0085, NUL,
  emoji, Korean and long multiline text. Matching at UTF-8 byte boundaries
  gives the same suffix as the JS UTF-16 expression for scalar text.
  A whitespace-only prompt can trigger the restart line while remaining
  the literal prompt. An empty prompt can select the delivery fallback.

## Product shape

The table gives the Pruv and hand Rust source lines. All 13 types and 24
functions match in layout, ownership, loops and allocation sites. The runner
also compares declarations, signatures and operation counts. A builder
append may grow the destination. No context block needs a temporary string.

| Function | Pruv / Rust | Shared structure | Diff |
| --- | --- | --- | ---: |
| space_at | 27 / 80 | Borrow text, inspect up to three u8 values, return width | 0 |
| space_before | 48 / 105 | Same in reverse | 0 |
| trim_start | 69 / 129 | One forward while over a borrowed range | 0 |
| trim_end | 84 / 140 | One reverse while over a borrowed range | 0 |
| part | 100 / 151 | Checked borrowed range or empty view | 0 |
| trim | 108 / 154 | Two offsets and one borrowed range | 0 |
| branch_extra_head | 113 / 159 | Select a static literal | 0 |
| engine_text | 118 / 166 | Select one of two borrowed texts | 0 |
| mode_note | 123 / 173 | Mode match, optional owned localized text | 0 |
| plan_extra | 131 / 181 | One forward byte loop, two static heads, borrowed suffix | 0 |
| find_plan | 148 / 200 | Borrow slice and optional key, first matching index in one loop | 0 |
| approved_plan | 161 / 213 | Copy the matched text once for the returned field | 0 |
| has_delivery | 168 / 222 | Borrow turn, test presence | 0 |
| build_prompt | 173 / 226 | Borrow plans, one selected output builder or direct copy | 0 |
| separator | 203 / 288 | Conditional double LF on mutable output | 0 |
| block | 207 / 294 | Borrow optional text, skip empty, append | 0 |
| relocation_notice | 216 / 303 | Append paths and localized fragments in place | 0 |
| folder_lines | 227 / 318 | One folder loop, comma separator, selected output path | 0 |
| child_line | 249 / 342 | Append borrowed parent ID and selected suffix | 0 |
| answer_line | 257 / 353 | Borrow answer, select changed/current and append | 0 |
| restart_lines | 269 / 382 | One tool scan, up to two appends, stop at first match | 0 |
| temporary_reattach | 285 / 398 | Format usize directly into output | 0 |
| is_acp | 292 / 405 | Six comparisons on borrowed text | 0 |
| engine_request_text | 297 / 414 | Borrow records and slices, one context builder, optional ACP rules copy, move outputs | 0 |

The generated LLVM host binding materializes temporary views of nested
vectors such as session.turns. This adapter cost is included in smoke timing
and is outside the product source comparison.

## Smoke, loaded

On macOS arm64 the first full Korean case took 1.016x hand time for Rust
and 1.114x for LLVM. Neither reached 1.5x. These are paired medians of
ten alternating pairs per backend, 10,000 calls per sample with result
drop and host entry checks included. Input parsing and serialization are
outside the timer. Other builds were running. These numbers describe one
fixture and do not measure the Lair service.
