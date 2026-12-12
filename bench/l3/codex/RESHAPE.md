# Codex list and read import: Rust-shape reset (RUST_SHAPE_RESET §6 step 4.3f)

Scope: every function of `root.pruv`, `rpc.pruv`, `read.pruv`, `item.pruv`, `plan.pruv`, `list.pruv`, `folder.pruv`,
`util.pruv` and `packet.pruv` against a new hand baseline `hand/codex.rs` (std + serde_json; one function per Pruv
function, each marked `// Pruv: module::fn`). The older `hand/reader.rs` / `hand/replay.rs` (R09 perf lanes) cover only
the line reader and the replay; `codex.rs` covers the whole import (spawn, handshake, list, turns pages, fold, plan,
packet). It builds with `rustc -O --edition 2021` against the `host/` serde_json with no warnings. pruvc/, pruvc-rs/,
SPEC.md, docs/RUST_PARITY_SPEC.md and tests/ were not touched; no module moved to `lib` / `pkgs` and no shared module
changed, so no consumer runs were needed.

The JSON reader is the `pkgs/json` tape plus `pkgs/access`, not a serde `Value` (row J). The transport is the shared
`pkgs/transport` event loop, not a reader thread and a channel (row TH). The wire result is the host packet (row ABI).

What went:

- Untyped control state. `root` / `rpc` passed `ctl: [i64]` (8 slots, two of them write-only: the last id and the exit
  code). It is now `rpc::Ctl { fail, stage, slot, overall, got: bool, n }` built by `ctl_new`; the dead slots are gone.
  The error class is a `match error_class(..) { 1 => .., 2 => .., _ => .. }`; the `k == 1` / `k == 2` reply kinds are
  `if .. else if` (row VP).
- Copies the hand does not make. `kind_of` copied the raw id token (`raw(d, mid)`) to compare it; `id_is` now compares
  the token span in `d.source` in place. `not_handled` copied the id then joined three buffers; it reserves once and
  appends the id straight from `d.source`. `plan::take_segment` copied each line (`copy(subview)`) before trimming; it
  now trims the borrowed `subview` and copies only the kept item (`copy_range`). `list` built a `String`, checked it
  with `adapter_probe`, then copied it into bytes with `to_bytes`; it appends into one `[u8]` and passes it on.
  `read::finish` copied title / model with a `put_str` byte loop; now `copy_range` with a `str` source.
