# LMAP-KO claudehead: per-line decisions for outside Claude sessions

Source: Lair at commit `8bd72631`, `src/backend/engine-import/claude.ts`: `droppedUser`, `claudeProjectName`,
`plainName`, `engineLine`, `humanText`, `readHead`, `titleOf`, `tailInfo`, and the title-rank and assistant-skip lines of
`readClaude` (224-225, 228-237). `oneLine` (`tail.ts`) and its helpers `width` / `space_at` / `one_line` are the
`bench/l3/tailtext` code with `u8` bytes and `usize` positions.

Files: `hand/claudehead.rs` (hand Rust, written first), `root.pruv` (same 22 functions in the same order), `harness.rs`
(cases and perf), `judge.mjs` (Node judge), `run.py` (runner), `pruv.json`.

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/claudehead/run.py                 # structure, cases, mutants, perf
python3 bench/l3/claudehead/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/claudehead/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node with type stripping and the Lair checkout (`git show 8bd72631:<file>`), or `--lair-copy DIR` holding
`src/backend/engine-import/{claude,tail}.ts`. The ranges are asserted by file line count, line number, first line and
sha256 before the judge copy `work/lair/lair.ts` is written. `--no-verify` compares the two back ends without proofs.

## Boundary with the host

The host keeps JSON parsing and the `unknown` reads, the line loop, file windows, the file system, pids,
`TurnCollector`, `ClaudePlanTracker`, folder selection and sorting. It passes one line's fields at a time. The judge
runs the pinned `readHead` and `tailInfo` over whole line lists; only the tail title is compared (`lastAt` is host).

## Behaviour: intent, accident, bug

Intent:
- `dropped_user` reads only the truncated head of a dropped line (`DROP_HEAD`, 8 KiB), not JSON, so it matches text.
- A `tool_result` block anywhere drops the whole user line.
- The first human text wins in the head; the last title of the same or higher rank wins in the tail.
- A fixed project name is trimmed (JS whitespace set; `U+0085` is not in it) and used only when non-empty.
- An empty `cwd` / `entrypoint` string counts as filled (`??=` over `str`).

Accidents of the textual match, kept as in the TS:
- A nested `"type":"user"` also matches.
- A `{` or `}` before `"type":"tool_result"` in the first block, even inside a string, ends that search.
- `trueish` matches the `isMeta` / `isSidechain` patterns by prefix.
- Any `"content"` occurrence can match the tool-result pattern.
- Project names replace per UTF-16 unit, so one astral char gives two `-`.
- An empty block string still takes a `"\n\n"` separator.

Bug (known difference KD-1, same as tailtext): `one_line` stops before a 4-byte char that would cross the unit limit,
where the TS keeps a lone high surrogate. The judge's spec column drops that surrogate. It applies to head and tail
titles too.

## Shape

Hand Rust and `root.pruv` both walk bytes as `u8` with `usize` positions (LMAPKG-S1). The runner checks function names
and order. A Pruv body reads a `str` through a `str_bytes` view (`let b: ref [u8]`), as hand Rust does with
`as_bytes()`; indexing a `str` with `usize` is rejected (`type/small_int_unsupported`).

`i64(..)` remains where Pruv accepts only `i64`: `str` indexes in contracts (`type/small_int_unsupported`), `subview`
bounds, `string_push_char`, `vec_get` and `i64` arithmetic with a `usize` (`type/type_mismatch`). Contracts also write
it in quantifier ranges and for `is_char_boundary` (not probed without it). Spelling differences: the private helpers take `str` (the
boundary contracts need it) where hand Rust takes `&[u8]`; `skip_ws` copies its start into a local where hand Rust
takes `mut i`; `trim_end` returns inside the loop where hand Rust breaks.

## Contracts

- Exact: `plain_name`, `head_step`, `title_take`, `tail_pick` (-1 iff no positive rank, else the last maximum),
  `assistant_step` (non-synthetic cases exact; synthetic by `api_error`), `title_pick` rank/field relation.
- Bounds plus a representative positive input: `dropped_user`, `engine_line`, `human_string`, `human_blocks`,
  `project_name` (length bounds, non-empty cases). Full pattern matching, trim behaviour, block join order and the
  converted bytes are checked by cases only (loop functions cannot be called in contracts, LGCF-E1).
- Length limits used by proofs: folder 549,755,813,886 bytes, fixed name 2^40; a block join over 2^40 bytes returns
  not found in both implementations.

## Results

Differential cases (PC Linux, verification on): seed 1 / 6000 random, 15,307 cases per back end (rs/rust, rs/llvm),
53 KD-1 differences, 0 unexplained. Seed 17 / 2000 random, 11,307 cases per back end, 48 KD-1, 0 unexplained.

Mutants: 23, 17 rejected by verification, 6 detected by cases, 0 survived.

Perf, smoke, PC Linux (7 rounds, ratio Pruv / hand; checksums and allocation counts equal). M head 1 KiB, L head 8 KiB
(10,000 calls each); `human_blocks` M 100,000 calls; `project_name` L 1,000,000 calls.

| cell | rs/rust | rs/llvm |
|---|---|---|
| dropped_user M | 0.464 | 0.510 |
| dropped_user L | 0.461 | 0.507 |
| human_blocks M | 0.871 | 1.040 |
| project_name L | 1.007 | 1.024 |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 6.2-11.9 at run start (loaded: 3 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | dropped_user cell=L | 0.462 (0.460-0.464) | at or under hand |
| rs/rust | project_name cell=L | 0.993 (0.993-1.004) | noise band (under median) |
| rs/rust | dropped_user cell=M | 0.463 (0.459-0.464) | at or under hand |
| rs/rust | human_blocks cell=M | 0.942 (0.927-0.949) | at or under hand |
| rs/llvm | dropped_user cell=L | 0.509 (0.505-0.511) | at or under hand |
| rs/llvm | project_name cell=L | 0.796 (0.788-0.935) | at or under hand |
| rs/llvm | dropped_user cell=M | 0.510 (0.472-0.515) | at or under hand |
| rs/llvm | human_blocks cell=M | 1.032 (1.020-1.058) | over hand in every run |
