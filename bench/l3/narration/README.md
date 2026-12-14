# Turn narration

Shadow port of all six exports and the private logic in Lair
`src/logic/narration.ts` at **83dad069e**. This extends the LMAP-ACX
progress scanner. The body-only paths from `src/logic/reply-blocks.ts`
live in the same module, with lexical helpers adapted from LMAP-ADQ.
No changes are needed in Lair.

## Reproduce

Run here with Python 3, Node with stripTypeScriptTypes (tested on 26.4),
rustc, LLVM 22 clang and the verified release compiler.

```sh
PRUVC=/absolute/path/to/pruvc LAIR_REPO=/absolute/path/to/lair python3 run.py --smoke
```

Omit `--smoke` for correctness alone. Defaults are the current checkout's
`pruvc-rs/target/release/pruvc` and `~/Projects/lair`. Set CLANG to override
the LLVM compiler. The script works under ignored `work/`, archives the
pinned sources with git, runs the unmodified TS decisions under Node and
verifies `root.pruv` with `--emit rs --also-llvm`. The Rust harness links
against the hand code, generated Rust and LLVM bindings in separate runs.
No Cargo build, private account or production data is needed.

Each lane must match **11,634 rows** individually by SHA-256. The
newline-terminated stream hash for TS, hand, rust and llvm is
`0ae3881e3762cba8b046f1186c01c7c7a9be6754c134c7021f15ae231b8da500`.

| Rows | Synthetic inputs, each with growing and streaming both off and both on |
| ---: | --- |
| 4 | Full fixture and old turn missing optional fields and reply |
| 6,290 | All 3,129 generated and 16 fixed LMAP-ACX texts, now judged with JS whitespace |
| 300 | Five statuses, five rule shapes, six replies |
| 480 | Asking titles, kinds, asksUser tri-state and note links |
| 72 | Approval kinds, item links and explicit or missing asking flags |
| 396 | Group preference, legacy tools, duplicate IDs, title fallback, truncation and progress-only notes |
| 34 | Four-line and 400 UTF-16-unit boundaries, Korean, emoji and combining marks |
| 1,504 | Block permutations, delimiter and plan prefixes, fences, bullets, CRLF and Unicode |
| 142 | Consecutive scalar prefixes of a streaming turn |
| 2,400 | Seeded mixed reply blocks and note groups |
| 6 | 65,536 newlines, and 32 tools against 64 approvals with and without a final match |
| 6 | Long UTF-8 replies, markers and many lines |

The first fixture builds on runend. The oracle asserts field presence
against the pinned Turn, its four base interfaces, AppliedRules, RuleFile,
Activity and Approval. The all-fields stress record combines optional
fields that may originate in different engines. The old inputs exercise
the read path directly. No migration or storage code runs.

## Boundary

* `root.pruv` contains 1,968 product lines and uses zero trusted host lines.
  `hand/narration.rs` is the independent shape reference. The 176-line
  `harness.rs` only decodes, calls, encodes and times. There is no TS output
  in the product inputs. The oracle removes imports and export keywords,
  isolates the two module-local scans and strips types.
* Each row observes split body, progress and end flag, stripped text,
  visible reply, completed reply body, narration switch, fold decision
  at every activity index, every TurnDisplay field (including optional
  presence, note IDs and truncation) and the joined display text.
* Activity identity is its index in the turn. IDs are used for tool
  links and the folded set. Missing arrays decode as empty. Missing
  detail, reply and falsey flags use their empty defaults. Optional
  noteId, itemId, narration and asksUser preserve absence.
* `visible_reply` stops at the first eligible delimiter and removes
  plan marks. `split_reply_body` reads every eligible block, keeping
  report lead lines, trailing prose and plan marks. Narration never
  consumes suggestions, report payloads or memory candidates, so the
  reader computes their extents without building those collections.
* Valid Unicode texts are borrowed UTF-8 strings, up to 1 GiB each, with
  at most 1,000,000 activities. Aggregate outputs must fit the Pruv
  collection bound. Byte spans are cut at scalar boundaries. JS lengths
  for folding, delimiter junk, chips and report leads count UTF-16 units.
  No UTF-16 arrays or replacement oracle are used. Lone surrogates are
  outside the input domain. The former ASCII-only exception is removed.

## Comparison to hand Rust

The checker pairs 15 type declarations and 96 functions, comparing type
members and per-function loop, capacity and push counts. The table gives
the source review of types, ownership, iteration and allocation sites.
Zero is local to the named function. Intrinsic calls and iterator loops
are compared by operation. Proof bounds, UTF-8 guards and ABI conversions
are excluded. G1 affects four signatures and their callers transitively.