- Allocations the hand does not make. `req_list` / `req_read` / `req_turns` built pieces with `join` / `int_bytes` /
  `escaped` (one buffer per piece); each now does one `arr_reserve` and `arr_append` / `push_int` / `push_escaped`
  (hand `Vec::with_capacity` + `extend_from_slice`, grok's form). `util::to_bytes` filled a zero array by index; now
  `arr_reserve` + `arr_append`. `item::fold_reply` wrote the reply into a shared 32 KiB scratch `fb` with its state in
  `fs[3]`, and `read_turn` copied the prefix out (`head`); the reply now grows in the turn's own `reply: [u8]` with
  `used` / `clipped` as `inout` scalars, and `RawTurn` moves it (`put_piece`, `head` and the `fs` / `fb` buffers of
  `root` / `read::absorb` are gone). The prompt is a `[u8]` grown with `arr_append` (was a `String`, then `to_bytes`).
- Byte loops the hand does not write. `rpc::receive` scanned for LF byte by byte; it is one `find_byte`. `plan` split
  lines by a byte loop; it is a `find_byte` split loop. `read::stamp_str` rebuilt a `str` from the held bytes to check
  it; `stamp_ok` checks `span_ok(subview(..))` in place.
- Parallel arrays. `util::trim_span` returned a 2-slot array; it returns `Bounds { lo, hi }`.

## 1. Structure table (§1.5 form)

| step | Pruv before (4.3e tree) | Pruv now (4.3f) | hand Rust (`hand/codex.rs`) | copies / allocations (now vs hand) |
|---|---|---|---|---|
| control state | `ctl: [i64]` 8 slots (2 write-only) | `Ctl` struct, 6 fields | locals + `Result<_, Fail>` | same data; row TH for the loop |
| spawn + handshake | `start` / `open` on `ctl[..]` | same steps on `Ctl` | `start` + `call(initialize)` | same |
| line assembly | byte loop for LF in `receive` | `find_byte` in `receive` | `read_lines` thread, `read_until(b'\n')` | 0; row TH |
| line parse | `trim_span` → `[i64; 2]` | `trim_span` → `Bounds` | `serde_json::from_slice` | 1 tape vs 1 `Value` (row J) |
| reply kind | `raw(d, mid)` copy, then `id_is` on the copy | `raw_span` + `id_is(d.source, s, e, id)` | `v["id"].as_u64() == Some(id)` | 0 vs 0 |
| not handled | `raw` copy + `join` of three pieces | one `arr_reserve`, three `arr_append` | `Vec::with_capacity` + `extend_from_slice` | 1 vs 1 |
| requests | `join` / `int_bytes` / `escaped` per piece | one `arr_reserve`, `push_int`, `push_escaped` | `Vec::with_capacity`, `push_escaped` | 1 vs 1 |
| error class | three `if cls == ..` | `match error_class(..)` | `match error_class(..)` | same |
| turns page cursor | `raw(d, nxt)` | same (`raw` = `copy(subview)`) | `v["nextCursor"].to_string()` | 1 vs 1 |
| turn fold | shared `fb[32768]` + `fs[3]`, `put_piece` byte loop, `head` copy out | `reply: [u8]` grown per piece, `used` / `clipped` inout | `fold_reply(&mut String, ..)` | 0 extra vs 0 |
| turn prompt | `String`, then `to_bytes` | `[u8]` + `arr_append` | `String::push_str` | 0 extra vs 0 |
| held turns | `hs` / `ht` / `hb` flat arrays | same | `Vec<Turn>` | row VL |
| plan lines | byte loop split, `copy(subview)` per line | `find_byte` split, borrowed `subview` trimmed, `copy_range` of the kept item | `text.lines()`, `trim()`, `to_string()` of the kept item | 1 per kept item vs 1 |
| plan `at` | `copy(raw.completed)` | `codex_plan(.., raw.completed, raw.created, ..)` borrows both, `put_at` copies 24 bytes | `.as_ref().or(..).cloned()` | 0 (SHAPE-DIFF-18) |
| list rows | `String` + `adapter_probe` + `to_bytes` | one `[u8]` + `arr_append`, moved to `list_ok` | `Vec<Row>` | 0 extra; row ABI |
| read result | `put_str` byte loops for title / model | `copy_range` with a `str` source | `Window` struct | row ABI |
| stamp check | `stamp_str` rebuilds a `str` | `stamp_ok`: `span_ok(subview(..))` | `Option<String>` | 0 vs 0 |

## 2. Differences that remain

- VL (SD3-8) **CLOSED** (SHAPE-DIFF-12 after SD-LANG-5: `read::Held` owns `Vec<item::Turn>` with `String` prompt/reply and `Option<[u8; 24]>` stamps; replay feeds `turn.prompt`/`turn.reply` to `turns::begin`/`answer` as `str`, no arena or UTF-8 recheck; codex 136/136 on rs/rust and rs/llvm). Was: **OPEN** (SHAPE-DIFF-11: `type/type_mismatch` "expected str, found String" at `work/module/read.pruv:119`). Was: pushing owned turns succeeded, but replay could not borrow their text. The Codex module probe still rejects the prompt in `turns::begin`, so the existing page store and replay stay paired.
- VL stamps (P11, gaps 13 and 53) **CLOSED** (SHAPE-DIFF-18 after SD-LANG-12 R-6e-31h: `Turn`/`RawTurn` stamps are `Option<String>` like the hand; `item::stamp` makes the one 24-byte copy (`stamp_text`, hand `s.to_owned()`), `absorb` moves the stamps into the held `Turn`, `plan::codex_plan` borrows `completed`/`created` (hand `.as_ref().or(..).cloned()`, one copy into the plan buffer) and `read::feed` matches the borrowed stamps (generated `.as_deref()`); `read::stamp_bytes` is gone; codex 136/136 on rs/rust and rs/llvm). Was: **OPEN** (SHAPE-DIFF-17: `Turn`/`RawTurn` stamps as `Option<String>` and the move from `RawTurn` into `Turn` (`let at: Option<String> = move raw.created;`) type-check on both backends (work/shapediff17/probes/r63a_field_move.pruv), but `read::replay` lends each held turn (`vec_get` of the read `Held`) to `feed`, which must read its stamp as `str` for `turns::begin`/`answer` (hand `turn.created.as_deref()`): `let c: Option<String> = t.at;` is `type/foreign_borrow` "borrowed alias", a `match` is `type/foreign_move` (r63b_borrowed_stamp.pruv, gap 53, no row yet). Stamps stay `Option<[u8; 24]>` until gap 53 lands.) Was: **OPEN** (SHAPE-DIFF-16 after SD-LANG-10 R-6e-31g: a probe `struct Turn { prompt: String, at: Option<String> }` in `Vec<Turn>` verifies and compiles on rs/rust and rs/llvm (work/shapediff16/probes/r13.pruv), so the row is unblocked; not changed yet, SHAPE-DIFF-17). Hand Rust stores `Option<String>` in each timestamp field. The release compiler reports `type/foreign_owned_type` — `String cannot be a type argument`. The record probe used `Option<[u8; 24]>`.
- ST (SHAPE-DIFF-18 review) **CLOSED** (SHAPE-DIFF-20: pkgs `time::iso_text` returns `IsoText { status, at: Option<String> }`
  like the hand `iso`: a canonical plain string is one `string_from` copy of the source span, an integer or digit string
  is formatted on the stack and owned once; `item::stamp` moves `iso.at` out and `stamp_text` is gone; codex 136/136 on
  rs/rust and rs/llvm; qwen, grok, opencode pass). Was: **OPEN**: a canonical stamp is copied twice: `time::iso_of` copies the 24 bytes into
  `Option<[u8; 24]>` (`copy24`, generated `copy_from_slice`) and `item::stamp_text` copies them again into the `String`;
  hand `iso` validates and owns once (`s.to_owned()`). Fix: a pkgs time form that returns the validated tape span, so
  `stamp` makes the one copy (pkgs time change, all `iso_of` users).
- CL **CLOSED** (SHAPE-DIFF-19): `read::finish` uses the held reply and its `clipped` flag as they are (hand); `padded_reply`
  and the second clip in `turns::answer` are gone. Was: **OPEN** (SHAPE-DIFF-18 review, padded reply copy).
- PR **CLOSED** (SHAPE-DIFF-23): After charging the original byte length and setting the clipping flag, `absorb`
  truncates the owned prompt at the UTF-8 boundary before pushing the turn. Both `finish` passes use its byte length. Site: the hand truncates in `finish`; Pruv's `finish` borrows the
  held turns, so the one in-place truncate runs in `absorb` (same allocations, same bytes).
  Was: **CLOSED** (SHAPE-DIFF-19): `finish` takes `Held`, counts the kept newest turns under the byte budget and passes each
  held turn by reference (no collector, no drafts). Hand `turn.prompt.truncate(end)` on the `String` field is
  `type/type_mismatch` "expected [i64], found String" (gap 59), so `absorb` stores the UTF-8 end `prompt_end`
  (`text::clip_bytes` view, no copy) beside the owned prompt and `put_turn` writes only that prefix; same allocations
  and copies as the hand. `clipped` also records a clipped prompt (hand `turn.clipped |= len > MAX_FIELD`).
- WR **CLOSED** (SHAPE-DIFF-19): `put_turn` writes each field once into the final `wire` (texts newest first, rows at the
  reversed slot, the existing packet layout); `col.text` and its copy are gone.
  Tests: test_impl.py EXIT 0, rs/rust and rs/llvm verified, 136/136 each; q.py 300: 0 unexplained differences on both
  pairs (EXIT 1 only for the missing py runners); q_mutants 16/16 differential-killed (worker run, rerun in NOTES).
- IT (SHAPE-DIFF-18 review) **CLOSED** (SHAPE-DIFF-20: `item::direct_text` lends a plain direct `text` as a view of
  the document (hand `Cow::Borrowed`, `access::plain_str` under `json::doc_strings`, which `rpc::parse_line` now
  ensures); `owned_text` is the `Cow::Owned` arm: an escaped direct text is decoded, plain content parts are appended
  from their views and only escaped parts are decoded first; codex 136/136 on rs/rust and rs/llvm). Was: **OPEN**: `item::item_text` decodes a direct `text` into an owned `str`; hand borrows it
  (`Cow::Borrowed`) and joins borrowed `content` parts (`Vec` + `join`); Pruv appends each decoded part (row J tape).
- Stale in section 1 (review): `spawn`/line framing (hand 65536-byte chunks + `trim_bytes`), `not_handled`/request owned
  strings, `list_ok` borrows `&tx`, and the collector stamp is a length check + 24-byte copy, not `stamp_ok`.
- TH (open): the hand reads lines on a thread into a `sync_channel`; Pruv runs the `pkgs/transport` event loop with
  explicit `step` / `receive` pumps. The pump loops in `root` (handshake, list pages, turns pages) are written out per
  request where the hand has one `call`; folding them needs a closure or a callback (row TH).
- UL (open): every loop carries an explicit cap and `decreases`.
- J (open): JSON is the tape; serde `Value` indexing is `util::field` / `access::*`.
- 4.3d-M (language) **CLOSED** (SHAPE-DIFF-18: `item::stamp` copies once into the `String` like the hand and the plan
  `at` is borrowed, see VL stamps). Was: `copy(iso.text)` in `item::stamp` and `copy(raw.completed)` for the plan `at` stay; `move s.f` of a
  `[u8]` field of a `let`-bound struct is `type/array_alias`.
- 4.3f-P (bench, new, §3): the plan state is `pl: [i64; 64]` + `pb: [u8; 18024]` (counts, item offsets, blob), not a
  `Plan { items: Vec<String>, .. }` struct; changing it touches `read::absorb`, `finish` and `root` invariants.

## 3. Codex structure review (hand vs Pruv, per function) and what was applied

One Codex review (gpt-6.2-astra, high) of all 68 functions in the nine files against `hand/codex.rs`: 34 match (the
ABI packet words, `fold_reply`, `push_escaped`, `trim_span`, `id_is`, `start`, `step`, ...), 33 diff, 1 bug. Applied:

- Bug: `rpc::not_handled` on a request with no `id` member wrote `{"id":,"error":..}`; the hand serializes the absent
  key as `null`. It now appends `null` (unreachable from the pump, which calls it only after `kind_of` saw an `id`).
- `item::read_turn` kept a prompt piece counter `np` for the separator; it checks `len(prompt) > 0` like the hand.
- `list::build` kept `off` beside `tx` with `len(tx) == off` as an invariant; it uses `len(tx)`. The `len(idv) > 0`
  test before `valid_thread` (which rejects empty ids) is gone (mutant `list-admission-bypassed` follows it).
- `packet::wire_read` had no caller (`read::finish` uses `read_header`); removed.

`folder::same` and the `"lair"` originator prefix are one `eq_range` each since SHAPE-DIFF (hand slice compare /
`starts_with`; `eq_range` accepts `str` and literal operands since R-6b-4). Row 4.3f-S closed.

Not applied (rows). Each needs more than the time cap allowed, a shared module change, or touches VL. Step 4.4e
(§3b) closed A, O, N, K, L, T, R and part of P and D; B, E, F, S and the `Option<Plan>` part of P stay open:

| row | finding | where | what the hand does |
|---|---|---|---|
| 4.3f-A | failure paths allocate and build requests before returning: receive buffers before `start` succeeds, read stores before the folder check, a provisional list fail packet, requests built after stdin closed; `InputTooLarge` folder check the hand lacks; cwd decoded twice; trimmed model copied | `root` | allocates after spawn and folder check; returns at once |
| 4.3f-O | `absorb` reports "budget full" through `hs[4]` and returns 0; `root` reads `data` and decodes the cursor before testing it; the request id is a second counter | `read::absorb`, `root` | `absorb` returns `true`; the caller stops before the cursor |
| 4.3f-N | `ctl.n = 0` after each parse is overwritten by the next `step`; `parse_line` takes `inout line` and an unread `st` | `rpc`, `root` | `parse_line(&[u8])` |
| 4.3f-B | closed in 4.4v: the private `rpc::receive` copy is gone (`step` calls `transport::receive`); `line` and the held arena `hb` start empty with a reserve and grow by `arr_append` (`extend_from_slice`); `ByteBuffer` / `byte_buffer` / `grow_bytes` and the unread stderr tail removed (stderr is still read and dropped: row 4.4v-SN in `../lib/RESHAPE.md`) | `util`, `rpc`, `root`, `read::absorb`; `pkgs/transport` | empty `Vec` + `extend_from_slice`; stderr discarded |
| 4.3f-K | `kind_of` looks up `method` when there is no `id`, and re-reads the number span with `raw_span` | `rpc::kind_of` | returns early on no `id` |
| 4.3f-E | Closed in SHAPE-DIFF-3. Each consumer follows sibling links directly | `util`, `list`, `item`, `read` | iterates; stops at 50 / at the budget |
| 4.3f-L | `has_phrase` lowercases per comparison; `error_class` / `error_detail` decode the whole message before taking 300 units | `rpc` | lowercases 300 units once; `take(300)` on the iterator |
| 4.3f-F | Partly closed in SHAPE-DIFF-3. Reply cost, kept count and row hand-off are closed. Replay still checks the packed spans and re-folds the reply. | `item`, `read`, `pkgs/turns` | Keeps typed turn fields and their final lengths and flags. |
| 4.3f-T | `item_text` keeps `first` / `total` beside `out` | `item::item_text` | borrows the direct `text`, joins only content parts |
| 4.3f-P | plan state is `pl: [i64; 64]` + `pb: [u8; 18024]` allocated before any plan; `marker_end` returns -1 for "no marker" and checks an unreachable `m > n` | `plan`, `root` | `Option<Plan>` built on the first plan; `marker_end` returns 0 |
| 4.3f-R | `child_args` copies each argument with `substr` before `proc_args_push` | `rpc::child_args` | passes `&str` |
| 4.3f-D | `str_at` uses the general owned decoder and re-checks the length | `util::str_at` | `as_str()` on the parsed value (`access::string_text_scanned_owned` exists) |
| 4.3f-S (closed in SHAPE-DIFF) | `eq_range` on `str` (R-6b-4) | `folder::same`, `list::build` originator | slice `==`, `starts_with` |

Accepted as is: request ids are written digit by digit into the request buffer (`push_int`); the hand makes a
`to_string()` temporary, so Pruv allocates less. The turns cursor is resent as the raw token (`README.md` policy),
where the hand re-escapes the decoded string.

## 3b. Step 4.4e (Codex rows of 4.3f)

Changed `root`, `rpc`, `read`, `item`, `plan`, `folder`, `util` (`codex/` only; no shared module touched).

- 4.3f-A closed (one part kept): `start` runs before any receive buffer; the read stores (`hs` / `ht` / `hb` / `pl` /
  `pb`) are allocated only after the thread result passed the cwd / folder check; no provisional fail packet; every
  request is built after `rpc::closed` saw stdin open; cwd is checked by `folder::lone_at` on the raw span (one
  decode); the trimmed model is moved when trimming keeps it whole. Kept: the `InputTooLarge` folder bound, which
  carries `len(req) <= 6 * len(folder)` for `req_list` (row 4.4e-FB).
- 4.3f-O closed: `read::absorb` returns `enum Absorbed { Open, Full, Broken }`; `Full` stops before the cursor is
  read, `hs[4]` is gone, the request id is `page + 3` like the hand.
- 4.3f-N closed: `parse_line(line: [u8], n)` (no `inout`, no `st`); the dead `ctl.n = 0` after each parse is gone.
- 4.3f-K closed: `kind_of` returns `enum Kind { Ignore, Server, Response }`, returns at once with no `id`, and reads
  the number from the tape span (no `raw_span`). The pumps `match` on it.
- 4.3f-L closed: `rpc::head` walks the message once with `jstr::step` and stops at 300 units, lowering ASCII on the
  way for `has_phrase`; `error_detail` takes the same 300 units without decoding the rest.
- 4.3f-T closed: `item_text` keeps only `out`; the separator test is `len(out) > 0`.
- 4.3f-R closed: `child_args` passes `subview(argv, lo, hi)`.
- 4.3f-P partly: `marker_end` returns 0 for "no marker" and the `m > n` test is gone. The `Option<Plan>` state stays
  `pl` / `pb` (row 4.3f-P kept, with VL).
- 4.3f-D partly: `str_at` uses `access::string_text_scanned_owned`. The 50331648 length test stayed here (row
  4.4e-DL). That reason was wrong: the `JsonDocument` invariant bounds the source by 16777216 bytes; 4.4z removes
  the test (§3c).

Codex structure comparison (gpt-6.2-astra, high; Codex 2 account): the 4.4e changes match the hand. Not applied, all
older than 4.4e or open shared rows:

| row | finding | where | what the hand does |
|---|---|---|---|
| 4.4e-LP | a lone surrogate or `1e400` in a member Pruv never reads is accepted | `rpc::parse_line` (`pkgs/json`) | serde rejects the line, waits for the next |
| 4.4e-EC | the 1000000 pump cap counts `step` calls (an empty poll counts) | `root` pumps | counts complete lines; Pruv's cap is the `decreases` measure |
| 4.4e-NU | an argument with an inner NUL is split into two by the host | `rpc::child_args`, `harness.rs` | keeps it; spawn fails `engine-missing` |
| 4.4e-FB | a folder over 1000000 bytes fails code 1 before spawn | `root` | spawns; `engine-missing` when the binary is absent |

Also repeated: held stores allocated for an empty page (4.3f-P / VL), element arrays (4.3f-E), owned decoding (4.3f-D),
stderr tail (4.3f-B, closed in 4.4v).

New rows: 4.4e-LP, 4.4e-EC, 4.4e-NU, 4.4e-FB (folder bound kept for the request size proof), 4.4e-DL (`doc_local` source bound),
4.4e-VT (the whole-root verify exceeds 300 s on this machine even at the unchanged baseline, load about 10).
Not started: 4.3f-E, 4.3f-F (shared modules), 4.3f-S (language). 4.3f-B closed in 4.4v.

## 3c. Step 4.4z: row 4.4e-DL

- `util::str_at` no longer tests `len(x) > 50331648`. The decoder ensures the text is at most 3 x the token span
  (`pkgs/access`), the `JsonDocument` invariant puts the span inside the source and bounds the source by 16777216
  (`pkgs/json`), so the result is at most 50331648. A proof-only `assert` of the span and source facts for `id`
  links the two; it is erased, so the arm is `return move x;`. 4.3f-D stays open only for the owned decode (the hand
  uses `as_str()`).
- Codex structure comparison (gpt-6.2-astra, high, default account): no branch added; the test removed cannot fire.
  Performance was not measured (older differences remain).
- Results (`rs/rust`, `rs/llvm`): `test_impl.py` 136/136 and 136/136 (verified); `q.py 300` 323 cases, 0 unexplained
  (262 exact, rest policy P1/P2/P3/P4/P6/P8) on both (exit 1 only for the absent `py` runners); `q_mutants.py`
  markers 16/16 match once (none in `util.pruv`); the full mutant run was not done (4.4e-VT).

## 4. Results

Step 4.4e, after the last code change (`root` verified in 285 s with a warm proof cache), `rs/rust` and `rs/llvm`:

| check | rs/rust | rs/llvm |
|---|---|---|
| `codex/test_impl.py` (verifier + fixtures) | PASS, 136/136 | PASS, 136/136 |
| `q.py` 300 random + 20 probes + 3 heavy | exact 262, P1 1, P2 2, P3 2, P4 53, P6 2, P8 1, unexplained 0 | same |
| `q_mutants.py` originals (6 retargeted to the 4.4e code) | 16 / 16 match exactly once | - |
| `q_mutants.py` full run (stopped at the time cap) | `wrong-id-accepted` killed by fixtures; `initialized-omitted`, `unsupported-mapping-lost`, `not-found-alternative-dropped` hit the 600 s compile wall (reported as `verifier-rejected` with detail `timeout`, so not a kill); 12 not run | - |
| hand `codex.rs` | builds with `rustc -O --edition 2021` + `host/` serde_json, 0 warnings | - |

The TS oracle passed 136/136 in every run. P1-P8 are the classes `q.py` already explains; no case needed a rerun. The
frozen py pairs were not built (PF); `q.py` was driven on the two rs pairs only. No perf timing was run. The 4.4e
`q.py` classes equal the 4.3f ones. `q_mutants.py` builds each mutant without a proof cache under the 600 s
`compile_pruv` wall, which the codex root exceeds on this machine (row 4.4e-VT); the mutant run needs a larger wall
or a cache before it can be read.

## 4.4za: null stderr

`rpc::start` spawns with `proc_spawn_quiet` (hand `.stderr(Stdio::null())`). `transport::receive` still reads stream 2
once per need-more step, which adds no bytes for a quiet child but is needed for `ev_eof` (row 4.4za-QE in
`../lib/RESHAPE.md`); the hand reads stdout only.

L-gaps 16 closed 4.4za-QE: a quiet child's stream 2 is at end of file from the start (SPEC R-6l-3), so
`transport::receive` dropped the stream-2 read and reads stdout only, like the hand.

## SHAPE-DIFF-2 per-function table

Kinds as in `bench/l3/lib/RESHAPE.md` "SHAPE-DIFF-2 per-function tables" (`=`, `E` range obligation, `FIX`,
`GAP`, `NEW-GAP`, `HOST`). Draft by Codex against the hand Rust and the generated Rust; only `FIX` and `NEW-GAP` rows are
carried here. SHAPE-DIFF-3 dispositions follow below.

Counts: 44 rows; `=` 1, `E` 4, `FIX` 8, `GAP` 27, `NEW-GAP` 0, `HOST` 4.

## SHAPE-DIFF-3

| SHAPE-DIFF-2 FIX row | Status | Change and generated Rust, or remaining gap |
|---|---|---|
| 1. `child_args` | Closed | `rpc::start` keeps the `arg_spans` validation (size cap, trailing NUL, UTF-8 fact, gap U8), as `mcp_check` and `supervise`, and passes only `argv`. `child_args` pushes the two literals, then one `find_byte` NUL scan pushing `subview(argv, start, end)`, as `build_args`. No span reads in the callee. |
| 2. `push_escaped` | Closed | One `&'static str` hex table. Both digits use `hex.as_bytes().get_unchecked(..)` in the same `extend_from_slice`. |
| 3. `has_phrase` | Closed | `lit_at` emits a single borrowed byte-slice equality at each candidate position. |
| 4. Array walks (4.3f-E) | Closed | List, content parts, turn items and page admission walk sibling links in their own loops. Rust reads `d.tape[6 * child + 3]` with a proved index. No element-id vector is built. |
| 5. Reply cost (4.3f-F) | Closed | Rust sums `rbytes + x.len() as i64` for each admitted answer piece. Only admission caps that sum at 32768. The separate folded text still clips on whole scalars. |
| 6. Prompt/reply replay (4.3f-F) | CLOSED (SHAPE-DIFF-12 after SD-LANG-5: held turns are `Vec<Turn>` as hand `Held`; `feed` passes `turn.prompt`/`turn.reply` as `str`, the clipped fold keeps the 4-byte padding scalar; the last plan stays `has_plan: bool` + `plan: str` because hand `Option<String>` hits gaps 12/13/15 and R-6e-29 on llvm; codex 136/136 on rs/rust and rs/llvm, q_mutants 16/16 killed). Was: OPEN (SHAPE-DIFF-11: `type/type_mismatch` "expected str, found String" at `work/module/read.pruv:119`). | Was: replay read offsets and checked UTF-8 because it could not pass retained text as `str`. The standalone borrow now compiles. In a copy of the Codex module, feeding a `Vec<Turn>` element to a helper still rejects `turn.prompt` in `turns::begin`. With an empty literal for the prompt, `turns::answer` rejects `turn.reply` at `work/module/read.pruv:120` with the same diagnostic on both backends. |
| 7. Kept count (4.3f-F) | Closed on entry | Generated Rust calls `plan(c)` once in `turns::finish`. It consumes that `Plan` for the kept count and byte size, and passes the resulting `Finished` to `packet`. The duplicate planner and `Layout` from the earlier table are gone. |
| 8. Row hand-off (4.3f-F) | Closed | Replay takes `bad: &mut bool`. Finish moves `let mut rows = col.turns;` and appends each pair of plan offsets with `extend_from_slice`. |

Verification with the designated release compiler:

| Suite | rs/rust | rs/llvm |
|---|---|---|
| `python3 bench/l3/codex/test_impl.py` | 136/136 | 136/136 |
| `q.py`, default 2000 random + 20 probes + 3 heavy | 1633 exact, 390 classified, 0 unexplained | 1633 exact, 390 classified, 0 unexplained |

The fixed TS oracle passed 136/136. From this directory the rs-only differential command was
`python3 -Bc 'import q; q.PAIRS = [("rs","rust"),("rs","llvm")]; q.main()'`.

## SHAPE-DIFF-8 hand change

- Hand `canonical_iso` (hand/codex.rs) aligned to the one shared `time::canonical_at` order (main policy: shared hand order,
  qwen `canon`): one walk over all 24 positions with `match i` (byte 23 `Z` checked inside the walk), then six `u32` field folds.
  It used to check byte 23 first and walk 0..23. The function is a pure bool predicate; old and new hand agree on 181
  boundary cases, so no output changes.

## SHAPE-DIFF-21 hand changes and perf lane

`test_impl.py` now also builds `hand/codex.rs` and runs it against every fixture (compared with the expected JSON, the
pinned TypeScript and the recorded requests), so a pass means the generated and the hand Rust agree. The first run found
four hand-vs-oracle differences where Pruv already matched the oracle; the hand was aligned:

- `read_code_past_tie`, `read_code_below_low`: serde_json's default float parser is not correctly rounded, so a code
  one unit past the binary64 tie parsed as -32601 (codex-unsupported). `host/Cargo.toml` enables serde_json
  `float_roundtrip` (the host crate does not parse JSON; only the hand uses it), so `is_minus_32601` is JS `===` on the
  correctly rounded number, as the comment already claimed.
- `read_cwd_lone_surrogate`, `read_cwd_lone_low_surrogate`: serde_json rejects a line with a lone surrogate escape
  that JSON.parse keeps, so the hand dropped the thread/read reply and timed out. `parse_line` reads such a line again
  with each lone escape as U+0000 (`lone_as_nul`, the hand form of `folder::lone_at`), and `same_folder` rejects a cwd
  holding NUL (no path holds NUL). Other lines are parsed once, as before.

`measure_r09.py` times `hand/codex.rs` (the per-function baseline) instead of the older `hand/reader.rs`
(`--old-hand` keeps it), on the rs pairs by default (`--vs-py` adds the frozen py pairs); host rlibs are picked by
newest mtime (a feature change leaves two serde_json rlibs in the target dir).

### SHAPE-DIFF-21 codex review (per-function, root_gen.rs vs hand/codex.rs)

A new review (35 rows R01-R35: SRC 20, HAND 4, GAP 2, RT 7, BEH 2) replaced the lost SHAPE-DIFF-20 review rows.

Closed in Pruv source:
- R02 `root::codex_read_wire`: the next cursor is copied from the span already checked (`util::raw` looked it up again).
- R03 `rpc::open`: the `initialize` / `initialized` literals go straight to `transport::send` (generated `.as_bytes()`,
  no `to_bytes` vector), as the hand sends static slices.
- R07 `read::absorb` takes the `result.data` id from the caller, which reuses it for the empty-page check.
- R09 `item::read_turn` finds the item's `text` field once for `direct_text` and `owned_text`.
- R08 `root::codex_read_wire`: the `cwd` check reads the field kind and the plain string once (`cwd_ok`), the
  escaped fallback only when there is no plain view (mutant `lone-cwd-accepted` anchored on the new line).
- R12 dead stores removed: `open` no longer resets `ctl.got` / `ctl.n` before the first `step` (now `requires 0 <= ctl.n`),
  the page loop no longer stores `ctl.stage = 5` (never read; the error paths pass 5).

Hand aligned to the oracle (Pruv and the TypeScript already agree):
- R21 `read_turn`: a `commentary` agentMessage is skipped before its text is read (oracle `readTurn` checks the phase
  first); it still does not count as a tool.
- R22 `iso`: the token `-0` (serde float -0.0) is the epoch, as Pruv `integer` and `Number.isInteger(-0)`.
- R23 `iso`: the safe-integer test is `(-SAFE..=SAFE).contains(n)` (`i64::MIN.abs()` wrapped to a date).
- R24 (old row 02) `Rpc::step`: when stdout ends the hand waits for the child (10 ms polls, as `transport::fill`) up to
  the deadline: an exit is read-failed, a child still alive at the deadline is a timeout. `Rpc` now owns the child.
  Measured with a trial case (`q_server.py` action `close_stdout`: stdout closed, child alive, init stage, 400 ms):
  ts/oracle and hand give `timeout`, rs/rust and rs/llvm give `read-failed`. So Pruv does NOT yet match the oracle
  here; the case is kept out of `fixtures/cases.json` and the difference is gap row SD21-G1 (work/shapediff21/gaps_new.md,
  `transport::fill` path after stdout EOF). The hand keeps the oracle behaviour (the review's claim that Pruv waits was
  wrong; recorded as an exception to "hand changes only where Pruv already matches").

Open: SRC R01 (gap 61), R04-R06, R10, R11, R13-R19; R20 kept (Pruv allocates less); GAP R25 (no `f64` parse on
the llvm backend), R26 (in-place owned `String` / struct `Vec` field update); RT R27-R33 (runtime / host); BEH R34
(tape record cap, spec allowed), R35 (`1e400` server request id); SD21-G1 (stdout EOF with a live child, above).

## SHAPE-DIFF-22

Closed in Pruv source:
- R04 `root::codex_read_wire`: the 1,000,000-byte thread check before `names::valid_thread` is gone; `valid_thread`
  (pkgs names) drops its `len(s) <= 1e11` requires and exports `result ==> 1 <= len(s) <= 128`, which `read` uses.
  The same redundant guards went from grok `path::valid` and the qwen `valid_thread` roots.
- R10 `item::read_turn`: the item `type` is found and classified once (`item_type`: a plain view compared in place, an
  escaped one decoded once, then `type_of` = hand `match item["type"].as_str()`), not up to four `access::string_is`
  calls each with its own span lookup and backslash scan.
- R13 `rpc::start`: the argv blob is checked by the new `args::blob_ok` (bool, facts as ensures), no `arg_spans`
  2 + 2n span table; the one boundary scan stays (gap U8, work/shapediff22 gaps_new SD22-U8b).
- R05/R17 (time half): pkgs `iso_of` / `iso_text` drop the integer range branch that `access::number` already
  ensures. R05 itself (leading-zero scan in `time::from_digits`) is a shared-hand disagreement, not a Pruv row: the
  codex and opencode hands call `t.parse::<i64>()`, the qwen and claude hands `trim_start_matches('0')` + 16-digit cut
  (same results); pkgs `from_digits` is shared with qwen and keeps the qwen shape until main picks one hand form.
  R17's plain-string UTF-8 re-check stays open (needs `doc_strings` at build/stamp).
- R06 `root`: `req_list` / `req_read` / `req_turns` are built before `rpc::closed`, as the hand builds the request
  before `Rpc::send` finds stdin closed.
- List date copy `list::build`: the 24 stamp bytes are lent to `put24` and appended, no `copy(sb)` temporary.
- `rpc::kind_of`: a number `id` is matched from its raw span (`kind == 3`, `raw_span`, `id_is`), no `access::number`
  decode whose value was dropped.
- `packet::put_word` / `get_word`: one `store_le` / `load_le` (as qwen boundary), no 8-step divide loop / 7 multiplies.
- R14 (half) `read::absorb`: `item::read_turn` ensures `result.rbytes >= 0`, so the `rb < 0` Broken branch is gone.
  The clipped-length branch stays (gap U8 SD22-U8c: no lower bound on `text::clip_bytes`).
- R15 `item::read_turn`: `RawTurn` keeps the tape id of the last nonblank plan candidate (`plan_id`, -1 none), blankness
  tested on the `plain_str` view, only escaped candidates decoded; `absorb` decodes the chosen one for `codex_plan`.
- R19 (list half) `list::build`: rows start empty and grow 9 words per kept entry (`arr_push`, `len(rows) == 9 * count`);
  the reference facts are loop invariants (`packet::list_row` pred) and `list_ok`'s requires, so `check_list` is gone.
- R18 `read::finish` / `put_turn`: no intermediate `rows = alloc(rl, 0)`; each turn's ten words and the plan item refs
  are stored straight into their final wire slots (`packet::put_ref` / `row_word`), as the hand writes the kept turns.
- R19 (read half): `packet::check_read` is gone; the reference facts are proved where written (`put_turn` ensures,
  `finish` invariants, `plan::items_ok`) and carried to `read_header`'s requires. `finish` now sets the absent meta
  refs explicitly (-1, 0) so the requires see them (meta_new has no ensures on them).
- 4.3f-P `read::empty_held`: the plan arrays start empty and are allocated when the first plan candidate is parsed
  (hand `Option<Plan>`); `ok` covers both states, `plan_seen` keeps the first-candidate rule.
- List field ownership `list::title` / `build`: id, name, preview, path and originator are read on the `plain_str` view
  (`put_string`, `title_field`, `origin`), only escaped strings go through `util::str_at`.

Classified:
- R11 `plan::take_segment`: the boundary re-checks are gap U8 (SD22-U8a); no change.
- R14 rest: the clipped-reply Broken branch is gap U8 (SD22-U8c, `cannot prove assertion in crate::item::fold_reply`).
- RT R27-R33 (runtime proc/event loop vs hand threads): stderr collector thread, 8 KiB pipe reads + queue copy,
  1 MiB back-pressure vs 16 lines, writer thread copies, per-write deadline (Pruv safer), R32 = SD21-G1, thread joins
  on finish. Runtime rows, not codex source.
- BEH R34 (parser tape-record limit, spec-allowed) and R35 (`id:1e400` request: Pruv echoes the raw token, hand skips,
  TS answers `id:null`); R35 can be matched to TS in source, open for SHAPE-DIFF-23 (closed in SHAPE-DIFF-42).
- SD21-G1: traced to the runtime: `ev_proc_wait_for` half-closes stdin before it waits, so a child that exits on stdin
  EOF is reported as exited (-4 read-failed); the oracle and hand keep stdin open. No Loop op polls the exit without
  closing stdin, so this is a runtime/language row (gaps_new SD21-G1), not a pkgs fix; the trial case stays out.

## SHAPE-DIFF-23

- R17 closed: `time::iso_of` and `time::iso_text` borrow unescaped strings through `access::plain_str`. The parser proves `doc_strings` for list building and turn stamps, so neither path re-scans UTF-8. Escaped strings still use `string_text_owned`.

## SHAPE-DIFF-24

- R05 closed: `time::from_digits` (leading-zero scan) gives the same results as the codex hand's `t.parse::<i64>()`
  and the other hand forms; the five oracles, the hand and Pruv agree on the six digit-string inputs checked
  (leading zeros, 16+ digits, blank, signs). Not a shape row.
- R11 closed (SD22-U8a was not a language gap: SPEC R-6b-5 proves a boundary after or at an ASCII byte of a `str`):
  `plan::marker_end` ensures `result == 0 || t[result - 1] < 128`, `take_segment` requires the two boundaries
  (the caller loop carries `text[start - 1] == 10`), and the run-time `is_char_boundary` re-checks are gone. The
  generated Rust is the hand `trim(&line[marker_end(line)..])`.
- R13 closed (SD22-U8b, R-6b-5): `args::blob_ok` is the size cap and trailing NUL only, as the hand
  `argv.len() > 1048576 || !ends_with('\0')`; no per-NUL boundary scan.
- R14 rest stays gap U8c (no UTF-8 width fact; `clip` lower bound unprovable, work/shapediff24 gaps_new).
- SD23-B1/B2 policy mechanism (Pruv keeps P4 and P2, hand unchanged): `common.check_case` takes `side` and lets a
  Pruv result that differs from `expected` / TS pass only when `oracle.classify` names spec policies the case lists in
  its `policies`; each policy explains its own field or form and every other byte is compared. TS and hand sides are
  exact (a case may pin the hand's own output in `hand_expected`). `test_impl` prints the policies observed.
  `oracle.source_isos` now reads only server data (raw lines parsed, `expected` skipped): before, the ISO strings of
  `expected` counted as stamps Pruv could produce and made every P4 omission unexplained.
  New fixtures: `list_updated_float_zero` (0.0), `list_updated_exp_zero` (0e0), `list_updated_float_negative_zero`
  (-0.0) with [P4-timestamp]; `read_prompt_lone_surrogate` ("a\ud800b") with [P2-surrogate]; the hand writes the
  lone surrogate as U+0000 (`hand/codex.rs` `lone_as_nul`, unchanged: Pruv does not match the oracle there either),
  pinned in `hand_expected`. A wrong title, a
  different stamp, an omitted stamp of an integer -0, or an unlisted policy still fails (work/shapediff24/policy_demo.txt).

Open: SRC R01 (gap 61), R14 rest (U8c) and the SRC rows still open after SHAPE-DIFF-22/23; GAP R25, R26; RT R27-R33 (SD-LANG-18); BEH R34,
R35 (f64 parse still has no LLVM lowering, P18a-2); SD21-G1.

## SHAPE-DIFF-26 perf

measure_r09 --rounds 7 at main 9b108744 compilers (SD-LANG-19), load1 3.46, lock: perf_gate FAIL, 7 of 8 cells above hand:
rs/rust M time 1.104x, M rss 1.045x, L time 1.076x (L rss 0.894x); rs/llvm M time 1.218x, M rss 1.145x, L time 1.144x,
L rss 1.053x. Attribution (Codex research, read-only; per-row shares not measurable from the driver, estimates):
- J (bench): generated code checks UTF-8 then walks the tape siblings per field (root_gen.rs 3304-3308, 2454-2469); hand
  parses once with serde_json and looks fields up (hand/codex.rs 282-284, 622-625). LLVM tape grows six i64 per record.
- ABI (bench): 10 words per turn written to the wire (read.pruv 167-172, 186), host re-reads words and renders JSON
  (host/src/lib.rs 75-80, 96-106); hand renders from the kept turns (hand 689-696). Also the separate 64 KiB receive
  buffer next to the runtime queue (root.pruv 132-135).
- R28/R29 (pruvc-rs): reads under 16 KiB are copied into the queue and copied again to the caller buffer; 1 MiB cap.
- R30/R31 (pruvc-rs): each of 40 page sends copies the request, splits it into 4 KiB pieces and waits on a condvar with a
  deadline (codegen.rs 8933-8947, 9074-9080); hand calls write_all + flush.
- LLVM only: the host boundary takes the Loop handle out and boxes it again per call (rs_llvm root_gen.rs 1552, 1275).
- Small: R14 `clipped` length test (needs a UTF-8 length proof), R26 `mem::take` round trip (no copy).
J and ABI are bench-side redesigns (tape walk vs one parse; packet vs direct render), not line fixes; carried to
SHAPE-DIFF-27 with R28-R31 for the language side.

## SHAPE-DIFF-27 J

Each reader records the value tape ID for each requested member. The ID locates the value's original token span. Key comparisons include escapes, value subtrees are skipped, and the last duplicate key wins.

| Function | Pruv before | Pruv after | Hand Rust | Walks per object now vs hand |
| --- | --- | --- | --- | --- |
| RPC classification and reply handling | Separate id, method, error and result lookups; classification and detail each find message | Share envelope slots through reply handling; collect error code and message together | `Rpc::call`, `error_class` and `error_detail` index the parsed object | 1 tape walk after parse per envelope or error vs 0 after serde builds its map |
| List and thread metadata | Separate data/threads lookups and up to six field walks per row; read cwd, name and model separately | Collect list result, row or metadata slots once per object | `list_rows`, `list_title` and `codex_read` index the map | 1 after parse vs 0 |
| Page, turn and item readers | Separate walks for data/cursor, items/timestamps and type/phase/text/content | Collect page, turn and item slots once each; content parts need only text | `codex_read`, `read_turn` and `item_text` index the map | 1 after parse vs 0 |

J closed for member traversal. `test_impl.py` passed 141/141 on each backend before the change and 143/143 after it. The two added raw-response fixtures exercise escaped duplicate keys and nested objects with colliding field names. The SHAPE-DIFF-26 timing ratios predate this change.

## SHAPE-DIFF-27 ABI

| Row | Generated vs hand before this change | Plan implemented | Status |
| --- | --- | --- | --- |
| ABI | Pruv wrote ten words per turn for the host to decode. Hand finish wrote JSON directly. | Render read success JSON from the kept turns in Pruv. Pass its bytes through the host and retain the distinct read failure packet. | closed |
| U8c | Pruv checked a Broken case at runtime. Hand clipped at a character boundary. | Use `floor_char_boundary`, prove the clip loses at most three bytes and a clipped reply has at least 32,765 bytes, and remove Broken. | closed |

## SHAPE-DIFF-27 perf

measure_r09 --rounds 7 (work/shapediff27/perf_cells.json, main 69fadaff compiler, load1 4.5-5.4, lock): perf_gate FAIL,
8 of 8 cells above hand. rs/rust M time 1.678x, M rss 1.079x, L time 1.342x, L rss 1.079x; rs/llvm M time 1.647x,
M rss 1.091x, L time 1.181x, L rss 1.050x. A repeat gave the same (M 1.75x, L 1.40x).
A/B at the J-only commit 6924d196 (same load, same harness): rs/rust M time 1.079x, L 1.267x; rs/llvm M 1.090x,
L 1.130x. So J helped (M 1.104x -> 1.079x) and the ABI commit added about 1.4 ms per M read while its CPU time is
unchanged (100 M reads: user 0.14 s vs 0.15 s, wall 0.22 s vs 0.36 s).
Cause (macOS `sample` of the rs/rust runner, 400 M reads): 34% of samples sit in the runtime's `pruv_ev_end`
(root_gen.rs ~912) in `thread::sleep(1 ms)` while it waits for the child's stdin writer thread to finish (the R33
grace loop `while !h.is_finished() && now < until { sleep(1 ms) }`); at the J-only commit the same loop takes 9%.
The JSON render is cheap (`output::put` 12 of 751 samples). Rendering in Pruv makes `finish` return sooner, so
`transport::close` now reaches the writer join before that thread has finished and pays a 1 ms sleep quantum per
read. The hand drops the child's stdin and waits without a sleep loop. This is a pruvc-rs runtime row (R33 join
poll), not a bench row; per cell: M/L time on both backends = R33 join poll + R28-R31 (queue copies, 4 KiB send
pieces with a condvar deadline) + LLVM handle re-box (rs/llvm only); rss cells = R28 receive queue next to the
64 KiB bench buffer. No bench change works around it.

