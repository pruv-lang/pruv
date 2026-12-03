# req: Rust-shape reset (step 4.4)

Scope: L3-9 engine-import request handlers (`engine-import-sources`, `engine-import-list`, `engine-import-open`;
`reference/backend-requests-engine-import.ts`, `docs/ENGINE_IMPORT_REQUEST_SPEC.md`). Pruv: `root.pruv` and 13
`req_*.pruv` modules, 196 functions, a world / packet step machine (`req_begin` / `req_step` bundles, world seal on
every bundle, `ABI.md` L3-9 ABI v1). Hand Rust: `hand/req.rs` (new in 4.4), safe std Rust in the synchronous-fact
shape the plan targets.

**The port is blocked.** The P10H gate (synchronous G6 host facts; fresh-query / order and timing contract,
`docs/L3_RESTRUCTURE_SPEC.md:232`, `:378`, `:485`, `:529`, `:1245`) has passed only as the `rq_find` kernel on the Rust
backend (rs/rust 1.013x); rs/llvm is 1.193x (P17b / P17c pending), and no full list / open grid was run. Porting
req's decisions now would mean keeping the world / packet structure the plan replaces, or building the
synchronous-fact `RequestStore` before its gate. So 4.4 writes the hand baseline and this table; the port itself is
row REQ-PORT. Nothing in the Pruv code changed.

## 1. Structure table (hand function -> Pruv functions that make the same decision)

`R` = `root.pruv`. "Same" = same inputs to the decision and the same order of checks and exits.

REQ-PORT (2026-11-30): the rows `Engine::name`, `wire_fail`, `source_unknown`, `sources`, `list`,
`import_failure`, `timed` (list form), `source_of`, `folder_of`, `bound_session_id`, `session_threads`, `account_of`,
`read_options` (list form) (group 1) and `is_es_space`, `title_of`, `basename`, `thread_slot` (group 2) also exist in the synchronous-fact shape in `port/port.pruv` (Rust backend only,
R-6p-19 views), with the same structure as the hand function; per-row ownership / copy table in
`work/reqport/structure.md` (not committed), summary in §3 REQ-PORT. The packet product below is unchanged.

