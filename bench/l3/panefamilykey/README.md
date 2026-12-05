# panefamilykey (LMAP-IV)

Port of the "same pane set" identity key of Lair commit `8bd72631` to hand-written Rust and Pruv.

| Lair source | Port |
| --- | --- |
| `src/shared/pane-sets-policy.ts` (five constants) | `storage_key`, `sets_max`, `import_max`, `name_max`, `record_max` |
| `src/shared/i18n/panes.ts` lines 354 / 802 (`panes.sets.defaultName`) | `default_ko`, `default_en` |
| `src/logic/pane-set-identity.ts`: `cleanSetName` | `clean_set_name` (+ `js_space`) |
| `legacyAuto` | `legacy_auto` (0 = none) |
| `layoutShape` (inner `node`), `setIdentity` | `walk` (+ `push_text`), `set_identity` |

Not ported (host code): `t.in`, `JSON.stringify` with sorted keys, `unknown` type reads.

## Running

From the repository root, with Node 22.13 or later, Python 3, Rust, Clang and a built `pruvc`
(`pruvc-rs/target/release/pruvc` or `PRUVC_RS`):

```sh
python3 bench/l3/panefamilykey/run.py                       # cases and mutants, rs/rust and rs/llvm
python3 bench/l3/panefamilykey/run.py --only cases --seed 7 --random 3000
python3 bench/l3/panefamilykey/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/panefamilykey/run.py --only perf --rounds 6
```

`--only hand` judges the hand Rust alone. `--lair-copy` is a folder holding the three pinned `src/` files; without it
they are read with `git show` from `LAIR_REPO` or `~/Projects/lair`. The judge asserts the Lair lines and runs the
original TypeScript as the oracle.

## Host interface

- `id` and `name` are `""` when the record value is not a string; `copy` is the JS truthiness of `record.copy`;
  `layout_ok` says that `layout` is an object with an object `panes`.
- `auto` is the record number when it is an integer inside i64, else -1. The core accepts it in `0..=2^53-1` and
  otherwise falls back to `legacy_auto` of the cleaned name.
- The tree is parallel columns plus a root index: `kind` 1 = split, 2 = leaf with a string `paneId`, anything else
  broken; `left` / `right` child indexes; `dir` / `size` are the host's `String(dir)` / `String(sizeA)`; `leaf` is the
  host's sorted-key JSON of the pane. A child index must be greater than its parent's and inside the columns.
- The columns must be a flattened tree (no shared children). `walk` recurses once per tree level, so the host also
  bounds the depth (a stored record is capped at `record_max` characters).
- A broken tree gives `None`, also for a person-named set.
- `push_text` refuses to grow the key past 2^40 bytes (`set_identity` then returns `None`). The length of a recursive
  builder is not provable from the inputs, so both versions carry this guard; it is unreachable for real records.

## Contracts

Pinned: the constants; `clean_set_name` on empty and one-byte inputs and a 120-byte result bound; `legacy_auto` range,
0 for names under 5 bytes and the exact number for `Set d`; `set_identity` `None` cases and one positive single-leaf
result length; `walk` termination and the leaf / broken-kind outcomes without emission. Not proved: general Unicode
whitespace cleaning and serialization equality for arbitrary trees (left to the Node judge).

## Known differences

| Row | Difference |
| --- | --- |
| KD-1 | A surrogate pair cut at UTF-16 unit 40 is dropped whole (TS keeps a lone high surrogate). |
| KD-2 | On a 10,000-deep tree the TS recursion overflows the Node stack and returns `null`; the port returns the key (judged against an iterative spec). |

## Gap and shape rows

- LG-15: `inout String` is `type/inout_type`, so the builder is a one-field `Builder` struct in both versions.
- LMAPHA-G1: no UTF-8 validity facts on `str`; Pruv checks the decoded scalar range, hand uses `char::from_u32`.
- LMAPHE-S1: Pruv holds decoded bytes and indexes as `i64`; hand uses `u8` / `u32` / `usize`.
- LMAPHS-G1 family: `legacy_auto` compares the prefix byte by byte in Pruv; hand uses `starts_with`.
- LMAPHM-G2 family: the runtime capacity guard above.

## Mutants

Three source mutants per back end (NEL treated as space, unsafe-integer bound off by one, right child ignored): all
killed (two by the proof, one by the judge).

## Perf smoke (smoke, PC Linux; 6 rounds; Pruv / hand)

Not accepted numbers; owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| `set_identity` M (depth 64) | 0.80 | 0.87 |
| `set_identity` L (depth 2,500) | 0.87 | 0.93 |
| `clean_set_name` M | 0.81 | 1.24 |
| `legacy_auto` tiny (~1.5 ns) | 1.17 | 1.47 |