## SHAPE-DIFF-27 review (Codex, generated root_gen.rs vs hand, no verdict asked)

Open rows (carried to SHAPE-DIFF-28; none was introduced by J/ABI except where noted):
- R27-1 list ABI: `list::build` still writes 9 words per row plus a text buffer that the host re-assembles
  (host/src/lib.rs `render`); the hand writes each Row straight to the output. Same redesign as the read ABI.
- R27-2 finish shape: generated clips the prompt and checks the 200-turn cap at admission and outputs by reverse
  index; the hand clips in `finish`, then `take(200)`, `truncate`, `reverse` (hand/codex.rs 675-681).
  SHAPE-DIFF-44/45: `h.turns.truncate(kept); h.turns.reverse();` plus a forward loop verified once at Mac load ~8, but at
  load 18-26 (Mac, 383 s) and on a PC lane it gave verify_unknown (timeout) in the plan items loop of `finish`
  (read.pruv:169-175, also with the plan facts named in the invariant instead of `ok(h)`); reverted, still OPEN.
  SHAPE-DIFF-46: the same change verified on a quiet PC lane (WSL load ~4-6; rs/rust and rs/llvm 165/165, 378 s), but
  on the Mac at load 4.6-6.5 it gave verify_unknown again at read.pruv:174 (`start + len` overflow, `output::put` and
  `output::literal` preconditions, plan loop invariant). Smaller proof tried: an `assert` of the item bounds before
  `put` (with the named plan facts, then with `ok(h)`) leaves one verify_unknown, the assertion itself (Mac, 107-162 s).
  Reverted again (machine-dependent proof); still OPEN. Next: a proof shape whose plan loop does not carry the
  truncated/reversed `h` (language or verifier row, not a source workaround).
