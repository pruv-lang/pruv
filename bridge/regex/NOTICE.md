# regress

Source: https://github.com/ridiculousfish/regress/tree/db6e3c73a860a8ffbe4084343e9b01f84892b4ed
(PR #228). Dual licensed under MIT or Apache-2.0. Both license files are
included in vendor/regress. SHA256SUMS covers the installed tree.

These files differ from the upstream snapshot: Cargo.toml, src/api.rs, src/classicalbacktrack.rs,
src/emit.rs, src/insn.rs and src/startpredicate.rs. The changes are described below.

The snapshot includes src, Cargo.toml, README.md and license files. The root
workspace and empty release profile were removed because the upstream tools
are not shipped. Match.group_names is public so numeric captures can be
paired with names even when multiple groups have equal or absent spans.
Two budgeted match_at entry points select the upstream executor's single
attempt instead of next_match. They reuse the existing budget accounting
and outcome conversion.

Three engine changes keep every match the same and only save work:
- A failed attempt whose program starts with single characters and then a
  greedy unbounded one-character loop (no backreferences) moves the next start
  to that many characters before where the loop stopped. Every start in
  between reaches the same loop end with fewer stopping points and the same
  continuation, so it fails too (CompiledRegex::lead_loop).
- search_utf16 and search_ucs2 run in a caller-held Scratch that keeps the
  backtrack stack, loop and group storage and writes the match offsets there,
  so repeated searches do not allocate an executor or a Match.
- search_utf16 and search_ucs2 first look for the longest run of single
  BMP characters every match contains in a row (CompiledRegex::unit_required,
  skipped when the start search already looks for it). If the text from the
  search start lacks it, no match can lie there and the search ends at once.
