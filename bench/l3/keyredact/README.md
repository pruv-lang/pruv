# keyredact (LMAP-AY): provider key redaction

Lair commit **5a1b2e62**, `src/backend/provider-accounts.ts`. Ported: `MAX_REDACTED_VALUE` (l16) and `REDACTED` (l27)
as fns (LMAPAL-G2), `rememberRedacted` (l176) + `addRedacted` (l182) as one pure fn over an explicit `known` list
(`everKeys`), the guard of `registerRedactedValue` (l214) as `redactable_value`, `redactProviderKeys` (l239),
`occurrenceRuns` (l249), `mergeRunLists` (l277), `redactFoundValues` (l297), `replaceRuns` (l310), `failureTable`
(l321). Not ported: `tablesOf` (l341, below), `collectTails` / `collectHeads` / `redactScreenText` (a later bundle),
`redactProviderKeysDeep` (`unknown` walk), `acceptProviderKeys` and the key waiters, everything above l160.

| file | what |
|---|---|
| `hand/keyredact.rs` | hand Rust, written first |
| `root.pruv` | the port, the same 26 fns in the same order (`run.py` checks the names) |
| `judge.mjs` | Node runs the exact Lair lines (`lair.ts`) and the spec (`spec.ts` = lair.ts + the KD-1 edit) |
| `harness.rs` | runs hand and Pruv per case line; `perf` lanes (hand / Pruv timed in alternation, allocs counted) |
| `run.py` | 119 source lines in 5 ranges asserted at 5a1b2e62 (number, first line, hash), cases, compare, mutants, structure, perf |

Run: `python3 bench/l3/keyredact/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N]
[--sizes M,L] [--mutants a:b] [--no-verify] [--lair-copy DIR]` (`--lair-copy` = a folder holding
`src/backend/provider-accounts.ts` at 5a1b2e62, for lanes without the Lair repo; perf alone needs neither).
Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/keyredact/run.py --only perf --rounds 15'`.

## Shape

- Module sets → params. `everKeys` / `everKeysEscaped` are `keys: Vec<String>` / `escaped: Vec<String>`
  (`!everKeys.size` → `keys` empty). `rememberRedacted` → `redacted_forms(value, known)` returning the forms it would
  add, split into the entries `redacted_new_forms` / `redacted_new_escaped` (LMAPAH-G1: no struct with owned fields as
  an entry result). The judge's `A` case runs the TS on `everKeys = known` (and their escaped forms) and reads the set
  additions in order.
- `Int32Array` → `Vec<i64>`. `JSON.stringify(value).slice(1, -1)` → `json_escaped` by hand in both (`"` `\\` `\b` `\f`
  `\n` `\r` `\t`, other C0 as `\u00xx` lowercase hex, everything else as is).
- `length >= 4` / `<= 16 * 1024` count UTF-16 units: `units` counts 1 per lead byte and 2 per 4-byte lead.
  `/[\r\n\u0000]/` is a byte test (`has_break`).
- `redactProviderKeys` drops the `text.includes(key)` prefilter: a form that is not in the text gives no runs, so the
  `found` list only skips work (`occurrenceRuns` itself starts with `indexOf` and returns `[]`). The keys pass then
  the escaped pass is the same order as `found` (keys first), and merging is order-free anyway (runs are a union).
- Escaped forms go into a list, not a Set. `json_escaped` is injective, so the escaped form of a new value (not in
  `known`) is never one already registered for a known key, and the trimmed form is a different value, so the TS Set
  never drops a form the port adds (judged by the `A` cases).
- Helper splits forced by language rules, mirrored in hand: `add_trimmed` (a `subview` is only allowed as a call
  argument), `form_runs` (a `Vec<String>` element only as a borrowed call argument), and the run builders
  (`occurrence_runs`, `merge_run_lists`) keep the last run in locals `open, begin/lo, end/hi` and push it when the
  next one does not touch, instead of writing `runs[runs.length - 1] = i` (no Vec element writes). Same output: the
  last run is only ever extended until a non-touching one starts.
- Lengths are capped at `MAX_TEXT` = 2^30 bytes in both (verifier bounds); a text over 1 GiB is out of scope.

### tablesOf