- R27-3 numbers: a member holding `1e400` (or `updatedAt: 0.0` / `0e0` / `-0.0`) is read by the tape without a
  float conversion; the hand's serde_json skips the line (1e400) or prints the epoch (0.0). Pre-existing number policy.
- R27-4 limits order: folder over 1,000,000 bytes gives `input-too-large` before `engine-missing` (hand: reverse);
  a valid line over the record cap but under 8 MiB is dropped (timeout) where hand/TS answer `[]`.
- R27-5 NUL folder: folder and cwd both `x\u0000y` give an empty read in generated/TS, `not-found` in hand.
- R27-6 oracle: a 2 MiB trim case where TS drops 3 more bytes at a U+FFFD reply end keeps 65 turns in TS and 64
  in both Rust (P3 normalization does not apply when the turn count differs); a 120-unit title cut through a
  surrogate pair is `unexplained` in oracle.classify.
Missing fixtures: duplicate `error.code/message`, `nextCursor`, `phase/content` (last wins); non-ASCII title cut;
4-byte character cut and genuine U+FFFD at the clipped reply end; separator bytes deciding the 2 MiB trim.

## SHAPE-DIFF-28 R27-1/R27-2

| Function | Pruv after | Hand | Difference | Reason |
| --- | --- | --- | --- | --- |
| `list::build` | Select up to 50 raw entries, validate each id and append each accepted row to the same JSON byte vector. | `list_rows` collects a `Vec<Row<'_>>`. `render_rows` writes those rows to one byte vector. | Fused selection and rendering (B / B-LLVM). | R-6g9-18 supports a **local** vector of borrowing structs, but a function cannot return it. A `list_rows(s: str) -> Vec<Row>` probe with `Row { thread: ref str }` reports `type/borrow_signature`, “borrowed type or from-list is not allowed here”. |
| `codex_list` | Return list JSON bytes on success and `wire_fail` on failure. | Return `Result<Vec<u8>, Fail>`. | Binary error envelope at the host boundary. | List and read now use the same byte entry ABI. |
| `render_wire_to` and harness | Write a successful array or object directly to stdout. Decode the code on failure. | Write the successful byte vector or render the error. | none on the success path | The host no longer decodes list row references or quotes their fields a second time. |
| `read::absorb` / `read::ok` | Charge the full prompt and at most 32,768 reply bytes. Move the admitted prompt into the turn. | Same charge, admission limit and prompt ownership. | none for admission and clipping | The 2 MiB admission budget bounds each held prompt before clipping. |
| `read::finish` (prompt pass) | Visit every held turn through `vec_at_mut`, preserve any reply clip flag, then truncate the prompt at its UTF-8 boundary. | Iterate over `&mut held.turns` and clip in place. | Indexed mutable access. | A `turns.iter_mut()` probe reports `type/for_iterable`: “`iter_mut` over Vec<crate::Turn> is not available yet (P16-2): only slices and fixed arrays”. |
| `read::finish` (selection and rendering) | Count the prefix within 2 MiB, retain the vector and render that prefix by reverse index. | Count with `take(200).take_while(..)`, truncate, reverse and render forwards. | **Vec truncate/reverse (no row yet)**. The unrendered tail lives until `finish` returns. | Admission proves the 200-turn bound. Probes of `turns.truncate(0)` and `turns.reverse()` each report `type/unknown_method`: “type 'Vec<crate::Turn>' has no method 'truncate'” and “type 'Vec<crate::Turn>' has no method 'reverse'”. |