| hand `hand/req.rs` | Pruv (file:line) | Structure |
|---|---|---|
| `Engine::name` 51 | `req_open.pruv:7 key_of`, `req_fill.pruv:191 slot_name` | enum to text; Pruv reads the source's text slot |
| `wire_fail` 410 | `R:400 wire_req`, `req_wire.pruv:3 pool`, `:219 rec` | same key and message |
| `source_unknown` 414 | `R:916 after_find`, `req_error.pruv:28 unknown_pool`, `:35 unknown_rec` | same; exits before the folder check |
| `Requests::sources` 421 | `R:934 after_op1`, `req_sources.pruv:70 tabs` | same public projection; hand could move out of the owned `Vec` |
| `Requests::list` 439 | `R:327 read_done`, `R:725 list_step`, `R:265 list_done`, `req_list.pruv:655 title_at`, `:685 fin_tabs` | one title snapshot, then a fresh bound lookup per item; last write wins per id; empty title falls back. Hand: `HashMap` + `Vec::with_capacity`; Pruv: stored blocks, stable sort, binary search (REQ-W) |
| `Requests::open` 482 | `R:492 open_pre`, `R:474 open_acct`, `R:442 open_bound`, `R:508 open_cont` | source -> folder -> same-mode source check -> AI check -> account -> bound -> busy -> acquire: same order |
| `open_body` 518 | `R:547 open_fail`, `R:601 cancel_done`, `R:74 done_ev` | failure cleanup boundary; key release point differs (REQ-K) |
| `open_steps` 537 | `R:570 read4_done`, `R:624 open_step`, `R:612 open_race`, `R:529 open_recipe`, `R:408 open_done` | read -> Grok -> cancel -> fresh bound re-check -> create; race: `rm` then existing id, no clock / uuid / model / create |
| `copy_grok` 610 | `R:676-685 open_step` calls 34 / 35 | verify is a callback the copy side calls (fixed in 4.4, §3b) |
| `import_failure` 618 | `req_error.pruv:93 map_wire`, `R:709-719 open_step` | same keys for the classified codes; Pruv checks the error name before class / code |
| `timed` 638 | `R:897 after_folder`, `R:520 open_cont`, `R:580 read4_done`, `R:679 open_step` | no Pruv function; the call adapter owns timer and listener (REQ-T) |
| `source_of` 647 | `req_child.pruv:28 in2`, `R:916 after_find` | first match, borrowed |
| `folder_of` 653 | `R:881 after_folder`, `req_error.pruv:63 folder_key`, `:70 folder_default` | same |
| `bound_session_id` 664 | `R:272 next_call`, `R:363 after_op8`, `R:379 bound_hit`, `R:797-830 list_step` | temporary flag -> `is_temporary` -> candidates -> first match; hand copies the list first (REQ-B) |
| `session_threads` 684 | `R:376 after_op8`, `R:790-799 list_step`, `R:379 bound_hit` | hand compares in place; Pruv compares child op 7 `(engine, thread)` rows |
| `account_of` 711 | `R:452 acct_default`, `R:458 rows_acct`, `R:474 open_acct`, `R:642 open_step` | same branches; Pruv compares the literal `"default"` (REQ-D) |
| `read_options` 732 | `R:881 after_folder`, `R:647 open_step`, `req_child.pruv:63 in3`, `:84 in4` | same per-engine branches |
| `turns_of` 759 | `req_fill.pruv:203 gt0`, `:220 recipe`, `R:529 open_recipe` | same turn order and `tools > 0` check; hand clones bodies (could move) |
| `is_es_space` 780 | `req_fill.pruv:128 title_head` (`is_trim_unit`) | ECMAScript space units |
| `title_of` 787 | `req_fill.pruv:105 title_head`, `:151 title_pool` | title -> first prompt -> collapse / trim / 80 UTF-16 units; Pruv builds only the bounded prefix (REQ-L) |
| `basename` 830 | `req_fill.pruv:51 basename` | hand borrows `&str`; Pruv allocates a slice |
| `thread_slot` 840 | `req_fill.pruv:191 slot_name` | `engine:account` only for a non-empty account |
| `Host::*` 339-393 | child ops 1 / 3 / 4 / 7 / 8 and host calls 11, 14, 25, 27, 31, 32, 34, 35, 36 (`R:272`, `R:520`, `R:542`, `R:547`, `R:636-714`, `R:775-814`, `R:881-934`, `R:992`) | each synchronous fact is an await / call packet in Pruv; `session_list` and `is_temporary` are fresh per call on both sides |

Pruv functions with no hand counterpart (REQ-W, removed by the port; the synchronous shape uses calls, locals and
`Result` instead):

| Kind, file | Functions | Replaced by |
|---|---|---|
| world, `req_world.pruv` (27) | `m_world, cnt, wgen, next_owner, next_ticket, world_ok, initial_ok, dig, seal, act_set, inst_at, act_at, open_at, inst_find, inst_active, act_find, act_word, apply, pool_len, key_eq, open_find, open_word, open_add, open_del, open_find_rid, open_key, rel_world` | `Requests.opening` and the call lifetime |
| world, `req_open.pruv` (8) | `ev, eb0, eb, eb_cat, rel_eb, acquire_eb, busy_eb` (+ `key_of`, §1) | `HashSet` insert / remove |
| packet, `root.pruv` (31 of 54) | `mkh, out, done_same, done_ev, done_req, core_req, bad, child_end, held, held_prev, await_cost, charge, over, over_t, emit_await, emit_call_x, emit_raw, emit_call, call2, store3, item_end, load_next, open_w, thr, thrown_done, cancel_done, begin_ok, req_begin, words_eq, step_ok, req_step` | calls, locals, `Result`; budget / resume / seal are outside the port |
| packet, `req_packet.pruv` (12) | `m_req, m_bundle, rd, nsec, sec_len, sec_start, sec, empty_pool, hdr_ok, child_extra, mk, bundle` | typed arguments and returns |
| packet, `req_state.pruv` (5) | `m_ctl, new_state, state_ok, owner, pc` | the call stack |
| adapter, `req_child.pruv` (16) | `in1, in2, in3, in4, kind, call_id, seq, op, sec, table, pool, record, rows, ok, ok_any, done_tag` | direct host calls with typed results |
| adapter, `req_async.pruv`, `req_bound.pruv` | `stub` (body `return 0`) each | nothing |
| wire, `req_wire.pruv`, `req_error.pruv`, `req_sources.pruv` | `pool, rec`; `unknown, unknown_pool, unknown_rec, core_rec, thrown_rec, folder_key, folder_default`; `has_acct, nrows, dpool, drec, tlens, make_keys, tabs` | `WireError` statics; `Vec<PublicSource>` |
| packet / value, `req_list.pruv` (33) | `hget, hset, ib, sb, w_new, w_items, w_fill, w_sess, pack, pack_bound, blk, w_one, w_load, pack_units, rec_ok, chain_ok, chain_dig, w_full, chain_units, any_bound, wset, make_keys, fin_pool, fin_rec, present, has_bound, cnt, fin_tl, scmp, cmp_units, sess_order, title_at, fin_tabs` | an item `Vec`, one title map, a fresh lookup per row |
| value, `req_fill.pruv`, `req_value.pruv` | `view_ok, collapse, title_ok, view_strs_ok` (+ §1 rows); `tag_at, nullish, put, copy_slot, units, is_str_lit, rebase, copy_slot_off, truthy, slot_eq, slot_ok, slots_ok` | typed `External` / `Seed` / `Turn`, `Field<T>` for missing vs null |

