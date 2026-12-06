# syncproj

This benchmark ports the pure synchronization decisions from Lair commit
`8bd72631`. The two pinned sources are `src/backend/sync-engine.ts` and
`src/shared/sync-contract.ts`. Hand Rust and Pruv use the same branches,
loops, borrowed string keys, and allocation sites. The host passes UTF-8
strings and parallel columns. The Rust lane walks UTF-8 bytes as `u8`
with `usize` offsets.

The `js_space` predicate and `space_len` classifier originate in
[`resultfacts`](../resultfacts). This benchmark copies the unchanged
`usize`/`u8` version of that classifier and the backward `space_before`
check from [`wirereason`](../wirereason). It also copies `unit_width`
and `push_tail` from that benchmark, including their Pruv contracts.

## Host interface

| Entry | Input and result |
| --- | --- |
| `terminal_status`, `safe_id` | Check the four terminal strings and the case-insensitive 36-byte ID format. |
| `vv_leq`, `vv_equal` | Compare unique own device keys and their non-negative versions. Missing keys have value zero. A column length mismatch returns false. |
| `vv_merge` | Emit source indexes. An index below `len(a_keys)` selects A, and a larger index selects B at the offset from `len(a_keys)`. A keys keep their order, followed by B-only keys in B order. Equal versions select A. A column length mismatch returns an empty vector. The combined length must fit the Pruv vector bound. |
| `vv_valid` | Pass whether the source is a non-null, non-array object, with a `validDeviceId` result per key. Use `-1` for non-numbers and non-integers or for numbers that the host cannot represent in `i64`. Safe integers range from zero through 9007199254740991. |
| `conflict_copy_id` | The host supplies the 64-character SHA-256 hex of `id + "|" + loserHash`. The port emits the dashed UUID-shaped string. A short or non-hex prefix of 32 bytes returns an empty string outside the Lair oracle domain. |
| `session_field` | 0 drops, 1 copies defined values, 2 filters and shares a compactions array or copies a defined non-array, 3 shares a truthy branch or copies a defined falsy branch, and 4 supplies the sync stamp. Visit fields in `SYNC_SESSION_FIELDS` order. |
| `compaction_keep`, `compaction_field` | Supply item truthiness and whether status is exactly `running`. For a kept item's fields, 0 keeps, 1 drops `account` or `threadId`, and 2 resets `restart.documents` to an empty array when `restart` is a truthy JS object. |
| `branch_field` | Copy the branch fields for which this returns true. |
| `turn_field` | First filter turns by `terminal_status`, then visit `SYNC_TURN_FIELDS` in order. 0 omits, 1 copies a defined value, 2 maps attachment refs over the value or an empty array for nullish input, and 3 projects a truthy execution to its engine and model. |
| `ref_fields` | Copy attachment id, name, size, and mode as kind. Bit 1 adds a truthy copy-mode SHA. Bit 2 adds a non-nullish reference-mode origin path. Bit 4 uses the attachment path as the reference-mode fallback. |
| `sync_stamp` | For a truthy existing stamp, the host starts from a shallow copy. Bit 1 creates a fresh owner and owner name. Bit 2 sets the owner name. Bits 4 and 8 set and delete the origin project path. Bits 16 and 32 set and delete the origin project name. Supply JS truthiness for the existing stamp, conflict marker, project path, and project name. A fresh stamp ignores the supplied owner and conflict flags. |
| `safe_file_name` | Replace forbidden ASCII bytes, trim JS whitespace, and cap the filename at 150 UTF-16 units using UTF-8 lead bytes. Whitespace controls become underscores before trimming. Empty and dot-only special names `.` and `..` fall back to `file`. The builder checks a 450-byte bound, which follows from the unit cap for valid UTF-8. |
| `need_copy` | Pass string-coerced turn IDs and the unchanged string prompts and replies. Result 0 means no copy, 1 diverged, and 2 deleted elsewhere. The winner lookup uses the last duplicate ID. With a winner, mismatched turn columns return 1. Without a winner, only loser and tombstone IDs are used. |