The removed 100,000,000-byte cap measured unquoted text in the old packet. Each selected id, title source (name or preview) and path occupies a distinct token in a single response line. The spans are disjoint across sibling rows as well. Decoding uses at most three times the token size, and trimming and `one_line` cannot increase the length. The only extra text was one 24-byte timestamp per admitted row. Thus the old buffer used at most `3 × 8,388,608 + 50 × 24 = 25,167,024` bytes. The new loop separately proves capacity for JSON escaping using the six-byte worst case in `output::put`.

One Rust code-generation difference remains within the prompt pass. The hand calls `turn.prompt.truncate(end)` directly. This program depends on the trusted `jstr::utf8_to_string` adapter, so generated Rust uses the checked `pruv_g6_string_truncate(mem::take(&mut turn.prompt), end)` path. It checks the length and UTF-8 boundary, truncates the original allocation and returns it to the same field. Moving the call to a helper gives the same wrapper in the full program.

`test_impl.py` passed **144/144 on each default lane** (ts/oracle, hand/rust, rs/rust and rs/llvm). The harness now also compares raw list bytes whenever the Pruv and hand results agree. The three existing P4 timestamp cases still use the policy comparison. `q_mutants.py` killed **16/16** through fixture differences, with 0 survivors and 0 build errors. The original mutation sites remain active.

