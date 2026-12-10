# panefamilykey (LMAP-IV, re-ported by LMAP-XQ)

Port of the "same pane set" identity key of Lair commit `dc75b4738` to hand-written Rust and Pruv.

| Lair source | Port |
| --- | --- |
| `src/shared/pane-sets-policy.ts` (six constants) | `storage_key`, `last_chosen_key`, `sets_max`, `import_max`, `name_max`, `record_max` |
| `src/shared/i18n/panes.ts` lines 361 / 816 (`panes.sets.defaultName`) | `default_ko`, `default_en` |
| `src/logic/pane-set-identity.ts`: `cleanSetName` | `clean_set_name` (+ `js_space`) |
| `legacyAuto` | `legacy_auto` (`Option<u64>`) |
| `layoutShape` (inner `node`), `setIdentity` | `walk` (+ `push_text`), `set_identity` |

Not ported (host code): `t.in`, `JSON.stringify` with sorted keys, `unknown` type reads.

## Running

From the repository root, with Node 22.13 or later, Python 3, Rust, Clang and a built `pruvc`
(`pruvc-rs/target/release/pruvc` or `PRUVC_RS`):

```sh
python3 bench/l3/panefamilykey/run.py                       # cases and mutants, rs/rust and rs/llvm
python3 bench/l3/panefamilykey/run.py --only cases --seed 7 --random 3000
python3 bench/l3/panefamilykey/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/panefamilykey/run.py --only perf --rounds 9
```

`--only hand` judges the hand Rust alone. `--lair-copy` is a folder holding the three pinned `src/` files; without it
they are read with `git show` from `LAIR_REPO` or `~/Projects/lair`. The judge asserts the Lair lines and runs the
original TypeScript as the oracle.

## Shape

| Before (LMAP-IV) | Now |
| --- | --- |
| six parallel columns plus root | `&[Node]` (`kind: NodeKind`, `text`, `dir`, `size`, `a`, `b`) plus `root: usize` |
| `kind` 1 / 2 / other | `enum NodeKind { Leaf, Split, Broken }` |
| `auto: i64`, -1 = none | `Option<u64>` |
| `legacy_auto -> i64`, 0 = none | `Option<u64>` |
| `Builder` struct passed by value | `inout String` (hand: `&mut String`) |
| `i64` bytes and positions | `u8` / `u32` / `usize` |

## Host interface

- `id` and `name` are `""` when the record value is not a string; `copy` is the JS truthiness of `record.copy`;
  `layout_ok` says that `layout` is an object with an object `panes`.
- `auto` is `Some` only when the record number is a safe integer `>= 0`; `None` falls back to `legacy_auto` of the
  cleaned name, and `Some(0)` means a person-named set.
- The tree is a list of `Node` plus a root index. `text` is the host's sorted-key JSON of a leaf's pane; `dir` / `size`
  are the host's `String(dir)` / `String(sizeA)` of a split. A leaf without a string `paneId` is `Broken`. A child index
  must be greater than its parent's and inside the list.
- The list must be a flattened tree (no shared children). `walk` recurses once per tree level, so the host also bounds
  the depth (a stored record is capped at `record_max` characters).
- A broken tree gives `None`, also for a person-named set.
- `push_text` refuses to grow the key past 2^40 bytes (`set_identity` then returns `None`). The length of a recursive
  builder is not provable from the inputs, so both versions carry this guard; it is unreachable for real records.
- Test packets (columns of numbers and hex text) exist only in `harness.rs`.

## Contracts

Pinned: the constants; `js_space` exactly; `clean_set_name` on empty and one-byte inputs and a 120-byte result bound;
`legacy_auto` range, none for names under 5 bytes and the exact number for `Set d` / `세트 d`; `push_text` length and
refusal; `walk` termination, no growth without emission and the leaf / broken outcomes; `set_identity` `None` cases
(including a root outside the list) and one positive single-leaf result length. Not proved: general Unicode whitespace
cleaning and serialization equality for arbitrary trees (left to the Node judge).

## Known differences

| Row | Difference |
| --- | --- |
| KD-1 | A surrogate pair cut at UTF-16 unit 40 is dropped whole (TS keeps a lone high surrogate). |
| KD-2 | On a 10,000-deep tree the TS recursion overflows the Node stack and returns `null`; the port returns the key (judged against an iterative spec). |

## Gap and shape rows

- GAPFIX11-D2: a payload enum is refused as a `Vec` element, so both versions use `NodeKind` plus a struct.
- LMAPHA-G1: no UTF-8 validity facts on `str`; Pruv checks the decoded scalar range, hand uses `char::from_u32`.
- The prefix test of `legacy_auto` is `eq_range` (hand: `starts_with`); the tag is a `ref str` local (a plain `str`
  local allocates a `String`).
- LMAPHM-G2 family: the runtime capacity guard above.

## Cases and mutants

9,605 cases (3,000 random rounds, 418 of the cases are fixed LMAPWXWY-T1 inputs), both back ends: no unexplained
differences. Eight mutants per back end, all killed: six by the proof (NEL as space, safe-integer bound off by one,
child index equal to the parent, `Some(0)` treated as auto, name cut at 41, length guard dropped), two by the judge
(right child ignored, leaf not emitted).

## Perf smoke (smoke only; 9 rounds; Pruv / hand; base main 72353c04)

Not accepted numbers; owed to REMEAS-n. Mac arm64, 1-min load 3.0-3.2; PC Linux while other jobs were running (noisy:
hand times were 1.7-3.3x those of an earlier run). Allocations and peak heap are equal to hand in every cell.

| Cell | rs/rust Mac | rs/llvm Mac | rs/rust PC | rs/llvm PC |
| --- | ---: | ---: | ---: | ---: |
| `set_identity` M (depth 64) | 0.79 | 1.20 | 0.69 | 1.23 |
| `set_identity` L (depth 2,500) | 0.76 | 1.19 | 0.78 | 1.46 |
| `clean_set_name` M | 0.97 | 1.52 | 1.45 | 0.89 |
| `legacy_auto` tiny (~1.5 ns) | 1.00 | 1.00 | 1.08 | 1.58 |