| Functions | Hand structure | Local diff |
| --- | --- | --- |
| space_at, space_before, trim_start, trim_end, is_blank, has_byte | Borrowed byte reads, JS whitespace widths and bounded scans | 0 |
| separator_cell, is_separator, fence, is_list, is_mark, punct_len | Borrowed ranges, nested cell scans and optional fence | 0 |
| piece, split_inline, line_end, scan | Item variants, moved vector, line and punctuation scans | 0 |
| span_ok, span_of, blank_item, blank_line, is_progress, is_hidden | Copied Item and optional byte span, no allocation | 0 |
| join_lines | Two passes and one reserved string | G1 |
| body_of | Blank-run scan, kept Item vector, join | G1 |
| ends_of, progress_of | Reverse flag search or forward vector of nonblank strings | G1 |
| slow_split, strip_markers | One scan vector, then borrowed consumers, marker-free strip returns early | 0, calls G1 |
| is_word, lower, char_len, units | Byte classification and UTF-16 length scan | 0 |
| part, tail, skip_space, trim_right, trim, is_open | Borrowed text views and fence test | 0 |
| eq_at, eq_at_ci, is_prefix_of | Byte comparisons without allocation | 0 |
| delim_text, delim_name, delim_at, junk_end, name_start, word_end, delimiter_of, is_delimiter_prefix | Enum and static literals, bounded junk and word scans | 0 |
| fence_of, fence_after, is_plan_mark, is_plan_prefix | Optional BlockFence, run scan and prefix tests | 0 |
| bullet_len, number_end, chip_bullet_end, open_quote_len, close_quote_len, is_heading | Scalar byte lengths and prefix scans | 0 |
| br_end, without_br | Optional offset, one reserved replacement string | 0 |
| field_at, label_words, label_word, bold_end, around_bold, colon_end, label_in, label_end, report_bullet_end | Enum, static heading words, optional offsets | 0 |
| is_terminator, candidate_word_end, candidate_bullet_len, until_end, has_candidate_prefix | Borrowed scanner, optional time and content checks | 0 |
| needs_scan, split_progress | Whitespace-only exit, single trailing marker or ordinary body, owned split | 0, fallback calls G1 |
| raw_line, next_block | Borrowed CRLF lines and next boundary with fence state | 0 |
| without_plan_marks, visible_reply | Kept-line builder, optional normalized prefix, owned result | 0 |
| heading, read_chip, classify_chip, extent | Borrowed tests, Chip flags, two lead offsets, temporary text only on angle bracket candidates | 0 |
| split_reply_body | Next boundary lookahead, one reserved output truncated in place | 0 |
| narration_on, note_text, asks_user | Flag, borrowed title or detail, short-circuit approval scan | 0 |
| folds_as_progress | Borrowed turn and index, one bounded tool group scan | 0, calls G1 |
| first_line, latest, recent | First eligible line or owned copy of last progress | 0, recent calls G1 |
| split_content, turn_display | Plain text borrowed directly, two activity passes, borrowed ID set, moved note and split fields | 0, calls G1 |
| display_text | Borrowed display, one joined output builder | 0 |

**SHADOW-NARR-G1**. Rust accepts `&[Item]`. Pruv rejects `[Item]` for
a payload enum. The existing LMAP-ACX consumers borrow the entire
`Vec<Item>` without copying. The repro preserves the missing signature
and the exact diagnostic. Both commands should fail at line 2.

```sh
"$PRUVC" gaps/items.pruv --emit rs -o work/probe.rs
"$PRUVC" gaps/items.pruv --emit ll -o work/probe.ll
```

**SHADOW-NARR-G2**. A proposed optimization would collect borrowed IDs
of question and elicitation approvals once per turn. Both backends reject
the helper returning a set borrowed from a Turn. The executable reference
and port keep the same short-circuit approval scan. This is an optimization
gap, separate from the four slice differences. Reproduce the line 3 error
by substituting `gaps/question_ids.pruv` in the commands above.

The current group scan can inspect N tools against M approvals in O(NM).
The judge calls the public fold entry separately per activity to observe
every answer. This adds repeated input checks and LLVM conversions outside
the product turn traversal. Serialized activities have distinct identity
even when their IDs repeat. Reusing a single JS object reference at two
indices is outside this model. The slow scanner stores items proportional
to line and inline piece count. The byte limit is a proof bound, not a
memory guarantee for a large dense input.

## Smoke, loaded

Mac, ten alternating pairs per backend, 5,000 calls per sample on the
first full fixture. Ratio is median paired time divided by hand time.
Only paths with zero local and transitive differences were timed. The
display is prepared before timing. Public entry checks and binding costs
are included. No cell reached the 1.5x flag threshold.

| Entry | Rust | LLVM |
| --- | ---: | ---: |
| visible_reply | 0.926x | 0.578x |
| split_reply_body | 0.869x | 0.900x |
| display_text | 0.975x | 1.250x |
