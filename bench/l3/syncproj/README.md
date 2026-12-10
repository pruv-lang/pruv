# syncproj

The pure synchronization decisions of Lair `src/backend/sync-engine.ts` and `src/shared/sync-contract.ts`, pinned at
`dc75b4738` and written in Rust shape: enums for verdicts and field kinds, records of bools instead of bit masks,
`Vec<VvEntry>` instead of parallel key / number columns, `Option<u64>` instead of a `-1` sentinel. No Lair source text
is committed: the judge reads both files by line range at run time and checks their SHA-256.

`space_len` (and the `js_space` predicate) come from [`resultfacts`](../resultfacts); `space_before`, `unit_width` and
`push_tail` from [`wirereason`](../wirereason), unchanged.

## Pieces

| Piece | Lair file:line | Here (hand Rust and Pruv, same names) |
|---|---|---|
| `TERMINAL` | `sync-engine.ts:22` | `terminal_status(status) -> bool` |
| `SAFE_ID` | `sync-engine.ts:23` | `safe_id(s) -> bool` |
| `vvLeq`, `vvMerge`, `vvEqual` | `sync-engine.ts:44-50` | `vv_leq(a, b)`, `vv_merge(a, b) -> Vec<Pick { A(at), B(at) }>`, `vv_equal(a, b)` over `Vec<VvEntry { key, n }>` |
| `vvValid` | `sync-engine.ts:51-53` | `vv_valid(is_object, checks)` over `VvCheck { key_ok, n: Option<u64> }` |
| `conflictCopyId` | `sync-engine.ts:56-62` | `conflict_copy_id(sha256_hex) -> String` |
| `refOf` | `sync-engine.ts:73-78` | `ref_fields(mode, has_sha, has_origin) -> RefFields { sha, origin, path_fallback }` |
| `shareCompaction` | `sync-engine.ts:81-86` | `compaction_field(name) -> CompactionField { Keep, DropField, ResetDocuments }` |
| `shareBranch` | `sync-engine.ts:89-92` | `branch_field(name) -> bool` |
| `projectSession` | `sync-engine.ts:95-122`, `sync-contract.ts:31`, `33-34` | `session_field(name) -> SessionField`, `compaction_keep`, `sync_stamp(..) -> StampOps`, `turn_field(name, defined, truthy) -> TurnField { Omit, Copy, AttachmentRefs, Execution }` |
| `safeFileName` | `sync-engine.ts:142-145` | `safe_file_name(name) -> String` |
| `needsCopy` | `sync-engine.ts:752-763` | `need_copy(losers, winner, has_winner, tomb_ids) -> CopyNeed { Same, Diverged, DeletedElsewhere }` |

Not ported (host): setting and folder projection (`SYNC_SETTING_KEYS`, `projectSetting`, `applySetting`),
canonicalization, hashing, JS coercion and truthiness, JSON cleaning and copies, device ID validation, object assembly,
session hydration and SyncEngine I/O.

## Host interface

- `vv_merge` lists A keys in order, then B-only keys in B order; equal versions pick A. Duplicate keys do not occur in a
  JS object. It requires each side to hold at most 2^39 entries.
- `VvCheck.n` is `None` for anything but a safe non-negative integer; `vv_valid` still refuses a larger `Some`.
- `conflict_copy_id` takes the 64-character SHA-256 hex of `id + "|" + loserHash`; a short or non-hex 32-byte prefix
  returns an empty string (outside the Lair domain).
- `session_field` / `turn_field`: visit the fields in the Lair table order. `turn_field` is called after
  `terminal_status` filtered the turns; `autoCompactions` is copied when defined.
- `sync_stamp`: for a truthy existing stamp the host starts from a shallow copy. `fresh` creates the owner and name.
- `need_copy`: pass string-coerced turn IDs and the unchanged prompt / reply strings. With `has_winner == false` the
  host passes an empty `winner`.

