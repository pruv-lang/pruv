# LMAP-LJ: parsers for Git `-z` output

Source: Lair commit **8bd72631**, `src/backend/checkpoints.ts`. The judge checks the lines below one by one against its
copy and runs only those lines with the types stripped. Git processes, exit codes, timeouts, output limits, error text,
records, SHA-256 and abort signals stay with the host. No ported callees.

| Lair lines | Function | Result |
| --- | --- | --- |
| 130-133 | `ref_part_keeps` | whether the ref part is kept as is (1 to 201 ASCII bytes) |
| 135-144 | `names` | half-open byte spans of the non-empty names that end in NUL |
| 21, 315-318, 328-335 | `change_list`, `status_pairs` | spans of status / path pairs after empty parts are dropped, plus the overflow flag |
| 347-352 | `numstat` | parallel vectors: added, removed, path start, path end |
| 503-510 | `tree` | parallel vectors: kind (0 file, 1 exec, 2 link), OID span, size (-1 if none), path span |

`status_pairs` keeps an unterminated tail and drops an odd last part. `diffDirect` passes `change_list()` (2000) as the
cap; `diffSnapshots` has no cap and passes `2^40`. Overflow is set only when a further full pair exists past the cap.

`numstat` and `tree` take a `str`: the host decodes the whole output once (lossy UTF-8, as the TypeScript does) and the
port returns byte spans of that `str`. A repeated path keeps its first row position and takes the last valid entry.

## Structure against hand Rust

No difference: the same byte walks (`u8` bytes, `usize` indexes, LMAPHE-S1 / R-6p-5), the same row records, one
borrowed-key map `HashMap<&str, i64>` (R-6g9-22) and one `Vec` per column. Positions stored in vectors are `i64` on both
sides (LMAPLA-G1). Both sides check `is_char_boundary` before the path view (LMAPHA-G1) and check the stored row index
before they write through it (LMAPDO-V1: a map value carries no bound).

## Known differences and gaps

| Row | Scope |
| --- | --- |
| KD-1 | JS `Number` rounds a large count or size, or gives `Infinity`. The port's spec is `min(BigInt(digits), i64::MAX)`. The judge compares path order and the other fields with Lair and judges the numbers against the spec value. |
| LMAPDO-V1 | `map_get` gives no fact about the stored value, so the row check above is a run-time branch. |
| LMAPLJ-C1 (LMAPKF-C1, LMAPFU-V1, LMAPGS-E1) | `ref_part_keeps`, `names` and `status_pairs` pin boundary values. Span order and the full ref verdict are not restated in contracts. `numstat` and `tree` only state the column lengths and an upper bound, which an empty result satisfies: there is no fact that `map_get` on an empty map gives `None`, so even the first row cannot be proven to be pushed. These parts are covered by the cases and mutants. |

## Run

Needs Node 22.13 or later, Rust, Clang and a built pruvc (`PRUVC_RS`, `RUSTC`, `CLANG` override the paths). The pinned
source is read from `LAIR_REPO` (default `~/Projects/lair`). On a machine without a Lair checkout, pass a folder that
holds `checkpoints.ts` taken from the pinned commit.

```sh
python3 bench/l3/gitzparse/run.py --only cases --lair-copy DIR
python3 bench/l3/gitzparse/run.py --only mutants --lair-copy DIR
python3 bench/l3/gitzparse/run.py --only perf --rounds 5 --sizes 128,8192
```

`--backend rust|llvm` picks one back end.

Last run (PC Linux): 3,159 cases per back end, hand and Pruv, 0 unexplained differences (495 are KD-1); 5 of 5 mutants
killed on each back end. Perf was a smoke run only; counted numbers are left to a serial remeasure.

## Perf (PC Linux, REMEAS-10, K=5) — superseded by REMEAS-11 below

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 16.9-39.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | names-L n=8192 | 0.867 (0.644-1.046) | noise band (under median) |
| rs/rust | status_pairs-M n=128 | 1.004 (0.869-1.139) | noise band (over median) |
| rs/rust | status_pairs-L n=8192 | 0.913 (0.816-1.085) | noise band (under median) |
| rs/rust | numstat-M n=128 | 0.975 (0.957-1.123) | noise band (under median) |
| rs/rust | tree-M n=128 | 0.986 (0.927-1.178) | noise band (under median) |
| rs/rust | tree-L n=8192 | 0.994 (0.714-1.047) | noise band (under median) |
| rs/llvm | names-L n=8192 | 0.972 (0.921-1.075) | noise band (under median) |
| rs/llvm | status_pairs-M n=128 | 0.920 (0.697-0.965) | at or under hand |
| rs/llvm | status_pairs-L n=8192 | 0.953 (0.889-0.988) | at or under hand |
| rs/llvm | numstat-M n=128 | 0.549 (0.543-0.702) | at or under hand |
| rs/llvm | tree-M n=128 | 0.777 (0.743-1.050) | noise band (under median) |
| rs/llvm | tree-L n=8192 | 1.513 (1.499-1.830) | over hand in every run |

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 0.1-0.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | names-L n=8192 | 0.996 (0.963-1.059) | noise band (under median) |
| rs/rust | status_pairs-M n=128 | 0.894 (0.866-0.899) | at or under hand |
| rs/rust | status_pairs-L n=8192 | 0.807 (0.787-0.809) | at or under hand |
| rs/rust | numstat-M n=128 | 0.990 (0.985-0.999) | at or under hand |
| rs/rust | tree-M n=128 | 0.910 (0.903-0.918) | at or under hand |
| rs/rust | tree-L n=8192 | 0.948 (0.942-0.952) | at or under hand |
| rs/llvm | names-L n=8192 | 1.025 (1.007-1.043) | over hand in every run |
| rs/llvm | status_pairs-M n=128 | 0.883 (0.864-0.890) | at or under hand |
| rs/llvm | status_pairs-L n=8192 | 0.875 (0.873-0.883) | at or under hand |
| rs/llvm | numstat-M n=128 | 0.504 (0.499-0.507) | at or under hand |
| rs/llvm | tree-M n=128 | 0.722 (0.715-0.725) | at or under hand |
| rs/llvm | tree-L n=8192 | 1.664 (1.652-1.666) | over hand in every run |
