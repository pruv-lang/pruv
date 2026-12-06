# Phone patch

This L3 benchmark ports the phone conversation patch decisions in Lair
`src/remote/phone-events.ts` at commit `8bd72631`: the view header key filter,
the turn window start, changed header keys, the turn plan, the turn patch plan,
the reply suffix, and the changed-parts mask. It uses Pruv base `75505cab`.
The host serializes values and enumerates object keys; it passes an empty string
where serialization gives `undefined`.

| Piece | Role |
| --- | --- |
| `hand/phonepatch.rs` | Hand Rust reference implementation |
| `root.pruv`, `pruv.json` | Pruv port with the same loops, borrowed-key tables and allocation spots |
| `lair-lines.ts`, `judge.mjs` | Pinned source lines, line-by-line assertion and the Node judge |
| `harness.rs`, `run.py` | Host adapter, case generator, both back ends, mutants and perf smoke |

## Run

Use Python 3, Node with `node:module.stripTypeScriptTypes`, Rust, Z3, LLVM clang
and the repository's rs compiler (`PRUVC_RS` and `PRUV_CLANG` select paths).
From the Pruv copy root:

```sh
python3 bench/l3/phonepatch/run.py
```

Without `--lair-copy` the driver reads the pinned file from the local Mac Lair
checkout. For the PC Linux runner, put the file at
`bench/l3/phonepatch/lair-copy/src/remote/phone-events.ts` (untracked, so it is
exported; `work/` is not) and delete it afterwards:

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/phonepatch/run.py --lair-copy bench/l3/phonepatch/lair-copy'
```

`--only cases|mutants|perf` selects one step. The default seed is 1 with 1,000
random sets and seven perf rounds. The judge asserts lines 50, 155-161, 770-778,
781-828 and 1261-1286 before running them. `turns_plan` cases feed the already
selected window into `diff`.

Result on PC Linux: hand Rust, rs/rust and rs/llvm each 5,366 cases with 0
unexplained differences; 3/3 rs/rust mutants killed.

## Known differences

- JS compares prefixes in UTF-16 code units. An old reply ending in an unpaired
  high surrogate can be a prefix of a new reply that splits a character there.
  The judge checks that behaviour in Node only: a UTF-8 `str` cannot hold the
  input. For representable strings the append offset is a UTF-8 byte count.
- The judged domain is Lair-shaped unique own keys with JSON turns and activity
  items. Inherited prototype keys, `__proto__` assignment effects and custom
  `toJSON` hooks are outside it.

## Contract gaps

- `header_changes`: the length bound, and the changed / unchanged answer for one
  base key with no new keys. Union order and completeness of indexes for general
  input are not proved.
- `turns_plan`: result length relations, `!removed` for an empty base, and the
  one-new-turn answer for an empty base with a non-empty text. There is no fact
  that `map_get` / `map_contains` / `set_contains` on an empty table give
  None / false (LMAPFU-V1, LMAPJR-V2), so "empty base: every `base_at` is -1"
  and "empty new window: `removed` iff the base is non-empty" are not proved.
  Last-duplicate selection, value comparison and removal in general are not
  proved either.
- `turn_patch_plan`: empty vectors on a whole-turn answer, length bounds,
  `!whole` for empty keys and activity, and the one-new-field answer. "A key
  missing from an empty `after` sends the whole turn" is not proved (same
  LMAPJR-V2 gap). General whole-turn conditions and index completeness are not
  proved.
- `header_key`, `window_start`, `reply_delta` and `changed_parts` state their
  return rules. Entry requires only bound lengths; they check no per-element
  JSON value or key uniqueness.

## Shape and language notes

- Loops over `Vec<String>` use `usize` counters in hand Rust and `i64` in Pruv:
  `vec_get` takes an `i64` index (LMAPKO-G1, LMAPKG-S1 family). The byte walk in
  `reply_delta` uses `usize` and `u8` on both sides.
- Returning a `ref str` from a `Vec<String>` element is refused
  (`type/borrow_signature`, LMAPGI-G1), so both sides compare in place and
  return `bool`. Value `if` and `vec_get` calls are refused in contracts.
- Result structs with `bool` and `Vec<i64>` fields and borrowed-key tables build
  on both back ends; LMAPHM-G1 and LGOWNOUT-L1 did not reproduce.

## Perf smoke (PC Linux, 7 rounds, not counted)

| Cell | rs/rust | rs/llvm | rs/llvm, raised malloc thresholds |
| --- | --- | --- | --- |
| `turns_plan` M (512) | 1.07x | 1.30x | 0.45x |
| `turns_plan` L (16,384) | 0.99x | 4.16x | 1.33x |
| `turn_patch_plan` M (512 activity items) | 1.00x | 0.50x | 0.50x |
| `reply_delta` L (114,688-byte prefix) | 0.97x | 0.99x | 1.00x |

Ratios are Pruv over hand Rust. The last column sets
`MALLOC_TRIM_THRESHOLD_` and `MALLOC_MMAP_THRESHOLD_` to 4000000000: the
rs/llvm `turns_plan` cost is mostly glibc trim/mmap churn (LGBK-L1).

## Perf (PC Linux, REMEAS-10, K=5) — superseded by REMEAS-11 below

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 20.4-31.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | turns_plan M | 1.000 (0.970-1.000) | at or under hand |
| rs/rust | turns_plan L | 1.010 (0.990-1.020) | noise band (over median) |
| rs/rust | turn_patch_plan M | 1.000 (0.990-1.020) | noise band (under median) |
| rs/rust | reply_delta L | 1.000 (1.000-1.010) | noise band (under median) |
| rs/llvm | turns_plan M | 1.290 (1.280-1.320) | over hand in every run |
| rs/llvm | turns_plan L | 4.210 (3.700-4.330) | over hand in every run |
| rs/llvm | turn_patch_plan M | 0.510 (0.490-0.530) | at or under hand |
| rs/llvm | reply_delta L | 0.990 (0.970-1.000) | at or under hand |

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 0.6-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | turns_plan M | 1.010 (1.000-1.010) | noise band (over median) |
| rs/rust | turns_plan L | 1.010 (0.980-1.020) | noise band (over median) |
| rs/rust | turn_patch_plan M | 1.000 (0.990-1.020) | noise band (under median) |
| rs/rust | reply_delta L | 1.010 (0.980-1.010) | noise band (over median) |
| rs/llvm | turns_plan M | 1.270 (1.190-1.300) | over hand in every run |
| rs/llvm | turns_plan L | 3.670 (3.000-3.990) | over hand in every run |
| rs/llvm | turn_patch_plan M | 0.470 (0.460-0.500) | at or under hand |
| rs/llvm | reply_delta L | 0.980 (0.960-0.990) | at or under hand |