## Known differences

| ID | Difference and oracle handling |
|---|---|
| KD-1 | A JS slice can keep a high surrogate at unit 150. The port drops that scalar whole; the oracle removes only that trailing surrogate. |
| KD-2 | JS version vectors look up inherited keys such as `toString` and `__proto__`. The port uses only supplied keys; the judge probes the pinned behavior separately. |
| KD-3 | JS enumerates array-index keys first, in numeric order. The judge checks that reordering and compares values in the incoming order. |
| KD-4 | UTF-8 cannot carry lone surrogates. The judge probes them on the JS side only (host-side). |

## Structure vs hand

`run.py --only structure`: 10 types and 25 functions in the same order; per function the same count of loops, output
pushes, map / set inserts and helper calls. Differences: 0.

| Spot | Hand Rust | Pruv | Why |
|---|---|---|---|
| `need_copy` winner | `Option<&[TurnText]>` | `winner: Vec<TurnText>`, `has_winner: bool` | an `Option<Vec<record with String>>` param is refused (GAPFIX11-D1) |
| `need_copy` `tomb_ids` binding | `&[String]` | rs/llvm binds `&[String]`, rs/rust `&Vec<String>` | K14G2-S1; one harness line serves both |
| `String` results | `String` | rs/llvm returns `PruvText` | K14G2-S1; the harness reads `.as_str()` |

## Proofs and oracle

Contracts pin the field decisions and every `StampOps` / `RefFields` field, the safe-ID format, `vv_valid` exactly,
`vv_leq` / `vv_equal` against an empty side, `vv_merge` length bounds and its identity result when B is empty, the
`need_copy` verdict range, the UUID shape and the filename boundaries. General version-vector lookups, merge precedence,
turn matching and the full replace / trim / cut behavior are left to the judge.

The judge evaluates the pinned fragments after stripping TypeScript types, with Node's SHA-256 and a deterministic
device-ID predicate. Seed 1: 2,825 cases, 1,557 of them fixed boundary cases (every text input with each of
U+0000-U+001F, `"`, `\`, U+2028, U+2029, U+FEFF, 150 / 151 / 4,096-unit and astral texts; empty lists; all-false and
all-true flags). rs/rust and rs/llvm: 0 differences. 13 / 13 mutants of `root.pruv` are rejected by the verifier or
caught by a case.

## Run

Needs Node with `node:module.stripTypeScriptTypes`, Python 3, Rust, a built `pruvc` and, for rs/llvm, Clang.

```sh
python3 bench/l3/syncproj/run.py                    # cases, mutants, structure, perf
python3 bench/l3/syncproj/run.py --only cases
python3 bench/l3/syncproj/run.py --only cases --lair-copy /path/to/pinned-files
```

Without `--lair-copy` the runner uses `git show dc75b4738:<path>` in `LAIR_REPO` (default `~/Projects/lair`).

## Perf (smoke, PC Linux, 2026-12-10, compiler main 0ff2533)

9 rounds x 5 alternating process pairs, load 0.1-0.3. Ratio = Pruv / hand. Smoke only, not a counted measurement.

| Cell | rs/rust time | allocs, peak heap | rs/llvm time | allocs | peak heap |
|---|---|---|---|---|---|
| `vv_leq-M` 64 + 64 devices | 1.065 | equal | 0.351 | 0.83 | 3.60 |
| `need_copy-L` 512 + 512 turns | 1.066 | equal | 0.998 | 0.78 | 3.20 |
| `safe_file_name-M` | 0.778 | equal | 1.107 | equal | equal |
| `turn_field-tiny` | 0.784 | equal (none) | 0.915 | equal (none) | equal |

The rs/llvm peak comes from its string-keyed map (40-byte slots, a larger table than std at the grow step:
15,360 B and 122,880 B), plus a 2,048 B per-call view of one `Vec<VvEntry>` param in `vv_leq`.