## SHAPE-DIFF-28 R27-3..6 output policy rows (fixtures)

Each row has an intent: (a) match the TS oracle (the hand was aligned where Pruv already matched), (b) Pruv bug (case
kept out of cases.json in fixtures/pending_sd28.json), (c) chosen accident / spec policy (named in the case).

| row | fixture | TS | hand | Pruv (rust, llvm) | intent | change |
|---|---|---|---|---|---|---|
| R27-3 | R27-3_list_overflow_member | row kept | row kept | row kept | a | hand `parse_line`/`repair_line` reads an overflowing number (`1e400`) as null like JSON.parse; it used to skip the whole reply (hand/codex.rs:281) |
| R27-3 | R27-3_list_updated_{float_zero,exp_zero,float_negative_zero} | epoch | epoch | stamp omitted | c | existing cases renamed, P4-timestamp kept |
| R27-4 | R27-4_{list,read}_folder_limit_before_missing_engine | engine-missing | engine-missing | input-too-large | c | P5-folder-limit (spec P5: bounded folder input checked before spawn), classify names it only for a folder over 1,000,000 bytes |
| R27-4 | R27-4_list_record_cap_under_line_limit | `[]` | `[]` | `[]` (SHAPE-DIFF-36) | b closed | record cap is a parse_range parameter; codex passes the line length (SHAPE-DIFF-36 entry); case in fixtures/cases.json |
| R27-5 | R27-5_read_matching_nul_folder, R27-5_read_nul_vs_lone_surrogate | empty read / not-found | same | same | a | hand tells a real NUL from a lone surrogate (re-reads the line with another stand-in; hand/codex.rs:281, `same_folder` :532) |
| R27-6 | R27-6_read_budget_separator_trim | 64 turns | 64 | 64 | a | the 2-byte reply separator decides the 2 MiB trim |
| R27-6 | R27-6_read_budget_p3_fffd_trim | 65 turns | 64 | 64 | c | P3 extended: the oldest turn may be lost only when the kept U+FFFD bytes push the total over 2 MiB |
| R27-6 | R27-6_read_reply_p3_fffd_four_byte_cut | 32,762 bytes | 32,765 | 32,765 | c | genuine U+FFFD kept before a 4-byte cut (P3) |
| R27-6 | R27-6_list_nonascii_title_cut / R27-6_read_surrogate_title_cut | 120 units / ends in a high surrogate | 120 / split char omitted | as hand | a / c | whole-character cut compared exactly; only the split scalar is P2-title-cut, any other title fails |
| missing | read_duplicate_error_code_message, read_duplicate_next_cursor, read_duplicate_phase_content | last wins | same | same | a | error mapping, next request cursor, final prompt/reply checked |

Worker run (sandbox): TS, hand, rs/rust, rs/llvm 157/157 each. Pending b-row reproduced on all four lanes.

Hand changes (SHAPE-DIFF-28, both align the hand with the TS oracle where Pruv already matched): `parse_line` /
`repair_line` / `overflowing_number` (hand/codex.rs:281-354) read an overflowing JSON number as null instead of
skipping the line (R27-3); `parse_line` re-reads a repaired line with a second stand-in so a real NUL in `cwd` is
kept and only a lone surrogate becomes null, and `same_folder` (:532) no longer refuses a NUL (R27-5).

## SHAPE-DIFF-28 review (Codex, generated root_gen.rs at fe613e7d vs hand, no verdict asked)

The review matched every list/read difference it found to an existing row (R27-1 fused list / B, R27-2 iter_mut P16-2
and Vec truncate/reverse, J, ABI, 4.3f-*, R26, R28-R33, R35, R27-3..5) and named 10 new rows:

