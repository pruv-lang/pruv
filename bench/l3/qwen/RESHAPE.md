# Qwen head, tail and window import: Rust-shape reset (RUST_SHAPE_RESET §6 steps 4.3d, 4.3e)

Scope: every function of `root.pruv`, `import.pruv`, `chain.pruv`, `framing.pruv`, `entry.pruv` and `boundary.pruv`
against the hand baseline `handrust/` (serde_json, the shape cited in RUST_SHAPE_RESET §4 ABI). The hand had only
`window_import`; this step adds `handrust/src/edge.rs` (`head_import`, `tail_import`, TS `readQwenHead` / `tailInfo`
over `readEdgeLines`), so every Pruv entry has a hand counterpart. pruvc/, pruvc-rs/, SPEC.md, docs/RUST_PARITY_SPEC.md
and tests/ were not touched; `bench/l3/lib` and `bench/l3/pkgs` are unchanged (no module moved, so no shared-module
consumer runs were needed; `pkgs/turns` is called, not changed).

The JSON reader is the `pkgs/json` tape, not a serde `Value` (row J); field reads go through `pkgs/access`. That
difference is accepted here as it was for Grok.

What went:

- Byte loops the hand does not write. `framing::skip_first` and `framing::window_next` walked byte by byte (window_next
  with a 16-byte min-distance block pre-pass); both are one `find_byte` (hand `split_inclusive`, memchr).
  `chain::capacity` counts LFs with one `find_byte` per line. `chain::same_span` (a byte loop) is gone: `lookup`
  compares `ul == klen && eq_range(...)` (hand `entry.uuid == key`, one slice compare). `import::put_str` and
  `chain::put` (byte loops) are gone: `copy_range` with a `str` source.
- Allocations the hand does not make. `head_result` / `tail_result` built the text in a zero-filled exact-size array
  filled by index; they now `arr_reserve` once on an empty array and `arr_append` (hand `String::with_capacity` +
  `push_str`). `root::title_bytes` filled a zero array by a byte loop; now `arr_reserve` + `arr_append` (hand
  `as_bytes().to_vec()`).
- Copies the hand does not make. `entry` returned `Field::Value(copy(v))` / `Title::Ranked(.., copy(v))` /
  `Block::Piece(copy(x))` on an owned match binder in eight places (a second copy of every decoded field); each is now
  `move`. `read_head` (`cwd`, `title`), `tail_info` (`best`) and `stamp_of` move their owned strings instead of
  copying.
- Dead state. `read_head` / `tail_info` kept an `idle` flag nobody read; `read_head` carried an always-empty `ep` /
  `has_ep` pair into `head_result` (meta slots 8/9 stay -1 from `meta_new`, as before). `entry::array_content`
  counted ignored blocks in `seen` (never read) and matched a `Block::Veto` no function creates; both removed.
- `replay` dispatched on `event.kind` with an else-if chain; it is now `match event.kind { 0 => .., 1 => .., 3 => ..,
  9 => .., 8 => .., _ => .. }` with an inner `match` for 2 / 4 / 6 / prompt-or-answer (R-6u-8).

## 1. Structure table (§1.5 form)

| step | Pruv before (4.3c tree) | Pruv now (4.3e) | hand Rust | copies / allocations (now vs hand) |
|---|---|---|---|---|
| head lines | `edge_next` (`lines::jsonl_next`, final line only when not cut) | same | `data.split(b'\n')`, `pop()` when cut, skip empty | 0 / 0; same |
| head fields | `string_field(cwd)` then `copy(v)`; `human_text` then `copy(t)`; `idle` flag | `move v`, `move t`; no flag | `entry.get("cwd")` clone; `human_text` → `Option<String>` | 1 per field (decode) vs 1 (clone); same |
| head result | zero-filled `alloc(total)`, three `put_str` byte loops (one always empty) | `arr_reserve(total)` + two `arr_append` | `Head { cwd, first_prompt }` | 1 alloc vs 0 (host wire, row ABI) |
| tail lines | `skip_first` byte loop, then `edge_next` | `skip_first` = `find_byte`, then `edge_next` | `split(b'\n')`, `next()` when cut | 0; same |
| tail fields | `iso_of` then `copy(iso.text)`; `title_of` then `copy(text)` | `copy(iso.text)` (row 4.3d-M); `move text` | `iso(timestamp)` owned; `one_line(text)` owned | +1 copy of the 24-byte stamp (4.3d-M) |
| tail title | ranked best kept raw, `one_line` once at the end | last custom title wins (`has_title`), `one_line` once | `one_line` per custom title line | Pruv fewer (difference T1 below) |
| window lines | 16-byte min-distance pre-pass + byte loop | one `find_byte` | `split_inclusive(b'\n')` | 0; same |
| window entries | `Vec`-free event log (`Events`: 9-byte records + text buffer), sized by an LF pre-count | `Events { records: [i64] (3 words), text }` grown per object; role, title and stamp decided in the scan (`role_of`, `custom_title`) | `Vec<Slot>` of `Entry { uuid, parent, action }` | row VL |
| uuid index | arena + splitmix hash buckets sized by an LF pre-count; `put` byte loop; `same_span` byte loop | arena / slots grown per object (`arr_append` / `arr_push`); buckets linked in `resolve` after the scan; `ul == klen && eq_range` | `HashMap<&str, &Entry>`, `HashSet<&str>` | arena 1 alloc vs map; row 4.3d-H |
| chain walk | `resolve` / `lookup` | same | `current_chain` | same steps |
| replay | else-if chain on `event.kind` | `for event in events.iter()` over `Vec<Event>` (SHAPE-DIFF-15, row 419), `match event.kind` (outer and inner) | `for slot in &slots`, `match &entry.action` | same |
| collector | `pkgs/turns` st/sl/bk flat arrays | same | `Collector { VecDeque<Turn> .. }` | row VL |
| window result | wire header by `put_word` byte loops, title/model `put_str` loops, outputs copied | `store_le` / `load_le` words; `copy_range` for title/model; `publish` / `make_output` take and move | `Window { .. }` | host wire, row ABI |
| title bytes (root) | zero `alloc(len)` + byte loop | `arr_reserve` + `arr_append` | `to_vec()` | 1; same |

