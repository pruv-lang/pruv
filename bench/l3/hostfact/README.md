# P10H host facts (budget + req)

Concrete synchronous G6 host-fact signatures and adapters. Decision logic lives in Pruv (`root.pruv`, `grid.pruv`); the host
(`host.rs`, crate `hostfact_host`) only answers facts or performs side effects, and appends each call to a trace.

Run: `python bench/l3/hostfact/run.py [--rounds N] [--only gates|perf|grid] [--max-s N]` (work files in `work/`,
gitignored).

## What is measured
- Gates (`harness gates`, per py/rs x rust/llvm build): halt order (query sees the settled value 8, effects in order
  incl. duplicate ids), a query-before-settle mutant that the trace check catches, invalid-answer and small-`out`
  refusals (no write to `out` or the halted flag), close/release answers, re-entry refusal (code 9) with the guard
  cleared on unwind, req first match / invalid answer / no match with exact call sequences, and Pruv == hand lanes.
- Perf (`harness perf R`, R >= 7, median ns): `rq_find` 20000 x 10 no-match (420000 host calls) Pruv vs hand Rust vs a
  non-call control (same loops, host calls replaced by inline arithmetic); `bh_halt` sync path x 200000 (3 ids).
  Trace is off in perf, so a host fact is a plain call. Ratio = Pruv / hand.
- Grid (`--only grid`; rs/llvm prints the LLVM rejection, a language row in `req/RESHAPE.md` §3 REQ-LLVM-1): `req_grid.rs` runs the hand
  `req/hand/req.rs` `Requests::list` / `open` against the Pruv kernels `rg_list` / `rg_open` on the same world,
  S=1000/5000/20000 x M=1/10/50 (open: M=0) x none/first/last placement, 36 cells. Lanes per cell, rotated every
  round: `hand`, `nocopy` (control: the same decisions without the hand's `to_vec`), `pruv`, `prefix` (hand with S=0,
  M=0; added to Pruv as `pruv_adj` for the constant prefix the kernel does not port). Gates first: row / open equality
  and call counts on every cell, 2000 seeded differential worlds (list, open, cancelled, race), fresh query, call
  order, host failure (session observation, item list, a later observation) and re-entry refusal. Writes `work/<pair>/grid_cells.json` in
  `tools/perf_gate.py` format.

## Host signatures
| fact | signature | answer |
|---|---|---|
| `running_ids` | `(session, settled: i64) -> Vec<i64> ! alloc, io` | `[status, n, ids...]` |
| `is_quiet` | `(session) -> i64 ! io` | 0 / 1 |
| `release_held` | `(session) -> i64 ! io` | 0 / 1 |
| `next_item` | `(s, m) -> i64 ! io` | fresh item id (`s*16+m+1` in the test host) |
| `is_temporary` | `(item) -> i64 ! io` | 0 / 1 |
| `title_obs` | `(s) -> i64 ! io` | one per session |
| `rg_observe` | `() -> i64 ! io` | one sessionList observation: session count (< 0 = failure); the list is unchanged until the next non-view io call |
| `rg_s_flags` | `(i) -> i64 ! io` | bits 1 temporary, 2 external, 4 terminal cli, 8 cli engine present |
| `rg_is_temporary` | `(i) -> bool ! io` | host temporary answer for session `i` of the current list |
| `rg_s_id` / `rg_s_title` / `rg_ext_engine` / `rg_ext_thread` / `rg_cli_engine` / `rg_cli_thread` | `(i) -> ref str from(host) ! io` | in-place views (R-6p-19) |
| `rg_fork_count` / `rg_slot_count` | `(i) -> i64 ! io` | fork / engine-slot counts |
| `rg_fork` / `rg_slot_key` / `rg_slot_thread` | `(i, k) -> ref str from(host) ! io` | in-place views |
| `rg_items` | `() -> i64 ! io` | item count (< 0 = failure) |
| `rg_item_thread` / `rg_item_title` | `(j) -> ref str from(host) ! io` | in-place views |
| `rg_row` | `(j, i, ttl) ! io` | records row `j`; the host copies the id of session `i` (`i < 0` = unbound) |
| `rg_read` / `rg_cancelled` | `(thread) -> i64` / `() -> bool` | read turn count (< 0 = failure) / cancel flag |
| `rg_existing` / `rg_create` | `(i)` / `(thread, turns)` | open effects |

The grid kernels are in `grid.pruv` (manifest `grid.json`), compiled for both backends; LLVM rejects `HashMap<String, Ttl>` in `rg_list` (REQ-LLVM-1).

## Pruv entries and refusal semantics
| entry | returns |
|---|---|
| `bh_halt(inout st, session, inout out)` | 0 done; 2 invalid `running_ids` answer (len < 2, status != 0, len != n+2, id <= 0); 3 `out` smaller than `2*(n+2)` words |
| `bh_close(st, session)` | 10 + answer; 2 if the answer is not 0/1 |
| `bh_release(session)` | 0 (true), 1 (false: caller queues continue), 2 invalid answer |
| `rq_find(s_n, m_n)` | first temporary item id; -1 none; -2 invalid answer |
| `rg_list(engine)` | row count; -2 bad session observation; -3 bad item observation |
| `rg_open(engine, thread)` | 1 existing; 0 created; -2 bad session observation; -4 cancelled; -5 read failure |

`bh_halt`: SETTLE (`st[0] += st[1]; st[1] = 0`) comes first and is not undone by a refusal; refusals write nothing to
`out` and leave `st[2]` (halted) at 0. Output `out = [count, 1, 2, 3, (4, id)...]`: halted, cancelRecovery,
stopMain, then stopDelegation per running id in order, duplicates included. The harness adapter refuses re-entry
(code 9) while an entry is active.

## Status
The full request engine lives in `bench/l3/req/port/`. These grid kernels isolate the bound lookup, list rows and open decisions
(row REQ-PFX in `req/RESHAPE.md`; REQ-G6R, REQ-SNAP, REQ-TL closed by the R-6p-19 host views in `grid.pruv`).
For the P10H.6b host-view comparison, the grid took 0.006x–0.214x hand time. Against the no-copy control, 8 M/L cells stayed
above 1.0x (L3 §7.5 D116 / D117). Budget kernels (P10H, docs/L3_RESTRUCTURE_SPEC.md appendix P10H): `rq_find`
passes on the Rust backend (Pruv / hand 0.90x to 1.07x at the median once trusted shims are inlined and carry no unused
ctx guard); the LLVM backend does not (1.22x to 2.0x, the per-host-call C boundary, P17). req is unblocked on the Rust
backend only. `bh_halt` passes on the Rust backend (0.94x to 0.98x once the non-I/O G6 builtins such as `vec_get` are
inlined and carry no unused ctx guard) and is 2.1x to 2.5x on the LLVM backend (11 boundary crossings per halt, P17).