| row | generated | hand | difference | kind | decision |
|---|---|---|---|---|---|
| SD28-R1 | `title` / `text::one_line` | `list_title` / `one_line` | hand builds a word Vec and a joined String, then re-owns the cut; Pruv collapses and cuts in one pass | extra alloc (hand) | row: the hand is the heavier side; hand changes only align with the oracle |
| SD28-R2 | `codex_list` / `codex_read_wire` after `rpc::open` | `run` (`open(..).and_then(..)`) | Pruv builds the next request before returning an `open` failure | extra alloc | fixed: the `open` failure returns before `req_list`/`req_read` (the R06 order after a good handshake is kept) |
| SD28-R3 | `quit_wire` / host | `fail_from`, `run` | hand writes code and detail to stderr before the child exits; the host prints only the code | effect order (stderr, not compared) | row: stderr is outside the compared output (common.py) |
| SD28-R4 | `output::put`, `natural` | `put` (serde_json::to_writer), `write!` | span copies between escapes, natural number from a 19-byte stack array | loop shape | row: serde_json's writer vs Pruv's; same bytes (test_impl compares raw list and read bytes) |
| SD28-R5 | `vec_push`, `string_push_str`, entry arguments | none | representation checks (`len < 2^40`) left after the 200-turn admission | extra check | row: compiler runtime check, not changeable in the bench |
| SD28-R6 | `item::owned_text` (60000000), `add_prompt` (290000000), `read_turn` (100000000) | `item_text`, `read_turn` | three length checks the hand does not have | extra check | (a) fixed in SHAPE-DIFF-29: `read_turn` no longer tests `len(x) <= 100000000`; `fold_reply` takes `len(text) <= 120000000` (the `owned_text` bound) and clips with `subview(text, 0, floor_char_boundary(text, room - sep))` instead of `text::clip_bytes` (which requires <= 100_000_000); 159/159 x4. (b) `owned_text` loop guard and (c) `add_prompt` guard stay rows for SHAPE-DIFF-30: without them the prover answers (b) verify/verify_unknown "solver gave up proving loop invariant preserved in crate::item::owned_text" at 127:88 and (c) verify/call_requires "cannot prove precondition of string_push_str" in `add_prompt` at 158:27 / 159:10. Both need `lines::parse_range` to ensure `json::doc_ordered(document)` and `json::doc_parents(document)` on its Parsed (pkgs change), so the joined parts are bounded by the source length |
| SD28-R7 | `rpc::error_class` / `access::number` | `error_class`, `is_minus_32601` | Pruv computes `negative_zero` and the integer before the digit test | extra check | fixed in SHAPE-DIFF-29: `error_class` tests `is_minus_32601` on `access::raw_span` (only a number's raw text starts with `-`), no integer or negative-zero decoding first; fixture `read_code_string` (`"code":"-32601"` answers read-failed); 160/160 on ts, hand, rs/rust, rs/llvm. The digit test itself stays R25 |
| SD28-R8 | `transport::take` (line over 8 MiB) | `read_lines` thread end | Pruv answers `read-failed` at once; hand waited for the child (timeout while it lives) | behavior | fixed in SHAPE-DIFF-29 (hand aligned with the oracle): the TS oracle and Pruv answer `read-failed` at once while the child lives; the hand reader now sends `None` on the over-cap line and `step` answers `read-failed`. Fixtures `list_oversize_child_alive`, `read_turns_oversize_child_alive` (8388700 bytes, child stays alive, timeout 1500): the old hand answered `timeout` after 1.5 s; ts/hand/rs-rust/rs-llvm 159/159 |
| SD28-R9 | harness `args` | `run` | a non-string arg panics in the harness, the hand skips it | harness input | fixed in SHAPE-DIFF-29: the harness skips a non-string arg (`filter_map(as_str)`, as the hand `run`); common.py always sends string args, so no fixture reaches it; 160/160 rs/rust and rs/llvm |
| SD28-R10 | harness `main` | `main` | harness made one stdout lock and BufWriter per request | extra alloc | fixed: one BufWriter for the whole input loop, as the hand |

After the SD28-R2/R10 fixes: test_impl ts/oracle, hand/rust, rs/rust, rs/llvm 157/157 each. q_mutants at fe613e7d: 16/16 killed
by fixture differences, 0 survived.

## SHAPE-DIFF-28 perf (c26717c7, 7 rounds, load1 3.9-4.5, /tmp/pruv-perf.lock)

perf_gate FAIL 7/8 (work/shapediff28/perf_cells.json in the main checkout): read M time 1.788x (rs/rust) / 1.635x
(rs/llvm), L 1.449x / 1.371x, rss 1.085-1.118x; L rss rs/llvm 0.907x. Same shape as SHAPE-DIFF-27 (1.68x/1.65x M).
macOS `sample` of the M request x150 (rs/rust runner vs hand): Pruv main thread 27/288 samples in `nanosleep` under
`pruv_ev_end` (R33 writer-join poll, 9%), 111/288 waiting in `pruv_g6_ev_wait` during `rpc::open`; 149 threads seen
in 4 s against 52 for the hand (per-process reader/writer threads of the event runtime, R28-R31). Hand main thread:
92/167 waiting in `Rpc::call` recv. Causes: R33 and R28-R31 (pruvc-rs runtime); the LLVM re-box does not apply to the
rs/rust cells, and the rs/llvm ratios follow rs/rust. Not worked around (bench may not change pruvc-rs).
q_mutants rerun on c26717c7 (after R2/R10): 16/16 killed by fixture differences, 0 survived.

## SHAPE-DIFF-29: R27-4 (b) record cap decision

The codex hand (`hand/codex.rs` `parse_line`, `serde_json::from_slice`) has no record cap; serde_json only has its
recursion limit 128, the same as `pkgs/parse` depth 128. The 1,048,576-record cap comes from the shared JSON package:
`json/hand/hand_json.rs` `MAX_RECORDS` (the json piece's hand has it), `pkgs/json` `JsonDocument` invariant
`len(tape) <= 6291456`, and the `records == 1048576` reject in `pkgs/parse::scan_into` (codex path `rpc::parse_line`
-> `lines::parse_range` -> `scan_into`). Decision: by the codex hand the cap goes (the json hand keeps it, so the limit
must become a per-caller bound, not a package constant). Tried in a temp copy: removing the `scan_into` reject leaves
the bound unproved:
`verify/call_requires` "cannot prove precondition of @parse::write_record (line 213) in @parse::scan_into"
(parse.pruv 884:31, counterexample `records = 1048576`, `len(tape) = 6291462`) and `verify/verify_unknown` "solver
gave up proving loop invariant preserved in @parse::scan_into (canceled)" (829:28). Proving it another way needs
`records <= len(input)` (each record starts at a distinct source byte) in `scan_into` and `JsonDocument`'s
`len(tape) <= 6 * len(source)` in place of the constant, re-proved in every access consumer (json, codex, mcp, grok,
opencode, qwen, claude). Row stays (b) with this error; the package change is SHAPE-DIFF-30 work (one pkgs write, all
consumers' tests). `fixtures/pending_sd28.json` keeps the case.

## SHAPE-DIFF-30: SD28-R6 (b)/(c) and R27-4 (b) tried (Codex writes, not applied)

- SD28-R6 (b) `owned_text` loop guard and (c) `add_prompt` guard: stay. With `lines::parse_range` ensuring
  `json::doc_parents(document)` (proves, every lines consumer passes) and both guards removed, the prover still answers
  (b) `verify/verify_unknown` "solver gave up proving loop invariant preserved in crate::item::owned_text (canceled)"
  (item.pruv 127:88) and (c) `verify/call_requires` "cannot prove precondition of string_push_str (catalog) in
  crate::item::add_prompt" (158:27, 159:10), plus `read_turn`'s invariant (221:80, verify_unknown). `doc_ordered` on
  `parse_range` does not prove: `parse::scan` (any JSON value) does not keep sibling spans in order in its ensures,
  `verify/verify_unknown` "solver gave up proving postcondition (line 32) in @lines::parse_range (canceled)"
  (lines.pruv 51:7); only `parse_object_line` publishes the order. Next step: `scan` publishes `doc_ordered` (the
  scanner writes siblings left to right), then the joined-length bound. The `doc_parents` ensures alone closes nothing,
  so it was not kept.
- R27-4 (b) record cap: stays. The json piece (`json/a5_root.pruv:93`) and codex (`rpc.pruv:84`) call the same
  `lines::parse_range` with the same bytes; above the cap json must answer error 2 (json hand MAX_RECORDS) and codex must
  accept (serde_json). No argument tells the two apart, so the cap needs a per-caller entry or a cap parameter in
  `lines::parse_range` / `parse::scan` (the record checks are at parse.pruv 374 and 412 on this path, and `scan_into`
  884). Removing the `scan_into` reject alone still gives `verify/call_requires` "cannot prove precondition of
  @parse::write_record (line 213) in @parse::scan_into" (884:31, counterexample records = 1048576, len(tape) = 6291462)
  and `verify/verify_unknown` (829:28). The unbounded scan needs the loop invariant `records <= p - lo`, the ensures
  `result.records <= hi - lo`, and `write_record`'s index requires stated over that bound, plus the `JsonDocument`
  invariant `len(tape) <= 6291456` widened for every access consumer. `fixtures/pending_sd28.json` keeps the case.

## SHAPE-DIFF-31: SD28-R6 (b) fixed, (c) stays

- SD28-R6 (b): fixed. `owned_text` has no `len(out) <= 60000000` loop guard (hand: plain `while` over the parts).
  With `scan` ensuring sibling order (pkgs/RESHAPE.md SHAPE-DIFF-31) and `parse_line` / `absorb` / `read_turn` /
  `owned_text` requiring `doc_ordered` and `doc_parents`, the joined length is bounded by the parts' source spans
  (`util::field`, `str_at` and `sibling` publish their results); the 120000000 result bound stands. Codex write.
- SD28-R6 (c): stays. `add_prompt`'s guard removed alone gives `verify/call_requires` "cannot prove precondition of
  string_push_str (catalog) in crate::item::add_prompt" (item.pruv 168:10) and `verify/ensures` (168:3): the
  contract of `parse_range` does not say every record inside an item's content array lies in the item's span
  (`doc_parents` is per direct parent). Carrying nested spans and the root parent through `parse_line` gives
  `verify/ensures` "cannot prove postcondition (line 81) in crate::rpc::parse_line" (rpc.pruv 85:3).
- R27-4 (b): stays (SHAPE-DIFF-30 entry; needs the cap parameter and the wider tape invariant, SHAPE-DIFF-32).
- test_impl 160/160 on ts/oracle, hand/rust, rs/rust, rs/llvm; q_mutants 16/16 differential-killed (worker run).

## SHAPE-DIFF-33

- R6 (c): stays. An opaque `json::doc_nested(d)` (every record inside t's skip range lies in t's span) ensured by
  `lines::parse_range` and carried through `parse_line` / `absorb` / `read_turn` gives, in item.pruv,
  `verify/invariant_preserved` at 97:32 in `item_fields` (opaque `@json::doc_members` not revealed there) and
  `verify/verify_unknown` (canceled) at 98:35, 145:35 and 146:24 in `item_fields` / `owned_text`. `add_prompt` keeps
  its length guard. Next try: reveal `doc_members` in `item_fields` and use `doc_nested` only at `add_prompt`.
- R27-4 (b): stays (not started, 2-hour cap).
- test_impl 160/160 with the json parse entry change (pkgs/parse `validated` flag; codex keeps `parse::parse`).

## SHAPE-DIFF-34

- R6 (c): stays. The SD-33 next try (reveal `doc_members` in `item_fields`, `json::doc_nested` ensured by
  `lines::parse_range` and used only at `add_prompt`) gives `@pkg/lines/lines.pruv:65:7 verify/verify_unknown`
  "solver gave up proving postcondition (line 34) in @lines::parse_range (canceled)" and `item.pruv:266:15
  verify/verify_unknown` "solver gave up proving assertion in crate::item::read_turn (canceled)". Missing fact:
  `owned_text`'s joined length bounded by the item's byte span plus separators (today only the 120000000 bound).
  `add_prompt` keeps its length guard. Not applied.
- read cells CPU: `output::put` classifies each byte with one load from a constant `[u8; 256]` escape table (0 copy,
  117 `\u00xx`, else the second byte of the short escape), as serde_json's `ESCAPE` table; the if-chain is gone.
  pkgs/jstr `decode_append` scanned-mode run loop tests only `!= 92`. Same output; test_impl 160/160 x4.
- perf (measure_r09 --rounds 7, load1 about 3, /tmp/pruv-perf.lock; main checkout work/shapediff34/perf_cells.json):
  perf_gate FAIL 6/8. rs/rust M time 1.058x, M rss 1.005x, L time 1.147x, L rss 1.017x; rs/llvm M time 1.051x,
  L time 1.064x (M rss 0.990x, L rss 0.825x pass). Down from 1.79x / 1.45x M / L time at SHAPE-DIFF-28. No new
  sample was taken; per cell the cause is the one sampled at SHAPE-DIFF-27/28: M/L time = R33 writer-join poll
  (`pruv_ev_end` `sleep(1 ms)` in the generated runtime) + R28-R31 (per-process reader/writer threads, queue copies,
  4 KiB send pieces); rss = R28 receive queue beside the 64 KiB bench buffer. pruvc-rs runtime rows, not bench rows.
  codex is not at 0 differences (R6 (c), R27-4 (b) open), so no Codex review was run.

## SHAPE-DIFF-35

- R6 (c) closed: `item::add_prompt` drops `|| len(x) > 290000000 - len(prompt)` (hand: `if !text.trim().is_empty()
  { push "\n\n"; push text }`); requires `len(prompt) + 2 + len(x) <= 300000000`. The bound comes from source spans:
  `item_fields` ensures text/content are direct children of the item, `direct_text` is bounded by its field span,
  `util::children` + lemma `util::part_step` keep a part inside its array, pred `joined` carries the decoded length
  (record 0 charged once) through `owned_text` and `read_turn`. No hand change. test_impl 160/160 x4, q_mutants 16/16.
- R27-4 (b) tried (cap parameter in parse::scan / lines::parse_range, tape bound widened): failed on codex/item.pruv
  owned_text ensures and claude entry.pruv:245 / import.pruv:344 loop invariants that lean on `len(tape) <= 6291456`;
  all reverted. Carried to SHAPE-DIFF-36.

## SHAPE-DIFF-36

- R27-4 (b) closed: `parse::scan(input, max_records)` and `lines::parse_range(data, lo, hi, max_records)` take the record
  cap as a parameter (the `id == 1048576` rejects in `record` / `open_container` compare against it; no other per-record
  work). `rpc::parse_line` passes `t.hi - t.lo` (every record starts at a distinct byte, so the hand's uncapped
  `serde_json::from_slice` is matched); json a5/q roots, mcp root/perf_root and qwen entry keep 1048576 (json keeps
  error 2 at 1048577 records). `JsonDocument` tape bound widened to `len(tape) <= 100663296`; proofs restated (no
  run-time change) in access, codex item, claude entry and opencode util::child_end / entry::count_tools.
  Case `R27-4_list_record_cap_under_line_limit` moved from fixtures/pending_sd28.json to fixtures/cases.json.
  No hand change.
- parse::record word-at-a-time scan and codex perf not done (carried to SHAPE-DIFF-37; Mac load 24-55 during the bundle).

## SHAPE-DIFF-37

- parse::record word-at-a-time scan: `parse::string_token_valid` calls the new `parse::skip_to_escape` (serde_json
  `SliceRead::skip_to_escape`: first-byte check, 8-byte SWAR words, byte tail; caller `pos == end` EOF error) (pkgs/RESHAPE.md SHAPE-DIFF-37). No hand change.
  test_impl 161/161 on ts/oracle, hand/rust, rs/rust, rs/llvm (Mac).

### SHAPE-DIFF-37 review (Codex gpt-6.2-astra xhigh, research 2156da84)

Per-function review of the generated Rust (before `skip_to_escape`, with the first `skip_words` draft) against
`hand/codex.rs`, 32 rows N1-N32; 27 name known rows (R13, 4.3f-*, SD28-R*, TH, R28-R33, UL, J, R27-*, SL, R20, R35,
R02, R25, ST, R05, IT, R26, R15, P16-2, ABI, 4.4e-*). New rows:
- CLOSED SD37-N1 (SHAPE-DIFF-38: `pkgs/parse` `record`/`open_container`/`container`/`scan_records`/`scan` and
  `lines::parse_range` take a per-caller `max_depth` (1..=128); `rpc::parse_line` passes 127 as serde_json, json/mcp/qwen
  keep 128. Fixtures `SD37-N1_list_nesting_127` (accepted) and `SD37-N1_list_nesting_128` (hand and Pruv skip the line,
  TS `JSON.parse` has no limit: policy P9-nesting-depth in oracle.py, `pruv-internal/notes/bench/l3/codex/Q_README.md` and CODEX_IMPORT_SPEC P9)). Was:
  OPEN FIX SD37-N1 (behavior) nesting limit: `pkgs/parse` `open_container` rejects when `depth == 128` (root at depth 0,
  so a line with 128 nested containers is accepted); serde_json 1.0.154 `remaining_depth = 128` is decremented before
  the zero test, so the hand rejects the 128th nested container and skips that line. The oracle (`JSON.parse`) has no
  limit and the json hand (`json/hand/hand_json.rs` `MAX_DEPTH`) matches pkgs/parse, so no hand change; the codex
  path needs a per-caller depth bound as R27-4 (b) did for the record cap. No fixture has a 128-deep line (missing case).
  Carried to SHAPE-DIFF-38.
- N2 word scan: closed by `parse::skip_to_escape` (first-byte check, `pos + 8 <= end` words, byte tail) except the
  `trailing_zeros() / 8` jump into the hit word (gap SD37-TZ; the byte tail rescans that word).
- N3 `harness.rs` `main` (test driver: `unwrap` on mode/binary, argument building before the thread id check): not the
  product path; no change.
- N7 compiler runtime `pruv_proc_spawn_in` / `pruv_proc_batch` (Unix SIGPIPE ignore before the first spawn, Windows
  `.bat`/`.cmd` reject): pruvc-rs runtime, no RUST_PARITY row yet; bench may not change it.
- CLOSED SD37-N11 `root.pruv` list/read: after the open failure return, the `if ctl.fail == 0` around
  `ctl.stage = 3/4; rpc::closed(..)` is dropped (the request builder does not take `ctl`), as the hand `rpc.call(..)`
  after `open(..)?`. No hand change.

## SHAPE-DIFF-40

- SD34-PB: `rpc::step` calls `transport::receive_until(l, slot, overall, ctl.deadline, 8388608, ..)` (hand `Rpc::step`
  `recv_timeout(deadline - now)` in one call; after EOF 10 ms exit polls up to the deadline, -4 read-failed, -1 timeout).
  `Ctl.deadline = ev_now_ms(l) + ms` is taken in `start` with the overall timer, after `l = ev_refresh(move l)` (SHAPE-DIFF-42,
  R-6r-4c: a fresh reading after the spawn, as the hand `Instant::now() + ms`; was the `ev_new` reading). -1 maps to fail 5, other negative statuses to fail 6. The pump loops in `root`
  now count lines, not partial chunks or 10 ms slices.
- R28 rss (rs/rust L 1.013x-1.019x) bench part fixed: `codex_read_wire` drops `chunk` (64 KiB) and `line` before
  `read::finish` builds the output (hand `read_lines` has returned at stdout end and `call` dropped each line).
  Peak heap (counting allocator, Mac): M hand 641,228 / pruv 705,366 -> 589,094; L hand 2,319,129 / pruv 2,408,533 ->
  2,292,277. The list path keeps both buffers (hand `codex_list` builds while the response is live). The runtime
  queue part (R28/R29, pruvc-rs) is unchanged. No hand change.

## SHAPE-DIFF-41

- SD21-G1 closed (R24): with `transport::receive_until` (SHAPE-DIFF-40) Pruv waits after stdout EOF like the hand and
  the oracle. The trial case `list_init_stdout_closed` (`close_stdout`, child alive, init stage, 400 ms) now gives
  `timeout` in ts/oracle, hand/rust, rs/rust and rs/llvm (Linux lane, 1/1 each), so it is added to
  `fixtures/cases.json` (164 cases).


## SHAPE-DIFF-42

- R35 closed: `rpc::not_handled` echoes `null` for a number id that reads as an infinite f64 (`overflowing`: the token
  bytes, `str_parse_f64`, `f64_is_infinite`), as the hand `repair_line` / `overflowing_number` (codex.rs 309-339)
  repairs it to `null` before serde and TS `JSON.stringify(Number("1e400"))` gives `null`. The hand's leading-zero and
  dot guards always hold for a parsed JSON number token, so they are not repeated. New case
  `list_server_request_overflow_id` (`1e400`, `-1E400`, `7`; 165 cases). No hand change. `1.0` -> `1` (JS number text)
  stays a hand/TS difference (gap row, no language builtin).
- R-6r-4c: `start` refreshes the loop clock (`ev_refresh`) before `Ctl.deadline = ev_now_ms(l) + ms` (see SHAPE-DIFF-40).

## SHAPE-DIFF-43 perf

- measure_r09 --rounds 7, 31 rss samples, lock, load1 5.91-6.55 (main 05431018 compiler, Mac): perf_gate FAIL 4/8.
  rs/rust M time 1.006x, L time 1.002x, M rss 0.963x, L rss 0.997x; rs/llvm M time 0.999x, L time 1.011x, M rss
  0.935x, L rss 1.010x (SHAPE-DIFF-42 run 1: llvm L time 1.065x, L rss 1.017x).
- Time: one process with 300 L reads under macOS `sample`: rs/llvm 0.959x of hand wall (1.403 s / 1.463 s), rs/rust
  0.939x. Main-thread samples per bench function are at or below the hand counterpart (`rpc::parse_line` 112 vs
  `Rpc::call` 126; `output::put` 45 vs serde `format_escaped_str` 59), so the M/L cells above 1.0x carry no per-read
  source line; they are the per-process share (spawn, startup) and run-to-run spread near load 6.
- RSS: `--probe` fixed share is at or below hand (E0 llvm 1,703,936 vs 1,720,320; M1 llvm 2,899,968 vs 2,981,888).
  L peak by reads per process: x1 llvm +32 KiB, x5 llvm -32 KiB, x20 llvm +48 KiB / rust +64 KiB; the 1-3 page
  difference changes sign with the read count and between pairs, so it is allocator page placement, not a source line.
- No bench change, no hand change. Codex is not at 0 differences (open GAP rows), so no Codex review.

## SHAPE-DIFF-46 perf (run 3)

- measure_r09 --rounds 7, 31 rss samples, /tmp/pruv-perf.lock, Mac (PC lanes busy; measure_r09 is macOS only),
  main c6e83726 compiler. 04:48 start load1 4.97, rose to 23 (sibling builds): FAIL 2/8, rs/llvm L time 1.021x,
  L rss 1.202x against a hand L rss outlier (5,029,888; 5.9-6.0 MB in every other run). 05:00 rerun at load1
  5.98-7.43: FAIL 3/8, rs/rust L rss 1.011x, rs/llvm M time 1.024x, L rss 1.007x; the other 5 cells 0.981-1.000x.
- The failing cells change between runs (run 2 / 3a / 3b) and stay within 1-3 pages and 2.4 %, the same per-process
  share and page placement as SHAPE-DIFF-43. No bench change. Still not a gate: Codex is not at 0 differences.