## 2. Line counts

| | Lines |
|---|---:|
| Pruv `root.pruv` + `req_*.pruv` (196 functions) | 3575 |
| hand `hand/req.rs` (non-test part, 24 functions + 23 host facts) | 850 |
| hand tests (`FakeHost`, 19 tests) | 637 |

## 3. Differences left as rows

| Row | What | Where |
|---|---|---|
| REQ-PORT | partial 2026-11-30. `port/port.pruv` ports 17 of 22 §1 rows: group 1 (`sources`, `list`, the `open` prefix up to `account_of`, and their helpers) on synchronous `trusted rust fn` facts and R-6p-19 host views, group 2 (`is_es_space`, `title_of`, `basename`, `thread_slot`) as pure functions with test entries; the host crate `port/host.rs` only reads the world and records results. `port/run.py --only gates`: 2500 seeded worlds per handler (sources, list, account prefix), results and host-call traces equal to `hand/req.rs`; 20000 random texts (every ECMAScript space, multi-byte, surrogate pairs at the 80-unit cut, slash folders) for `title_of` / `basename` / `thread_slot` equal. The 5 left rows are gap rows (REQ-PORT-2). Known differences: the account entry `rq_account_req` stops after `account_of` (no Same-mode checks, those are in `open`); generated Rust panics on strings over 2^40 bytes (codegen length guard). Copies above hand, cost only: list +1 thread copy per row (a view cannot cross the `is_temporary` io call), bound title 2 vs 1 (gap G2), `engine_name` 1 String per call (gap G1, also +1 in `thread_slot`); `title_of` decodes UTF-8 in Pruv and stops at 81 units (one 82-unit buffer vs hand's two whole-text vectors); `thread_slot` requires `len(account) <= 2^39` (entry returns "" above, same class as the 2^40 guard). Rust backend only (LLVM rejects views, P17b/c). Rest done in REQ-PORT-2 (G1, G2 gone there) | `port/`, `work/reqport/structure.md` |
| REQ-PORT-2 | done 2026-11-30 (Rust backend): the 5 left rows are ported in `port/port.pruv` group 3, so all 22 §1 rows have a sync-port function. `Requests::open` 482 keeps the registry as a `HashSet<String>` field (R-6e-27, G5 gone); `open_body` 518 / `open_steps` 537 / `turns_of` 759 hand the `Seed` / `Turn` data to the host as `trusted rust struct` records `SeedRec` / `TurnRec` (R-6d-4, G3 gone); `engine_name` is a static text fn (R-6g9-19, G1 gone); the list bound title is a `String` place passed to a trusted fn (R-6d-3, G2 gone). Gate `open`: 20000 seeded worlds, results and host-call traces equal to `hand/req.rs`, plus a held-key run per world (busy stops at a strict prefix of the hand trace). Gap rows left (language, not worked around): G4 `copy_grok` 610, the verify callback cannot be a trusted fn argument, so the host fact `rq_copy_grok` runs the timed `grok_load_check` (P13); G6 no f64 / Vec of host records / `Field` / `Option<Plan>` in records: `tools > 0`, `completed_at`, plan copied or decided by the host; G7 a `String` place is not a `str` argument of a user fn (R-6d-3 is trusted fns only): `now` copied once more for `imported_at`, account kept as a `str` local; G8 `[i64]` is not a record field / does not move into `Vec<i64>`: the title is a separate `rq_create` argument, the host converts it (+1 alloc). A host entry cannot carry the registry struct (entry_signature), so `open` is private behind the one-call test entry `rq_open_req`. Known difference: thread / target / account over 2^39 bytes fail as passthrough (codegen length guard class) | `port/`, `work/reqport2/structure.md` |
| REQ-PORT-3 | done 2026-11-30 (Rust backend): the sync port is the product. Scenario host `port/scenario.rs` (crate `reqport_host`, built by `port/build_product.py`, `port/run.py --only product`): one thread per started request, each `rq_*` fact a blocking call into a deterministic driver (Mutex/Condvar baton; 60 facts answer at once, 12 are awaits that end the driver turn) that plays the leaf script and records the oracle trace and observation; the opening registry is host facts `rq_opening_insert` / `rq_opening_remove` traced as `opening.*`. test_impl (160 runs), q (2000 cases) and q_mutants (M01-M16 killed, M17 packet-only n/a) run it with 0 unexplained; hand-model rows are classified (`compare.py` `hand-model`, the projection must equal the actual observation). G4 done (P13, R-6y-8): `rq_copy_grok` takes the Pruv verify callback `timed(true, grok_load_check)` as `FnMut(str,str,str)->i64`; the hand `Result<(), ImportError>` is the i64 status 0 / -code (R-6p-18 has no Result of an enum). Compiler row (left for the language queue, not worked around): a named internal fn with `str` params passed as a callback emits only `..._name__pruv_body`, the call site names `..._name` (rustc E0425); the call site uses a closure literal. Left: LLVM run after P17b/c | `port/`, `work/reqport3/structure.md` |
| REQ-LLVM-1 | 2026-12-04: rs/llvm compile of `port/port.pruv` and `hostfact/grid.pruv` with the current compiler (views lower since P12i). The port stops at four language rows, each reproduced alone (Rust backend accepts all four): L1 a closure argument of a trusted fn (`rq_copy_grok` verify, P13-1); L2 `trusted rust struct` host records `TurnRec` / `SeedRec` (R-6d-4, layout owned by rustc; a plain Pruv struct is not a trusted fn parameter either); L3 the static text fn `engine_name` (R-6g9-19, LG1-3); L4 `HashMap<String, Ttl>` (the list titles map, also `rg_list` in the grid; P17b). With the four stubbed in a scratch copy both files compile, so nothing else is hidden behind them. Not worked around in req source. `test_impl.py`, `port/run.py --only llvm` and `hostfact/run.py --only grid` print the rejection for rs/llvm (not counted as a failure); any other LLVM compile error still fails. Repros: `work/reqllvm1/NOTES.md` (not committed). Rest: REQ-LLVM-2 (LLVM product link of `scenario.rs`, q / q_mutants / perf after the rows close) | `port/`, `hostfact/` |
| REQ-W | removed 2026-11-30 (REQ-PORT-3): `root.pruv`, `req_*.pruv`, `host.rs`, `harness.rs`, `ABI.md`, the packet tools (`dev_build.sh`, `forge*`, `gen_wire.py`), `perf_req.py`, and the packet part of `host/` (now a dependency-only crate for serde_json). The R:n / req_*.pruv:n cites in §1 refer to commit 5af30c0a. `bench/l3/perf/build_bc.sh` / `run_ab.py` (outside this bundle) still build the removed packet product | - |
| REQ-K | Pruv releases the opening key when it emits the failure `rm` (call 25, `R:557-566` via `emit_raw` `R:239`); TS / hand hold it through cleanup, cancel check and error mapping and release it once (`finally`) | `R:547 open_fail`, `R:74 done_ev` |
| REQ-D | closed 2026-11-30 (REQ-PORT-3): the only product is the port, whose `account_of` compares the host `rq_default_account()` (also on `open`); the packet literal `"default"` was removed with REQ-W | - |
| REQ-B | hand `bound_session_id` copies the whole session list (`to_vec`) because `session_list` borrows the host while `is_temporary` needs `&mut`; TS / Pruv walk one session at a time and stop at the first match. Stays a hand-model row (hand decisions unchanged); the Pruv grid kernel and the nocopy control walk in place since REQ-SNAP | `hand/req.rs:664` |
| REQ-T | hand `timed` skips the work when the cancel is already set; TS links the parent signal, starts the 20 s timer and still runs the work with an aborted child signal; the timeout does not force a failure. No signal / env in `ReadOptions`. Same on the G4 verify callback: with the cancel already set TS still runs `loadCheck` with an aborted signal and fails the copy (rm of the copied path), hand / Pruv return Abort without the call (`compare.py` REQ-T copy.verify projection) | `hand/req.rs:638` |
| REQ-X | hand host facts that can throw in TS (`session_list`, `is_temporary`, `grok_accounts`, `from_app_action`, `now_iso`, `uuid`, `model_for`) are infallible, and `create_imported` failures are all `Other(String)`; TS propagates them by site (raw / wire / cleanup then cancel) and R4-R8 drive those paths in Pruv (`R:635`, `R:698-714`, `leaf.rs:1357`) | `hand/req.rs:339-393` |
| REQ-O | `open(&mut self)` serializes opens on one instance, so a second open cannot see `busy` for a key held by a running first open (tests insert the key); TS / Pruv allow overlap | `hand/req.rs:482` |
| REQ-S | `Seed` is data, not the `fill` callback: `progress`, `status`, `usage`, nested `imported`, and keeping other `engineThreads` slots are the host adapter's job and are not checked here | `hand/req.rs` `Seed`, `turns_of` |
| REQ-L | hand `title_of` collapses the whole candidate to UTF-16 and then cuts at 80; Pruv builds only the bounded prefix. Rust `String` input cannot hold a lone surrogate | `hand/req.rs:787`, `req_fill.pruv:105-178` |
| REQ-M | a `modelFor` dependency returning `undefined` cannot inhabit hand / Pruv `String`; the model passed to `createImported` (and the created seed) reads `''`. Hand-model row in `compare.py` (REQ-PORT-3) | `hand/req.rs` `model_for` |
| REQ-G6R | closed 2026-11-30 by REQ-SNAP without record-list returns: the grid kernel (`hostfact/grid.pruv`) reads the host lists in place through scalar facts and `ref str from(host)` view facts (SPEC R-6p-19), no packed `String`. Was: a trusted G6 fact cannot return a list of records, so the lists were packed `String`s that Pruv parsed | `hostfact/grid.pruv`, `hostfact/host.rs` `rg_*` |
| REQ-SNAP | closed 2026-11-30 on the Rust backend: R-6p-19 host views (pseudo-root `@host`, every other `io` call ends a view), `bound_in` walks the host list in place and stops at the match. Grid vs hand 0.006x-0.214x, vs nocopy none / last 0.81-1.00x, `first` 0.99-1.52x (was 2.2-15x); 8 M/L cells above nocopy after one fix are L3 §7.5 D116 / D117. LLVM rejects views (`codegen/unsupported_type`, P17b/c), so REQ-PORT still waits on LLVM | `hostfact/grid.pruv`, L3 appendix P10H.6b |
| REQ-TL | closed 2026-11-30: `rg_list` builds `HashMap<String, Ttl>` once per call from the titles observation and looks it up with the borrowed `rg_s_id(b)` view, as the hand. Left: the bound row copies the title once more (`string_to_str`, a `String` field is not a trusted `str` argument; equal total allocation count, `work/reqsnap/structure.md`) | `hostfact/grid.pruv` `rg_list` |
| REQ-PFX | closed 2026-11-30 (REQ-PORT-2, Rust backend): the whole constant prefix (sources, source lookup, folder check, timers, account, opening key, seed / `title_of` / `turns_of`, `thread_slot`) is in `port/port.pruv` and measured inside the port cells `open/{1000,5000,20000}/{none,first,last}` (0.0002x-0.16x vs hand). Was: grid kernel had only the bound-lookup / row / open decisions | `port/port.pruv`, `work/reqport2/perf_cells.json` |

## 3b. Codex review (gpt-6.2-astra, high, one run)

Fixed in `hand/req.rs` (behavior differences from TS):

1. Grok verify: the hand ran `grok_load_check` after every copy and removed the copy itself. TS passes a verify
   callback; the copy side decides whether and with which home to call it, maps the failure and cleans its own partial
   copy (`R:676-685` call 35 can skip verify). `Host::copy_grok_session` now takes the callback; `copy_grok` only
   builds it.
2. Empty copy path: `rm("")` ran on failure and race; TS `if (copied)` skips it. Both sites filter empty paths.
3. `Seed.account`: an empty non-Grok account was seeded; TS seeds only a truthy account (`model_for` still gets the
   raw value).
4. Missing vs null: `ListItem` / `ListRow` `updatedAt`, `size`, `messages`, `path` and `completedAt` now use
   `Field<T>` (missing / null / value; TS omits only `undefined`); `updatedAt` takes a number or a string (`Stamp`).
5. `lastPlan`: was a string only; now `Plan` (text or raw object), included when truthy, never stringified.

Kept as rows: REQ-K, REQ-D (Pruv side), REQ-B, REQ-T, REQ-X, REQ-O, REQ-S, REQ-L (hand-model limits or port work).
P10H grid rows: none open (REQ-G6R, REQ-SNAP, REQ-TL, REQ-PFX closed 2026-11-30).
The review confirmed the list title priority and the `open` early-exit order match TS.

## 4. Results

Pruv unchanged, so these are the 4.4 baseline runs (logs in `work/reset4_4/`, not committed):

| Test | Pair | Result |
|---|---|---|
| `rustc --edition 2021 --test hand/req.rs` | hand | 19 passed, 0 failed, no warnings |
| `test_impl.py` | rs/rust, rs/llvm | 160 variants x 2 = 320 runs, 0 unexplained |
| `q.py` (300 cases, Q1-Q8, first 300 of `q_gen` 2000) | rs/rust | 300 / 300 equal |
| `q.py` (same 300 cases) | rs/llvm | 300 / 300 equal |

No perf run (the port is blocked; P10H rows in `lib/RESHAPE.md` step 4.4).

### REQ-PORT (2026-11-30, `port/`, Rust backend)

Packet product unchanged: hand 19 passed, `test_impl.py` 320 runs 0 unexplained, `q.py` 300 / 300 on rs/rust and
rs/llvm. `port/run.py --only gates`: sources / list / account 2500 worlds each and title_of / basename / thread_slot
20000 cases, all equal to `hand/req.rs` (results and host-call traces). `port/run.py --only perf --rounds 9` (02:08
KST, `/tmp/pruv-perf.lock`, rounds alternate hand / Pruv, load 6-9 during the run), `tools/perf_gate.py` PASS, 29 cells,
0 fail, 0 debt:

| Cells | Pruv / hand |
|---|---|
| list S=1000 / 5000 / 20000, M=1 | 0.16-0.35 |
| list M=10 / 50, none / last | 0.11-0.14 |
| list M=10 / 50, first | 0.005-0.022 |
| sources/1000 (fixed) | 0.71 |
| account/1000 (fixed, Grok known target) | 0.14 |

The hand `list` copies the session list per item (`to_vec`, REQ-B, a hand-model row), so the list ratios are against
that hand; the nocopy comparison is the P10H grid (REQ-SNAP, D116 / D117). No LLVM run (views, P17b/c).

### P10H grid (synchronous-fact kernel, Rust backend)

`hostfact/run.py --only grid --rounds 9` (01:50 KST 2026-11-29, load 4.77-5.72, perf lock). Pruv kernels `rg_list` /
`rg_open` (`hostfact/root.pruv`) vs `hand/req.rs` `Requests::list` / `open` on the same world, 36 cells
(S=1000/5000/20000 x M=1/10/50, open M=0, x none/first/last). Gates: row/open equality 36/36, call counts 36/36,
differential 2000/2000 worlds, fresh query 1/1, order 2/2, host failure 5/5, re-entry 2/2. `tools/perf_gate.py`:
PASS, (Pruv + prefix) / hand 0.009-0.152. Against the nocopy control (hand decisions without the `to_vec`, REQ-B)
Pruv is 0.24-0.54 at M=1 but 0.89-1.90 on none/last cells with M >= 10 and 2.2-15x on `first` cells (REQ-SNAP).
Full table and the §3.2 per-call budget: `docs/L3_RESTRUCTURE_SPEC.md` appendix P10H.6. LLVM: pending (P17b/c).

REQ-SNAP rerun (2026-11-30, `--rounds 9`, perf lock): `hostfact/grid.pruv` on R-6p-19 host views, all gates pass.
`tools/perf_gate.py` vs hand PASS (0.006x-0.214x); vs nocopy FAIL on 8 M/L cells (`first` list 1.03-1.52x, open S=20000
none / last 1.00 / 1.27x) after one host-shim fix, recorded as L3 §7.5 D116 / D117. Table: L3 appendix P10H.6b.

### REQ-PORT-2 (2026-11-30, `port/`, Rust backend)

Packet product unchanged (test_impl / q not rerun, decision code of the product not touched). Hand 19 passed,
`hostfact/run.py --only gates` all ok. `port/run.py --only gates`: sources / list / account 2500 worlds, open 20000
worlds (+ held-key busy run), text 20000 cases, all equal to `hand/req.rs`. `port/run.py --only perf --rounds 9`
(06:33 KST, `/tmp/pruv-perf.lock`, load 5.9 at start, alternating rounds), `tools/perf_gate.py` PASS, 38 cells,
0 fail, 0 debt; list / sources / account as REQ-PORT (max 0.69x), new open cells:

| Cells | Pruv / hand |
|---|---|
| open S=1000 / 5000 / 20000, none | 0.14-0.15 |
| open last | 0.14-0.16 |
| open first | 0.0002-0.001 (hand copies the whole session list first, REQ-B) |

### REQ-PORT-3 (2026-11-30, `port/` sync product, Rust backend, P13 compiler)

The packet product is gone (REQ-W); the oracle drivers run on the sync product `work/port/product` (`port/port.pruv`
on the scenario host `port/scenario.rs`, built by `port/run.py --only product`). `test_impl.py`: 160 runs,
0 unexplained (exact 150, hand-model 10). `q.py`: 2000 cases, 0 unexplained (exact 1215; hand-model REQ-L 573,
REQ-X 154, REQ-T 37, REQ-M 21), oracle deterministic. `q_mutants.py`: M01-M16 killed, M17 not applicable (packet pool
probe). Hand 19 passed; `port/run.py --only gates` all ok (open 20000 worlds, held busy 6622);
`hostfact/run.py --only gates` rc 0. `port/run.py --only perf --rounds 9` (08:27 KST, `/tmp/pruv-perf.lock`, load 5.7
at start, alternating rounds), `tools/perf_gate.py` PASS, 38 cells, 0 fail, 0 debt:

| Cells | Pruv / hand |
|---|---|
| list (27 cells) | 0.005-0.33 |
| open (9 cells, host-owned registry, G4 verify callback) | 0.0007-0.25 |
| sources / account | 0.72 / 0.13 |

Structure review (Codex gpt-6.2-astra, one run) of the generated Rust for `open`, `open_body`, `open_steps`,
`copy_grok`: no wrong code; one finding fixed (the scenario host now hands the copy side's home to the verify callback
and the load check refuses any other home), the rest are existing rows (REQ-PORT-2 guards, REQ-O, REQ-T).

### REQ-LLVM-1 (2026-12-04, rs/llvm)

Status: REQ-LLVM-1: the req port and the hostfact grid do not compile for LLVM; 4 language rows (closure argument P13-1, trusted rust struct R-6d-4, static text result R-6g9-19, `HashMap<String, struct>`), the grid only on the last; with those four stubbed in a scratch copy both compile, so no other rejection is hidden. test_impl / port run.py / hostfact grid now print the LLVM rejection instead of `pending (P17b/c)`; test_impl rs/rust 160 runs 0 unexplained, hostfact gates rc 0 on both backends, grid rs/rust gates ok. No LLVM run, so no q / q_mutants / perf cells on LLVM. Rest is REQ-LLVM-2.

| Build | rs/llvm result |
|---|---|
| `port/port.pruv` (product) | `codegen/unsupported_type` "a closure (P13) needs the Rust backend" (first of L1-L4, §3 REQ-LLVM-1) |
| `hostfact/grid.pruv` | `codegen/unsupported_type` at `grid.pruv:189` "this collection type needs the Rust backend" (L4) |
| `hostfact/root.pruv` | compiles, gates ok (unchanged) |

Runs on the Mac (PC lanes refused: free memory under 4 GB): `test_impl.py` rs/rust 160 runs 0 unexplained, rs/llvm prints
the L1 rejection; `hostfact/run.py --only gates` rc 0 (rs/rust, rs/llvm); `hostfact/run.py --only grid --max-s 1000`
rs/rust gates ok, rs/llvm prints the L4 rejection. Product code unchanged, so q / q_mutants / perf were not rerun.
