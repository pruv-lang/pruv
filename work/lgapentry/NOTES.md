# LGAP-ENTRY notes (sub-session, branch lair/read-and-do-that-bundle-4077)

Worktree: /Users/spica4345/Projects/.lair-worktrees/pruv-4077fded
Merged first: lair/read-and-do-that-bundle-3d3e (SD-LANG-39F, includes SD-LANG-38).

## LG-3 design (borrowed `ref str` / `ref [u8]` result on a root host entry) — proposed rule R-6f-7

Today: SPEC 6g3 R-6g-11 lists "a host entry" among the positions where a `ref` type is `type/borrow_signature`,
and 6d / R-6g9-2 says borrowed views and borrowing structs never cross a host entry.

Proposed rule (Rust backend only in this bundle; LLVM / Rust bindings / raw C stay `codegen/unsupported_type`):
1. A root `pub` non-generic entry may have the result `ref str` or `ref [u8]` written `-> ref str from(p1, .., pn)`.
2. Every `from` name must be a READ `str` / `[u8]` parameter of that entry. Not allowed in `from`: an `inout`
   parameter (resizable or fixed), the first `inout` state struct, a borrowing-struct parameter, a `take` parameter,
   an owned `String` / record field. (Rule: the result may borrow only from an entry argument the host lent read-only.)
3. Rust form: `pub fn f<'a>(p1: &'a str, .., x: i64) -> &'a str` (all `from` params share `'a`; others elided),
   so rustc makes the host unable to keep the result past the borrow of its argument (the host must not outlive it).
   No copy, no `to_string`.
4. A string literal result has empty provenance and is returned as `&'a str` (a `'static` coerces).
5. Contracts: `requires` are checked on the borrowed inputs at entry as today; `ensures` over the result run on the
   returned view before it is handed back (the wrapper holds no other borrow). `--trust-callers` skips only contracts.
6. Proof: unchanged from R-6g-11 (the view is modelled as `copy(subview(..))`). `ref str` cuts are proved on char
   boundaries, so the returned `&str` is valid UTF-8 (R-6b-5a assumes the input is valid UTF-8).
7. Not covered (stay rejected): borrowing-struct results at entries, `ref [u16]` (no `ref [u16]` view type exists
   yet), `Option<ref str>`, raw_entries "c", LLVM and `--rust-bindings` (needs lane L: `{ptr,len}` into the caller's
   argument buffer; bindings must tie the lifetime to the argument), the node bridge (would copy into a JS string).
8. Ports: guards `extension_of` (kept internal today), inputs `clip` (driven by `clip_len_test`).

Debate (Codex gpt-6.2-astra high, 2026-12-04): SOUND WITH CHANGES. The shared `'a` lifetime holds (host cannot free or
mutate the source while the view lives; literal results are `'static`). Changes the final rule needs:
- Drop item 5's runtime `ensures` promise: ensures are proved in verified builds; add no check after the body (a failing
  post-check after a state write could reuse a store whose poison flag `raw_unwind_free` removed).
- Item 6: `ref str` cut from `str` needs char boundaries; cut from `[u8]` needs UTF-8 validity of the chosen range
  (verified path uses `from_utf8_unchecked`); `--no-verify` keeps the existing pre-return checks.
- `from` must be non-empty, distinct, direct read `str`/`[u8]` params (no field paths, no `from(host)`), even when only
  a literal is returned; open the borrowed.rs:290/311 host ban for the result position only.
- `raw_entries = "unsafe"` forwarders (codegen.rs raw_forward) and `--proven-entries` (`ProvenEntry::new` looks for a
  `&str`/`&[` prefix, misses `&'a str`) must declare `<'a>` and keep the same lifetimes.
- Node bridge does not expose the borrowed result (`clip_bytes` returns an owned String).
Not implemented: time cap (needs borrowed.rs, codegen raw/proven forwarders, SPEC 6g3 change, tests). Next bundle.

## Rows

Rust backend (this bundle):
- LG-11 done: SPEC R-6f-8 (`Option<String>`, `Result<String, E>`, `Result<Option<String>, E>` entry results by
  value, E a plain host value). Enum-with-Vec results were already R-6f-3 (textout `Outcome` compiles as a pub entry).
  unblocked: paths `linux_start_id`, `ps_start_id` (scratch copy with `pub fn`, generated Rust passes rustc).
- LG-13 done: SPEC R-6f-9 (read `&Vec<String>` / `take Vec<String>` entry params, 2^40 length checks per element).
  unblocked: textout `serialize_exec_start(words: Vec<String>) -> Result<String, UnitError>` (needs LG-11 too),
  textout `parse_args(argv: Vec<String>) -> Outcome` (scratch copies with `pub fn`, rustc ok).