Lair's `tablesOf(form)` caches `{fail, reversed, reversedFail}` per form in a module `Map`; `redactProviderKeys` only
reads `.fail`, which is exactly `failureTable(form)`. The judge's glue is `tablesOf = form => ({ fail:
failureTable(form) })` (same table, no cache). Hand and Pruv recompute `failure_table` per form per call; perf is vs
hand, not vs TS, so the missing cache costs both sides equally.

### Bytes and units

TS runs KMP over `charCodeAt` (UTF-16 units); the port runs it over UTF-8 bytes. For well-formed text (all a `str`
can hold) the result text is equal:

1. Encoding is a bijection per char, so `form` occurs in `text` at unit offset u iff the UTF-8 bytes of `form` occur in
   the bytes of `text` at the byte offset of u: a unit match covers whole chars (a well-formed form starts with a
   non-low-surrogate and ends with a non-high-surrogate, and the text is well-formed, so it cannot start or end mid
   pair), and the bytes of whole chars are the concatenation of their encodings.
2. Conversely a byte match starts and ends on char boundaries: UTF-8 is self-synchronizing (lead bytes `0xxxxxxx` /
   `11xxxxxx` never equal continuation bytes `10xxxxxx`), so the first byte of the form (a lead) matches only a lead,
   and the match ends where the form's last char ends. So the occurrence sets are the same up to the unit↔byte map.
3. That map is strictly increasing, so overlap / touching (`start <= last end`) and the merge order are preserved; the
   runs are internal (never returned by an entry that the TS returns in units, except `failure_table`, below), and
   `replaceRuns` cuts the text at the same chars, so the output text is the same string.

`failureTable` is an entry; its table is over the pattern's bytes, and the judge runs the TS `failureTable` on the
byte string (each UTF-8 byte a char), the alphabet the port's KMP uses.

## Known differences (judged by spec)

| row | kind | TS | port | judge |
|---|---|---|---|---|
| KD-1 | accident (Unicode trim) | `value.trim()` strips Unicode white space (U+00A0, U+2028, U+3000, U+FEFF, ...) | ASCII 9..13 and 32 | spec.ts replaces `value.trim()` with an ASCII regex. 11 `A` cases |
| KD-2 | intent (`str` is UTF-8) | a key may hold a lone surrogate; `JSON.stringify` then writes `\udXXX` | unreachable: a `str` has no lone surrogate, so no `\udXXX` escape is ever produced | cases are well-formed; the judge flags any non-well-formed result (`LS`): 0 |

## Results (2026-12-04, pruvc at 01de78ab = main e45)

- Source: 119 lines in 5 ranges match 5a1b2e62. Structure: 26 fns in root.pruv, 26 in hand, same names, same order.
- Cases: 4782 (C 1, G 1025, A 1125, T 213, M 311, F 1096, R 1011): guard lengths 3/4/5 units and 16383/16384/16385
  with 2/3/4-byte chars, `\r` `\n` NUL, trim with every ASCII space and Unicode spaces, every C0 byte and `"` `\\`
  in escapes, `aa` / `aaa` / periodic patterns, keys sharing a prefix or suffix, a key inside another key, touching and
  overlapping runs, non-ASCII mark `[가림]`, empty forms / text / key lists, plus 3000 random cases.
  **rs/rust: 0 unexplained differences, rs/llvm: 0 unexplained differences** (KD-1 11, LS 0). All fns verify on both.
- Mutants (22 edits of root.pruv): all killed. Rejected by the verifier 4 (max_16k, ws_vt, esc_hex: ensures;
  merge_keep_end: overflow); detected by cases 18 (units_astral, guard_ge4, guard_break_nul, esc_ctrl, esc_ff,
  trim_len4, trim_known, known_skip, fail_back, kmp_reset, runs_touch, merge_touch, runs_last, merge_order, skip_empty,
  no_keys, escaped_off, mark_text). merge_tie (`<=` → `<` in the merge pick) was dropped as equivalent: on a tie both
  runs start together, and either order merges to the same run.
- Perf (PC Linux lane, x86_64, rustc 1.99.1, 15 rounds, hand / Pruv alternated, median, ratio = Pruv / hand). Allocs
  equal except provider (893 / 892 at M, 1774 / 1773 at L).

| back end | cell | M 64 KB | L 4 MB | gate |
|---|---|---|---|---|
| rs/rust | redactProviderKeys | 0.644 | 0.702 | on, ok |
| rs/rust | redactFoundValues | 0.694 | 0.754 | on, ok |
| rs/rust | failureTable | **2.018** | **2.694** | on, **fails** (LMAPAY-P1) |
| rs/rust | mergeRunLists | 0.923 | 1.044 | on, L over by 4% |
| rs/rust | redactableValue | 0.999 | 1.003 | on, ok |
| rs/llvm | redactProviderKeys | 0.667 | 0.660 | off (LMAPAU-P1) |
| rs/llvm | redactFoundValues | 0.662 | 0.668 | off (LMAPAU-P1) |
| rs/llvm | failureTable | **1.345** | **1.330** | on, **fails** (LMAPAY-P1) |
| rs/llvm | mergeRunLists | 0.862 | 0.992 | on, ok |
| rs/llvm | redactableValue | 0.998 | 1.007 | on, ok |

- The `str` + `Vec<String>` entries on rs/llvm carry the LMAPAU-P1 per-call `&[String]` rewrap; with 64 / 8 forms and
  a 64 KB+ text it is lost in the search (0.66-0.67), but the cells stay off the gate until LG-LLVM-6.
- Provider / found under 1.0 on both back ends (same loops in both; cause not chased). The +1 alloc per provider call
  is most likely the `redacted()` mark (`str ! alloc` in Pruv, `&'static str` in hand); not confirmed.
- **LMAPAY-P1 (failureTable)**: the loop is `fail = vec_push::<i64>(move fail, k)` per byte over 20-60 byte keys. On
  x86_64 the generated loop copies the `Vec` header to a stack slot and back on every push (two `movaps` pairs) plus the
  2^40 length guard, where hand does an in-place `push`; the table is tiny, so the round trip is the whole cost. On the
  Mac (aarch64) the same cell is 0.88 (rs/rust) / ~0.90 (rs/llvm), so it is codegen of the moved-in / moved-out
  `vec_push`, not the algorithm. Same family as the LMAP-AG "Vec by value + vec_push 2^40 guard" row in GAPS
  (PERFRM5). Not worked around (no other shape in the language writes `fail[i]` in order).
- mergeRunLists L 1.044 on rs/rust: same push pattern, two pushes per closed run; within lane noise at M.