The host handles canonicalization, hashing, JS coercion and truthiness,
JSON cleaning and copies, device ID validation, field traversal and object
assembly, folder and setting projection, session hydration, and SyncEngine
I/O. Prompts and replies are strings at this boundary. Arbitrary JS values
in those fields would require preserving JS strict-equality semantics.

## Known differences

| ID | Difference and oracle handling |
| --- | --- |
| KD-1 | A JS slice can retain a high surrogate at unit 150. The port drops that scalar whole. The oracle removes only a trailing high surrogate at this exact cut and reports the count. |
| KD-2 | JS version vectors look up inherited keys such as `toString` and `__proto__`. Borrowed maps use only supplied keys. The judge probes the pinned inherited-key behavior separately. Ordinary vector comparisons use device keys outside those prototype properties. |
| KD-3 | JS enumerates array-index keys before other keys and in numeric order. The judge checks that reordering rule in Lair's merge and compares its values in the incoming port order. |
| KD-4 | UTF-8 cannot carry lone input surrogates. The judge probes their handling on the JS side and rejects ill-formed text before encoding a lane input. |

## Proofs and oracle

Contracts pin scalar decisions, the safe-ID format, integer validity, UUID
shape and rejected-prefix behavior, and exact results for selected collection
and filename boundaries. They leave general version-vector lookups, merge
precedence and ordering, turn and tombstone matching, exact UUID hex copying,
and the full replace/trim/cut behavior to the judge. JS field assembly and
coercion are exercised as host behavior in the oracle.

The judge verifies both source SHA-256 hashes, checks the fixed line ranges,
and evaluates the exact fragments after stripping TypeScript types. It
injects Node's SHA-256 and JSON operations and a deterministic device-ID
predicate. It checks boundary cases and seeded inputs, including duplicate
turn IDs, unsafe integers, every JavaScript trim character, and astral scalars
around the filename cut. Malformed port-only inputs also have explicit guard
cases. The runner requires each mutant to fail verification or differ from
the oracle in the Pruv lane.

## Run

Use Node with `node:module.stripTypeScriptTypes`, Python 3, Rust, and the
proof solver used by the prebuilt `pruvc`. The LLVM lane also uses Clang.
Both Rust harnesses are compiled with `rustc -O`.

```sh
python3 bench/l3/syncproj/run.py --hand-only
PRUVC_RS=/path/to/pruvc python3 bench/l3/syncproj/run.py
PRUVC_RS=/path/to/pruvc python3 bench/l3/syncproj/run.py --lair-copy /path/to/pinned-files --backend llvm
```

With `--lair-copy`, the supplied directory must contain the two pinned
sources at their original relative paths. Otherwise the runner uses
`git show` against `LAIR_REPO`, which defaults to `~/Projects/lair`.
Without `PRUVC_RS`, the runner builds `pruvc` into its temporary directory.
Use `--seed` and `--random` to choose the random input stream and sample
count. The default backend selection runs both `rust` and `llvm`.

`--bench N` takes N samples per lane for `vv_leq-M`, `need_copy-L`,
`safe_file_name-M`, and `turn_field-tiny`. Both lanes reuse the same
inputs and call the entries directly in the timed loop.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.1-3.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | vv_leq-M | 1.008 (1.005-1.009) | over hand in every run |
| rs/rust | need_copy-L | 1.011 (1.009-1.015) | over hand in every run |
| rs/rust | safe_file_name-M | 0.865 (0.860-0.873) | at or under hand |
| rs/rust | turn_field-tiny | 0.926 (0.924-0.939) | at or under hand |
| rs/llvm | vv_leq-M | 0.331 (0.323-0.332) | at or under hand |
| rs/llvm | need_copy-L | 1.285 (1.235-1.293) | over hand in every run |
| rs/llvm | safe_file_name-M | 0.840 (0.836-0.845) | at or under hand |
| rs/llvm | turn_field-tiny | 1.379 (1.349-1.400) | over hand in every run |