## 2. Differences that remain

- VL (pkgs, open): the hand's `Vec<Slot>` and `VecDeque<Turn>` hold structs with owned strings; Pruv keeps the event
  log (`import::Events`, records + text) and the `pkgs/turns` flat store.
- 4.3d-H (language since 4.3e): the hand indexes uuids with `HashMap`/`HashSet` of borrowed `&str`. Pruv maps
  (R-6e-5) take owned `String` keys only; a `[u8]` or borrowed-slice key is rejected, so the hand's
  `HashMap<&str, &Entry>` cannot be written. `chain` keeps its arena + bucket index (DB6), now grown per object and
  linked after the scan like the hand's `latest` map. Closest form; no workaround.
- 4.3d-M (language): `move iso.text` on a `let`-bound struct (`crate::time::Iso` returned by `iso_of`) is
  `type/array_alias` ("an array field cannot be moved"). TK / LB9 only covers a consuming match binder. `tail_info`
  keeps `copy(iso.text)` (24 bytes per stamped line). Closest form kept, no workaround.
- T1: the hand (and TS) run `one_line` on every custom title line; Pruv keeps the best raw title and runs `one_line`
  once. Output is the same (the last one wins either way); Pruv does less work. Kept.
- ABI: `boundary.pruv` (limits, `check_shape` / `check_output`, `put_word` / `get_word`, `wire_fail`, `wire_packet`,
  `widen`, `pack_result`) and the `ImportResult` meta words are the host boundary; the hand returns structs.
- U / L: string literals passed where the hand borrows `&'static str` stay `str` values.

## 3. Codex structure review (hand vs Pruv, per function) and what was applied

One review, Codex gpt-6.2-astra, effort high, hand `handrust/src/{lib,edge}.rs` against every Pruv function.

Applied: the dead `seen` counter and `Block::Veto` (`entry::array_content`).