- LG-10 done: SPEC R-6f-11 (read `Option<[u16]>` entry param). Rust form is `&Option<Vec<u16>>` (the R-6e-31d read
  form), not the hand `Option<&[u16]>`. unblocked: inputs `valid_effort(effort: Option<[u16]>) -> bool` (written in a
  scratch file from the hand logic, rustc ok); the host harness must pass `&Option<Vec<u16>>`.
  Open row: emit a read `Option<[u16]>` param as `Option<&[u16]>` (hand shape; body `as_deref()` also works on it,
  but Pruv-to-Pruv calls pass `&Option<Vec<u16>>` today).
- LG-15 NOT done (R-6f-10 reserved). Admitting `inout s: String` in `check_modes` is not enough. Blockers found:
  (1) `s = string_push_str(move s, v)` on an inout param is `type/immutable` (whole reassignment of an inout
  non-struct), and `move` out of an inout needs a `mem::take` / restore story; (2) `old(s)` accepts only arrays,
  fixed arrays, vecdeque, plain structs and scalars (check.rs old operand); (3) the verifier needs an inout String
  frame (entry value, write back); (4) LLVM inout String lowering is in llvmgen.rs (not this lane). Port
  `push_escaped(take base: String, v: str) -> String` keeps its `take`/return form meanwhile.

LLVM / bindings halves for lane L (bundle 4), all `codegen/*` rejects today:
- L-LG11: C ABI for `Option<String>` / `Result<String, E>` / `Result<Option<String>, E>` entry results (R-6p-13
  String result plus a tag word), bindings `Option<String>`.
- L-LG13: `Vec<String>` read / take entry params (descriptor of R-6p-13 strings), bindings `&[String]` / `Vec<String>`.
- L-LG10: `Option<[u16]>` read param (`const uint16_t *` + len + present flag), bindings `Option<&[u16]>`.
- L-LG3: borrowed `ref str` entry result (`{ptr,len}` into the caller's argument), if R-6f-7 lands.

## Checks (2026-12-04, before the first commit)
- runtime `--sample-prefix tests/spec/r6f_` `--backend both`: 8/8 (Mac).
- `--only must_reject` (rs) and `--only g8_frontend` both backends: pass (PC lane 1).
- `cargo test --release`: all ok (PC lane).
- spec_trace `--only-rs`: 4284/4284 (Mac; r6f_11_llvm first hit `type/contract_only` from `is_some` on
  `Option<[u16]>`, rewritten with `match`).
- diff_rust `--fuzz-count 20` and m3_all `--quick` (Mac): only fails were the new keys plus mutate keys whose output
  names the temp file `mNNNNN.pruv` (the new must_reject files shift the numbering). Updated with `--update-golden`;
  per-key status summaries unchanged in diff_rust / diff_llvm / diff_parse_*; m3_all `--quick` rerun rc 0.
- `--list-rows` diff: only the 10 new rows; tests/run_all_rows.txt updated.
- bridge regen: not needed (no existing program's generated code changed: examples/runtime/g4/edge/l3/g9/bench
  diff_rust groups match the old golden).

## Audit (Codex gpt-6.2-astra xhigh)
- MUST-FIX (fixed): a read `Option<[u16]>` entry param had no 2^40 `Some` length check (owned_len_guards returned early);
  codegen.rs now treats it as an owned boundary. Pinned by gen_contains in r6f_11_u16_option_param.json.
- SHOULD (fixed): SPEC R-6f-8 now lists `f64` and value tuples as plain errors (the checker admits them); R-6e-31a
  links the R-6f-11 exception; r6f_9 runtime row now also checks the requires stop on 1000 words and pins both
  length guards.
- Checks after the fix: r6f_ runtime both 8/8, must_reject 1973/1973, g8_frontend 39/39, cargo test ok,
  diff_rust 47950/47950, spec_trace 4284/4284, m3_all --quick rc 0. Confirm audit (Codex gpt-6.2-astra xhigh): no MUST-FIX. Guard present in default /
  `--no-verify` / `--trust-callers`; internal fns and `Option<[i64]>` unchanged. SHOULD fixed: R-6f-8 now says an
  array / `Vec` error is `type/result_error_type`. NOTE kept: an entry with `Option<[u16]>` plus a struct param now also
  checks that struct's owned fields (same walk as any other owned-boundary entry; such entries were rejected before).

Scratch copies (deleted at the end): /tmp/lgap (probes, paths/textout/inputs copies, run logs).