Not applied in this step (bench rows, `qwen/` only; each changes several functions and the q mutants, so they did not
fit the step's time cap without unverified code):

- 4.3d-C: `chain::capacity` sizes the uuid index and `import` sizes `selected` by counting LFs first; the hand grows
  its `Vec` / `HashMap` per object line. A file of 8 MiB of bare LFs reserves far more than the hand. Grow per entry.
- 4.3d-T: `import` records title candidates as tag-2 events and picks the title in `replay`, and calls `stamp_of` on
  lines that do not need it; the hand decides the role once per line. `tail_info` keeps `best_rank` / `replaces`
  although `title_of` returns rank 1 only (the `last-title` mutant targets `replaces`).
- 4.3d-O: `boundary::publish` / `make_output` copy meta, turns and text into the output; the hand moves them.
- 4.3d-P: the hand skips a line whose first non-whitespace byte is not `{` before parsing (`lib.rs` `parse_line`);
  Pruv parses and then checks the root kind. Output is the same; Pruv does more work on non-object lines.
- 4.3d-W: `boundary::put_word` / `get_word` are byte loops; `store_le` / `load_le` are the hand form.
- Small: `human_text` looks up `provenance` twice (`access::field` then `field_is`); `title_of` looks up `subtype` even
  when `type` is not `system`; `Leaf.bad` is always false (kept: a q mutant reads it).

Behaviour notes from the review (no Pruv change):

- The hand (serde_json with `arbitrary_precision`) reads a timestamp object whose key is the escaped
  `$serde_json::private::Number` as a number. A hand-baseline artefact; TS and Pruv do not.
- At the 120-unit title cut TS can leave a lone high surrogate; Rust and Pruv drop the whole character
  (`../pkgs/RESHAPE.md`, known difference).
- 4.3d-M: Codex pointed at `grok/rpc.pruv` (`let r1 = move ck.raw; ck.raw = alloc(0, 0);`). That moves a field of a
  `let mut` struct and refills it, an allocation in place of the copy; not the hand shape, so the copy stays.

### 4.3e: bench rows C, P, W, O, T and a second Codex review

Done in 4.3e (`qwen/` only):

- 4.3d-C: `chain::capacity` removed. `Index` starts empty; `note` appends uuid / parent to the arena (`put_field`) and
  pushes a 6-word slot per object; `resolve` sizes the power-of-two heads from the slot count and links buckets after
  the scan. `selected` is `alloc(ordinal)` after the scan; `Events` starts empty and grows.
- 4.3d-P: `entry::parse_line` skips leading whitespace and returns `Skip` unless the next byte is `{`, before parsing.
- 4.3d-W: `boundary::put_word` / `get_word` are one `store_le` / `load_le` each.
- 4.3d-O: `boundary::make_output` and `import::publish` take meta, turns and text and move them.
- 4.3d-T: `entry::role_of` reads `type` once (an else-if chain over the hand's `match`), with `user_role` reading
  `provenance` once. `window_wire` takes the title from system lines in the scan (`entry::custom_title`); stamps are
  written for real user lines with text and assistant lines only. Removed: `replaces`, `last_max`, `first_present`,
  `pick_title`, `ranked`, event tags 2 and 3. `tail_info` keeps the last custom title. q mutants retargeted:
  `last-title` (`best = move text; has_title = true;`), `human-role`, `provenance`; all 12 match exactly once.
- `Events` dropped its struct invariant (it is checked at every `inout` exit and did not hold mid-loop);
  `replay` requires `len(log.records) <= 4294967295` and `window_wire` checks it once before `replay`.

Second Codex review (gpt-6.2-astra, high), hand vs every touched function. Applied:

- `human_text` stops at a non-`user` type before provenance (`edge.rs` `human_text`), sharing `user_role`.
- `window_wire` counts only parsed objects as entries (`ordinal` grows in the `Object` arm), like the hand's
  `Vec<Slot>`; blank and non-object lines no longer widen `selected`.
- `resolve` returns an inactive chain before allocating buckets when no entry can be the leaf (hand `current_chain`).

Open after 4.3e (bench, `qwen/` unless noted):

- 4.3e-D: `record_entry` joins the user prompt, writes the stamp and walks assistant parts before the chain is chosen
  and before turn linkage is known; `replay` reads answer text even when no turn is linked. The hand updates the
  model after selection and handles stamp and parts only for a linked turn (`lib.rs` 270-297). Needs the log to keep
  raw ranges and decode in `replay`.
- 4.3e-L: the leaf candidate is kept in `Index.leaf` / `role_seen` during the scan (`note`); the hand picks it in
  `current_chain`. `note` skips the parent when the uuid is empty, and `window_wire` decides the role before the
  uuid / parent (hand order: uuid, parent, role).
- 4.3e-F: `chain::put_field` decodes into an owned `str` and then appends it to the arena; the hand moves the
  parsed string. Needs a decode-into-buffer form in `lib/access` (shared; run all consumers).
- 4.3e-J: `entry::array_content` decodes each text part owned and appends; the hand collects `&str` and `join`s.
  `title_key` owns a blank title before the blank check.
- 4.3e-S: `write_stamp` turns the 24-byte `iso.text` into a `str` before the log copy (with 4.3d-M).
- Behaviour: the escaped `$serde_json::private::Number` timestamp key (hand artefact, above) also shows in
  `tail_info` `last_at`; not new in 4.3e.

## 3b. Step 4.4d: rows 4.3e-S, 4.3e-L, part of 4.3e-D

- 4.3e-S closed. `write_stamp` appends the 24 bytes of `time::iso_of` straight to the log text; `stamp_of`, the
  `Stamp` enum and its `adapter_probe` copy are gone.
- 4.3e-L closed. The leaf is chosen in `chain::resolve`, in the pass that links the buckets (the hand `latest` loop):
  `last_role.or(last_entry)` over the entries with a uuid. A slot is now 7 words (the 7th is the role bit); `Index`
  lost `leaf` / `role_seen`. The leaf's `parentUuid` defect is checked when the leaf is read, not in `note`. `note`
  still takes the role from `window_wire`, which computes it before the uuid (argument order only: both defects end
  in the same internal-invariant packet). `note` still skips `parentUuid` when the uuid is empty (the hand removes it
  from the map without decoding; nothing reads it).
- 4.3e-D partly closed. `replay` reads answer text (tag 7) and counts tools (tag 8) only for an attached turn
  (`st[1] == 1`), as the hand `if collector.attached`; the model was already updated only for a selected entry. Still
  open: `record_entry` decodes the prompt, stamps and answer parts of every entry during the scan, before the chain
  is known (the hand keeps the parsed objects and reads them only for selected entries). Needs the log to keep raw
  string ranges of `data` and decode in `replay`, or a parsed-document vector (gap VL).
- 4.3e-J and 4.3e-F stay open, one cause: there is no decode-into-buffer form of a JSON string
  (`pkgs/jstr` / `pkgs/access`), so `array_content` and `put_field` decode an owned `str` and then append it, and
  `title_key` owns a title before the blank check. Both are shared packages (every consumer reruns), not done in
  4.4d.

Codex structure comparison (one, gpt-6.2-astra high, Codex 2 account): the leaf choice, the leaf parent check and the
answer / tool gating match the hand. New rows (not changed in 4.4d):

| row | Pruv | hand | change |
|---|---|---|---|
| 4.4d-QS | an assistant stamp (tag 4) is read into a `str` even when no turn is attached | `iso(timestamp)` only `if collector.attached` | part of 4.3e-D (decode in `replay`) |
| 4.4d-QA | each answer is read from the log into an owned `str` (`read_text` / `adapter_probe`) before `answer2` | `collector.answer(text, ..)` borrows the part `&str` | lend the log span as `str` (gap 4.4c-SV: no `[u8]` to `str` view) |
| 4.4d-QC | `lookup` marks every slot of a uuid and fails on a `-2` parent of any duplicate | `latest` keeps the newest entry per uuid; only the followed entry's parent is read | split marking from the parent read; owned keys vs borrowed map keys stay gap VL |

Next (order kept in `../lib/RESHAPE.md` "Rows open after 4.4d"): Codex rows 4.3f-A, O, N, K, L, T, P, R, D, then
4.3f-B, E, F; then the OpenCode leftovers, 4.4b-SP first (checked against the TypeScript reference).

## 3c. Step 4.4u: rows 4.4d-QC, 4.3e-F, 4.3e-J

- 4.4d-QC closed. `chain::resolve` walks like the hand `current_chain`: the leaf is `last_role.or(last_entry)`, then
  `while selected.insert(uuid)` is `select` (marks every slot with this uuid, `changed` when one was new), the parent
  is read from the reached slot only, and `latest.get(parent)` is `newest` (first match in the newest-first bucket).
  `lookup`, `Hit` and `Leaf` are gone. A `-2` parent on an unfollowed duplicate no longer fails. Fixture
  `duplicate-bad-parent`: two `u` entries, the older with parent `"\ud800"`, plus a `system` entry `a` with a
  `"\udc00"` parent. Both decoders turn a lone surrogate into U+FFFD (`jstr.pruv`), so `-2` is not reachable from
  input; the fixture is a guard (the old code passed it too). Mutants `chain-filter` and `leaf-parent` were rewritten
  for the new text.
- 4.3e-F closed. `put_field` decodes with `access::string_append` straight onto the arena and truncates back on the
  8 MiB cap; `note` takes the lengths from the arena. No `pkgs/` change.
- 4.3e-J closed. `Block::Piece` carries the text node; `array_content` pushes the `plain_str` view (owned decode only
  for an escaped node), as the hand collects `&str` parts and `join`s. `title_key` checks blankness on the view and
  copies only a nonblank title (hand `as_str().filter(..)`, then `one_line`). `parse_line` now ensures `doc_strings`;
  `user_text`, `human_text`, `title_key`, `custom_title`, `title_of`, `record_entry`, `record_object` require it.
  The solver gave up on it inside the `tail_info` and `window_wire` loops, so `window_wire`'s custom title and
  `record_object` moved into `import::window_object` (returns the `Title`; `Defect` when the line fails), and
  `tail_info` reads the title before the timestamp (new row 4.4u-TO; same output, both defects fail the line).
- Still open: 4.3e-D / 4.4d-QS (scan-time decode of prompt, stamp and parts; needs raw ranges in the log or gap VL),
  4.4d-QA.

Structure, function by function against `handrust/src/lib.rs` `current_chain` (128-) and `edge.rs` `human_text` /
`tail`: leaf choice, insert-then-follow loop, cut on a missing parent, parts join over borrowed text and the blank
title filter on the borrowed value match. Differences left: 4.4u-TO, the per-entry log (4.3e-D), owned arena keys
vs borrowed map keys (gap VL).

## 3d. Step 4.4w: rows 4.4d-QA, 4.4u-TO, 4.3e-D / 4.4d-QS

- 4.4d-QA closed. `replay` lends the prompt (tag 5) and answer (tag 7) spans of `log.text` to `begin2` / `answer2`
  as `str` views (R-6g-10, `subview` of a `[u8]` as a `str` argument), and the stamp (tag 4) stays a span
  (`at_lo`, `at_n` with `at_n` 0 or 24) lent the same way; `read_text` (owned copy and UTF-8 pass in
  `adapter_probe`) is left only for the model (tag 6), which the hand also owns (`model = Some(id.clone())`).
  The proof: `write_event`, `write_text`, `write_stamp`, `record_answers`, `record_entry`, `record_object`,
  `window_object` and the `window_wire` loop keep `utf8_valid(log.text)` (appending a `str`, or the 24 ASCII bytes of
  `iso_of`, keeps a valid buffer valid), and `replay` requires it. Gap 4.4c-SV is the other direction (`str` lent
  as `[u8]`) and stays open; it does not block this row.
- New row 4.4w-CE: `replay` tests the byte at each end of a span (`char_edge`: the end, `< 128` or `>= 192`) so the
  view is on char boundaries; the hand has no test (its `&str` parts come from serde). It replaces the full UTF-8 pass
  and copy of `adapter_probe`. Closing it needs a per-record fact over `log.records` (every text record is a span
  between two appends), a quantified invariant through the whole scan.
- 4.4u-TO closed. `tail_info`'s per-object body moved into `import::tail_object` (requires `doc_strings`, returns the
  `Title`), which reads the timestamp and then the custom title as the hand `tail_import` does. Kept inline, the
  solver still gave up on `title_of`'s `doc_strings` precondition after `iso_of` (`verify_unknown`).
- 4.3e-D / 4.4d-QS still open, the function is unchanged. The hand keeps each parsed object and runs `join`, `iso`
  and the parts walk only for selected entries (`iso` and parts only `if collector.attached`). Both Pruv forms are
  blocked:
  - a vector of parsed documents: `Vec<json::JsonDocument>` is `type/foreign_owned_type` (the element holds the
    `[i64]` tape), new gap row 4.4w-VD (and a per-element `doc_strings` fact would be needed);
  - raw ranges of `data` decoded in `replay`: `time::iso_of` needs a document (no range form in `pkgs/time`, new
    row 4.4w-TR) and `jstr::decode_append` ensures no UTF-8 fact on its output, so the decoded prompt or part could
    not be lent as `str` without a run-time UTF-8 pass the hand does not make (new row 4.4w-DU). Both are package
    changes, outside this bundle; a re-parse in `replay` would be a different shape, not done.
  The stamp no longer becomes an owned `str` in `replay` (now a span), but it is still formatted during the scan.

Structure, function by function (`handrust/src/edge.rs` `tail_import`, `lib.rs` `window_import` replay / `Collector`):

| function | hand | Pruv after 4.4w | difference |
|---|---|---|---|
| `tail_info` + `tail_object` | per line: `parse_line`, `iso(timestamp)` then system/custom_title; `last_at = Some(at)`, `title = Some(one_line(..))` | same order; `last = copy(iso.text)`, title kept as `str`, `one_line` once at the end | `copy` of the 24 iso bytes (hand moves the new `String`); `one_line` after the loop (hand per title) as before |
| `replay` tag 4 | `at = iso(timestamp)` (owned `Option<String>`) only when attached | span `(at_lo, 24)` of `log.text`, no copy | iso formatted at scan time (4.4d-QS); two edge byte tests (4.4w-CE) |
| `replay` tag 5 / 7 | `begin(prompt, iso)` moves the joined `String`; `answer(text: &str, at)` borrows | `begin2` / `answer2` get `str` views of `log.text`; both copy into the turn store | prompt / parts were joined and copied into `log.text` during the scan (4.3e-D); hand `begin` moves its `String`, `begin2` copies the view (turn store layout) |
| `replay` tag 6 | `model = Some(id.clone())` | `read_text` owned copy | same ownership; `adapter_probe` adds a UTF-8 pass |
| `write_*`, `record_*` | none (serde values in `Entry`) | append to `log.text` with `utf8_valid` kept | the per-entry log itself (4.3e-D) |

## 3e. Step 4.4x: package rows 4.4w-TR, 4.4w-DU; 4.3e-D / 4.4d-QS still open

- `pkgs/time` has `iso_raw(b, lo, hi)` (hand `iso(&Value)` over raw token bytes) and `jstr::decode_append` in the
  non-scanned mode ensures `utf8_valid(out)` when `out` was valid (see `lib/RESHAPE.md`, Step 4.4x). The Qwen
  sources are unchanged; this step reruns the Qwen tests against the new packages.
- 4.3e-D / 4.4d-QS are no longer blocked by a package row but were not done here (bundle time cap). Design for the
  next step, matching the hand's scan / replay split:
  - scan (`record_entry`, `record_answers`): keep the visibility decisions read from the tape (`thought`, `text`,
    `functionCall`) and record raw ranges instead of decoded text. `doc.source` is a per-line copy with no proof
    link to `data`, so each kept raw string token (escapes intact) and the raw `timestamp` token are appended to
    `log.text`; `doc_strings` keeps `utf8_valid(log.text)` (comparable to serde allocating each string at parse);
  - replay, chosen entries only: a plain span (tape slot 5) is lent as a view; an escaped span is decoded with
    `decode_append(.., false)` into a scratch buffer lent as `str`; user parts are joined with "\n\n" and the
    blank test runs here; the stamp is `iso_raw` over the raw token, for an assistant only when `st[1] == 1`
    (hand `collector.attached`).
- Tests after 4.4x (rs/rust and rs/llvm): `test_impl.py` PASS 27/27; `q.py --count 300` (rs pairs) same 317, P1 1,
  P4 4, P5 1, unexplained 0, list same 21, P4 1; `q_mutants.py` 11 differential-killed, turn-cap
  verifier-rejected. No perf timing (structure still differs at 4.3e-D).

## 3f. Step 4.4y: rows 4.3e-D / 4.4d-QS (raw ranges decoded in replay), 4.4w-CE

- The scan no longer decodes, joins or formats. The log is `[i64]` triples only (`log.text` is gone): object
  boundary (0), dropped user (1), user stamp (3, ends a user entry), assistant stamp (4), prompt part (5), model
  (6), answer part (7), tool (8), defect (9). A token record holds the byte range of one raw JSON token in `data`
  (line start + tape span, quotes included); a stamp record with `a < 0` means no `timestamp` field.
- Scan functions follow the hand `Entry::new` / `take_parts` / `visible_parts`: `record_parts` (skip
  `thought == true`; a string `text` is kept, else an assistant's `functionCall` object counts a tool),
  `record_message`, `write_stamp`, `write_token` (`access::raw_span`), `record_entry` (user: parts then stamp;
  assistant: model, stamp, parts).
- `replay`, selected entries only: prompt parts are decoded with `jstr::decode_append(.., false)` into `prompt`
  with "\n\n" between them (hand `join`); at the user stamp record the blank test runs and, when not blank, the
  stamp is `time::iso_raw` over the raw token (`stamp`) and `begin2` gets `str` views of both. An assistant's
  stamp is formatted only when `st[1] == 1` (hand `if collector.attached`); answer parts are decoded into `piece`
  and lent to `answer2`. The model is decoded into an owned buffer and kept when not empty (hand
  `take_string` drops the empty one; `model = Some(id.clone())`).
- 4.4w-CE closed: no text spans are lent from a log any more, so `char_edge` and `read_text` are removed; the
  views are of buffers with `utf8_valid` from the non-scanned `decode_append` (4.4w-DU) and the ASCII `iso_raw`
  text (4.4w-TR).
- Proof: `replay` keeps `utf8_valid(prompt) && utf8_valid(piece) && utf8_valid(at.text)`, `parts <= pos`, and
  `at_n == 0 || (at_n == 24 && len(at.text) == 24)` (`answer2` requires a 0 or 24 byte stamp).
- Codex structure review (one round, read-only). Applied: the assistant model record moved before the stamp (the
  hand updates the model before `collector.attached` and `iso`; a stamp defect now stops after the model as
  well). Remaining differences (rows in `lib/RESHAPE.md`, Rows after 4.4y):
  - 4.4y-PW: the visibility walk of parts (`thought`, `text`, `functionCall`) runs in the scan for every object;
    the hand walks `visible_parts` in replay, for a selected user or an attached assistant only. Only the
    decoding moved to replay.
  - 4.4y-SB: `prompt` and `piece` are scratch buffers reused across entries and the model is decoded from its raw
    token; the hand allocates a `String` per part (serde), a new `String` per `join` (moved into the turn) and
    clones the model. `begin2` / `answer2` copy into the turn store (accepted, 4.4d store layout).
  - Unchanged from before: defects of a record are reported only when the object is selected (tag 9); `one_line`
    of the title runs once after the loop; the chain index is built during the scan.

| function | hand | Pruv after 4.4y | difference |
|---|---|---|---|
| `record_parts`, `record_message` | parts kept in `Action`, `visible_parts` walked in replay | walked in the scan, kept tokens recorded as ranges | 4.4y-PW |
| `write_stamp`, `stamp` | `timestamp` kept as `Value`, `iso` in replay | raw range kept, `iso_raw` in replay | none (raw bytes instead of a `Value`) |
| `record_entry` | user parts, timestamp; assistant parts, timestamp, model | user parts, stamp; assistant model, stamp, parts | record order only (replay order matches the hand) |
| `replay` user | `join("\n\n")`, blank test, `begin(prompt, iso)` | decode + join into `prompt`, blank test, `iso_raw`, `begin2` | 4.4y-SB (reused buffer) |
| `replay` assistant | model clone; if attached: `iso`, `answer` / tool per part | model decode; if attached: `iso_raw`, `answer2` / tool per part | 4.4y-SB (reused `piece`, model decoded) |

- Tests after 4.4y (rs/rust and rs/llvm): `test_impl.py` PASS 27/27; `q.py --count 300` (rs pairs) same 317,
  P1 1, P4 4, P5 1, unexplained 0, list same 21, P4 1; `q_mutants.py` 11 differential-killed, turn-cap verifier-rejected (the first mutant ran on the file before the model/stamp reorder). No perf timing (structure
  differs at 4.4y-PW, 4.4y-SB).

## 4. Results

4.4w, after the last code change (`pruvc-rs`, verified, no `--no-verify`):

| check (4.4w) | rs/rust | rs/llvm |
|---|---|---|
| `qwen/test_impl.py` (verifier + fixtures) | PASS, 27/27 | PASS, 27/27 |
| `q.py --count 300` (+21 list; `PAIRS` set to the rs pairs) | same 317, P1 1, P4 4, P5 1, unexplained 0; list same 21, P4 1 | same |
| mutants (`q_mutants.py`, 12 markers) | 11 differential-killed, turn-cap verifier-rejected | - |

No `pkgs/` change, so no consumer runs. No perf timing: the structure still differs (4.3e-D / 4.4d-QS).

4.4u, after the last code change (`pruvc-rs`, verified, no `--no-verify`):

| check (4.4u) | rs/rust | rs/llvm |
|---|---|---|
| `qwen/test_impl.py` (verifier + fixtures) | PASS, 27/27 | PASS, 27/27 |
| `q.py --count 300` (+21 list; `PAIRS` set to the rs pairs) | same 317, P1 1, P4 4, P5 1, unexplained 0; list same 21, P4 1 | same |
| mutants (`q_mutants.py`, 12 markers) | 11 differential-killed, turn-cap verifier-rejected | - |

No `pkgs/` change, so no consumer runs. No perf timing was run.

4.4d, after the last code change (`pruvc-rs`, verified, no `--no-verify`, 300 s cap per module):

| check (4.4d) | rs/rust | rs/llvm |
|---|---|---|
| `qwen/test_impl.py` (verifier + fixtures) | PASS, 26/26 | PASS, 26/26 |
| `q.py` 300 cases (+21 list; `PAIRS` set to the rs pairs) | same 316, P1 1, P4 4, P5 1, unexplained 0; list same 21, P4 1 | same |
| mutants (`q_mutants.py` has no `--check`: 12 markers found once each, then the full run) | 11 differential-killed, turn-cap verifier-rejected | - |

Consumers of `pkgs/transport` and `pkgs/turns` are in the Grok table. No perf timing was run.

After the last 4.3e code change, `rs/rust` and `rs/llvm` (hand `edge.rs` unchanged in 4.3e; its row is from 4.3d):

| check | rs/rust | rs/llvm |
|---|---|---|
| `qwen/test_impl.py` (verifier + fixtures) | PASS, 26/26 | PASS, 26/26 |
| `q.py` 300 cases (+21 list) | same 316, P1 1, P4 4, P5 1, unexplained 0; list same 21, P4 1 | same |
| hand `edge.rs` vs fixtures (21 files) | 0 differences | - |

P1 / P4 / P5 are the classes `q.py` already explains. No perf timing was run.

### Rows after 4.4zb

- Closed T1: the hand keeps the last raw custom title (`Entry::new` and `edge::tail_import` store
  `text.to_owned()`) and runs `one_line(.., 120)` once at the end, like Pruv. The structure comparison found Pruv
  still calling `one_line("")` when no title was found; `tail_info` now calls it only under `has_title` and the
  window only when the kept title is non-empty (a found title is never blank), matching the hand's `Option::map`.
- Remaining title difference: the hand copies the borrowed string with `to_owned()`, Pruv copies a plain string and
  moves an escaped one's owned decode (4.3h-O class). Not measured: other qwen structure rows are open.

### Rows after L-gaps 15

- 4.4y-PW: the language half is closed (per-element `p(docs[k])` facts reach a `vec_get` call argument, R-6e-3).
  The parts walk still runs in the scan: keeping the parsed documents needs moving the matched
  `JsonParse::Parsed(doc)` binder into a `Vec`, which is new language row LG15-MB. No qwen code changed.

### Rows after L-gaps 16

- LG15-MB is closed (SPEC R-6e-12b): a struct binder of a consuming match such as `JsonParse::Parsed(doc)` can be
  moved whole into a `Vec`. The 4.4y-PW bench half (keep the parsed documents instead of walking parts in the scan)
  is unblocked but not done; no qwen code changed.

### Rows after 4.4zf

- 4.4y-PW bench half is done in `import.pruv`. The scan keeps each real user and assistant document whole
  (`vec_push(move docs, move d)`, R-6e-12b) and logs one 4-word `Event` (tag, ordinal, line start, document index)
  per object or dropped user. `replay` walks `parts` only for the selected user (`user_entry`: visible text parts
  joined with `"\n\n"`, blank test, then `begin2`) and for an assistant while a turn is attached (`answer_parts`:
  text → `answer2`, otherwise an object `functionCall` → `tool`). This matches the hand's `take_parts` /
  `visible_parts` in replay. `write_token`, `record_parts`, `record_message`, `write_stamp`, `record_entry`,
  `record_object`, `stamp` and `window_object` are removed. The generated Rust moves the document into the `Vec`
  (no clone) and passes `&docs[c]` to the calls. Both verifiers pass. No language gap was found.
- Accepted differences after the structure review:
  - The `[i64]` event log stands in for the hand's `Vec<Slot>`. `event.a` and `event.c` keep their run-time range
    checks.
  - The kept value is the whole parsed line (source bytes and tape), not the extracted fields. The tape has no
    owned tree that unused fields could be dropped from.
  - `model`, `timestamp` and `message` are looked up in replay instead of in the scan. For a tool part, `thought`,
    `text` and `functionCall` are looked up one by one (linear tape member scans against the hand's `Map::get`;
    access class). The assistant arm calls `vec_get` several times.
  - The model is copied out with `string_field` when selected (run-time UTF-8 check, 4.4ze class). The hand moves
    a `String` in the scan and clones it when selected.
  - Text parts are decoded with `decode_append` into the reused `prompt` / `piece` buffers instead of borrowed
    `&str` values (4.3e-D / 4.4y class, buffers 4.4y-SB).
  - Defects are now found only on the walked path (selected user, attached assistant).
  - Existing rows that this change does not touch: `iso_raw` scanned a whole array or object `timestamp` token
    before it gave "unset" (time package; closed in SHAPE-DIFF-2: a token whose first byte is not `-` or a digit
    returns unset at once, as hand `iso`'s `_ => None`). An escaped custom title is made owned before its blank test
    (4.3h-O class). The escaped serde private-number key is the known hand-baseline artefact (section 3,
    behaviour notes).
- Checks after the change (L-gaps 16 compiler): `qwen/test_impl.py` PASS 27/27 on `rs/rust` and `rs/llvm`; `q.py`
  300 cases on both: same 317, P1 1, P4 4, P5 1, unexplained 0; list same 21, P4 1 (unchanged).
- Not measured: the structure difference is not zero (4.4y-SB and the rows above are still open).

## SHAPE-DIFF-2

- `pkgs/time::iso_raw` now returns unset at once for a token that is not a number or a string (first byte not
  `-`, a digit or `"`), as hand `iso` (`Number` / `String` / `_ => None`). Before, it scanned a whole array or object.
- Checks: `test_impl.py` PASS 27/27 on `rs/rust` and `rs/llvm`; `q.py --count 300` (rs pairs) same 317, P1 1, P4 4,
  P5 1, unexplained 0; list same 21, P4 1 (unchanged).
- 4.4y-SB stays open: it waits for the turn store's `Vec<Draft>` form (pkgs `turns` T7/T9/T10).

## SHAPE-DIFF-2 per-function table

Kinds as in `bench/l3/lib/RESHAPE.md` "SHAPE-DIFF-2 per-function tables" (`=`, `E` range obligation, `FIX`,
`GAP`, `NEW-GAP`, `HOST`). Draft by Codex against the hand Rust and the generated Rust; only `FIX` and `NEW-GAP` rows are
carried here, all open (SHAPE-DIFF-3).

Counts: 41 rows; `=` 1, `E` 4, `FIX` 17, `GAP` 17, `NEW-GAP` 0, `HOST` 2 (16 FIX lines in the draft).

- CLOSED (SHAPE-DIFF-3 W4, recheck SHAPE-DIFF-6) `read_head` collects `Vec<ref [u8]>` with `find_byte` and pops the cut last piece (import:93-101). Was: FIX `head_import` line walk (edge.rs:48) -> import:94 `read_head`, framing:24, lines:8: hand collects all lines into `Vec<&[u8]>` and drops the last; Pruv reads with an `i64` cursor only as far as needed; collect line ranges first to match.
- CLOSED (SHAPE-DIFF-3 W4, recheck SHAPE-DIFF-6) `tail_info` finds LF with `find_byte`, keeps CR in the range and skips empty lines before `parse_line` (import:191-194). Was: FIX `tail_import` line walk (edge.rs:77) -> framing:12,24, lines:8: byte loop for the next LF plus CR strip, and empty lines go to `parse_line`; use `find_byte` and skip empty lines.
- CLOSED (SHAPE-DIFF-3 W4, recheck SHAPE-DIFF-6) the window loop branches on `find_byte` LF and length and borrows `start + 8192` on a long line; no CR strip or prefix re-check (import:505-510). Was: FIX `window_import` line walk (lib.rs:234) -> framing:54,38 `window_next/drop_prefix`: checks and strips CR after LF and compares the prefix length again after the long-line verdict; pass the LF position and the fixed 8192.
- CLOSED (SHAPE-DIFF-6 WE: the joined String moves into the blank check and result (string_into_str)). Was: FIX `human_text` `collect().join()` (edge.rs:35) -> entry:226,137,107: generated Rust copies the whole text once more with `string_to_str(&joined)` before the blank check; use `string_into_str(move joined)`.
- CLOSED (SHAPE-DIFF-6 WE: the escaped title decodes the node already found, no second key lookup). Was: FIX `Entry::new`, `tail_import` title pick -> import:483, entry:308,288,260: an escaped title makes `string_field` look up the same key again; decode the node `n` already found.
- CLOSED (SHAPE-DIFF-15 after SD-LANG-9 R-6q-7, gaps_new 50: the window keeps `events: Vec<Event>` (hand `slots: Vec<Slot>`) and `replay` walks `for event in events.iter()`, generated `for &event in events.iter() {` as hand `for slot in &slots`; the packed `[i64]` log with 5-word reads, `read_event`/`write_event` and the length cap are gone, the window loop proves `len(events) <= offset`). Was: OPEN (SHAPE-DIFF-6 WE: type/for_iterable "a for loop over Vec<crate::import::Event> is not available: only Vec elements of integer, bool or f64 type"; hand iterates borrowed slots and matches each action). Was: FIX `window_import` select/replay (lib.rs:260) -> import:390 `replay`: reads the log 4 words at a time with two tag levels and gets the same `&docs[c]` up to four times for assistant; pass the doc ref once to per-role functions.
- CLOSED (SHAPE-DIFF-6 WE: user prompt reuses the joined user text; plain assistant text is passed as a borrowed str, escaped parts decode with bulk copies). Was: FIX user prompt / assistant text (lib.rs:277,292) -> import:272,308,335: `decode_append(false)` scans and copies plain text too and re-encodes non-ASCII per scalar; generated Rust checks UTF-8 on the prompt twice; append the `plain_str` view directly or pass it to `answer2`.
- CLOSED (SHAPE-DIFF-16: each replayed event adds at most 1048576 tools as the parts cursor advances, and the 8 MiB window bounds the event count). Was: FIX `tools += 1` (lib.rs:296) -> turns:185 `tool`: link re-check and `10^15` saturation; pass an input-size bound on the call count and add 1.
- CLOSED (SHAPE-DIFF-42: `turns::finish` drains the dropped prefix with `vec_drain::<Draft>(inout owned.drafts, 0, remove)` (R-6e-32) and moves the deque into the result with `vec_from_deque` (R-6e-32b), as the hand `self.turns.drain(..remove); self.turns.into()`; the pop-and-push loop is gone. `plan` still sums the stamp lengths for the text reserve). Was: OPEN (SHAPE-DIFF-16 re-probe, gap 32: still no Vec prefix drain; `vec_drain(inout v, 0, k)` gives type/unknown_fn "unknown function vec_drain" and `drain(..)` gives "unknown function drain" on rs/rust and rs/llvm). Was: OPEN (SHAPE-DIFF-7: `turns::finish` now calls `plan` once; left: `plan` also sums stamp lengths to reserve the text buffer, and `finish` pops every draft from the front and pushes the kept ones into a new Vec where hand `drain(..remove)`s in place; Pruv has no Vec prefix drain (no row yet, gaps_new.md). Was: FIX `Collector::finish` kept range (lib.rs:218) -> turns:635,651,266: sums stamp lengths and calls the same `plan` twice; pass the first `Layout` to `finish_into`.
- CLOSED (SHAPE-DIFF-7, WC patch: `text::dropped_user` is two short-circuit `key_colon_val` searches; `find` locates the first byte with `find_byte` and compares the needle with `eq_range`). Was: FIX `find`, `key_colon_val`, `dropped_user` -> text:277,297,313,325,376: tries both keys at every quote and goes to the end after both are found; per-key `find_byte` and early return.
- CLOSED (SHAPE-DIFF-7, WC patch: `ws_at` branches on the lead byte and reads only the follow bytes it needs; `space_len` lends its bytes to it). Was: FIX `ws_len`, `skip_ws`, `is_es_ws`, `es_trim` -> text:238,260,10,48,79: `ws_at` reads follow bytes by remaining length whatever the lead byte; read only the follow bytes the lead byte needs.
- CLOSED (SHAPE-DIFF-44: pkgs/text `one_line` walks `for c in s.chars()` with a pending flag and `string_push_char` as hand lib.rs:328 (R-6q-6/6b tie the step width to the push); `is_es_ws(c: char)` as hand; the next/subview walk is gone). Was: OPEN (SHAPE-DIFF-18: `for c in s.chars()` and `string_push_char(move out, c)` now compile on rust and llvm (gaps 1/1b closed), but the hand-shaped port of `text::one_line` loses `len(result) <= len(s)`: verify/invariant_preserved "cannot prove loop invariant preserved" for `len(out) <= index(c)`, because the step width of `c` is not tied to the bytes the push adds (gaps_new 54, work/shapediff18/probes/g54.pruv, ol.pruv)). Was: OPEN (SHAPE-DIFF-7: parse/for_iterable "a for loop iterates a half-open range `a..b` or a slice/Vec place `v` (a binding or field path)"; hand iterates `chars()` and pushes each scalar; waits for SD-LANG-1 chars() loops). Was: FIX `one_line` (lib.rs:328) -> text:153,32: finds the next boundary and appends a substring where hand pushes `char`s; use scalar walk and `string_push_char`.
- CLOSED (SHAPE-DIFF-7 recheck: `doc_stamp` passes the raw token to `time::iso_raw`, which branches on the first byte like hand `match value` and returns unset for objects, arrays and literals without a scan (cd62bfd2); the digit loop left is row 427). Was: FIX `iso` string/number branch (lib.rs:485) -> import:255, time:395,363: window tries a non-quoted span as a number and reads objects/arrays to the end; branch with `iso_of(doc, tf)` as tail does.
- CLOSED (SHAPE-DIFF-12 after SD-LANG-5 R-6e-28b: pkgs time `from_number` filters dot/exponent and the 17-digit cap then `str_parse_i64` on the borrowed token, `from_string` checks all-digit, drops leading zeros, caps 16 digits and parses the borrowed view, as hand `iso_number`/`iso_str`; generated Rust calls `parse::<i64>()` on `get_unchecked` views; qwen 27/27 on rs/rust and rs/llvm). Was: OPEN (SHAPE-DIFF-7: codegen/unsupported_type "integer text (P17) needs the Rust backend"; hand parses the borrowed digit string with `parse::<i64>()`; the shared scanner already stops at the first bad byte). Was: FIX `iso_number`, `iso_str` (lib.rs:450,464) -> time:395,304,327,345: accumulates digits and overflow from the source, owned decode on the fail path; stop at the first byte that cannot start a number.
- CLOSED (SHAPE-DIFF-7, WC patch: one 24-position walk with early return, `num`/`leap`/`month_days` on `u32` with the hand's leap test order). Was: FIX `canon`, `is_leap`, `mdays` -> time:72,128,40,48: unrolled separator and digit checks with `i64`, different leap test order; fold into one position loop with a digit range helper.
- CLOSED (SHAPE-DIFF-12: `format_iso`/`put_digits` match the hand (pkgs time stack `[u8; 24]`, SD-LANG-4 copy) and `iso_of_int` returns `Iso { status, at: Option<[u8; 24]> }` (pkgs row 1817); `doc_stamp` gives None for a missing field and -4 for a bad span, and `stamp_text` copies the stamp once, as the hand's `iso` does with `to_vec`). Was: OPEN (SHAPE-DIFF-12: `iso_of_int` still carried the sentinel `Iso { status, text }`). Was: OPEN (SHAPE-DIFF-11: rustc/E0308 "expected `Vec<u8>`, found `[u8; 24]`" at bench/l3/opencode/work/sd11_attempt.rs:6564). Was: FIX `iso_of_int`, `format_iso`, `put_digits` -> time:24,176,201,290: sentinel and empty vec stand in for `Option<[u8;24]>`, shifted-date positive division, heap 24 bytes; use one shared reverse digit loop. The verified copy of the format_iso call-result local at bench/l3/opencode/rows.pruv:170 emitted a bare array assignment. The shared change was restored.
