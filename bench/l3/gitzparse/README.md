# LMAP-LJ: parsers for Git `-z` output

Source: Lair commit **8bd72631**, `src/backend/checkpoints.ts`. The judge reads the judged line ranges from its copy,
checks each range by number and sha256, and runs only those lines with the types stripped. Git processes, exit codes,
timeouts, output limits, error text, records, SHA-256 and abort signals stay with the host. No ported callees.
LMAP-ADV re-ported the folder in Rust shape.

| Lair lines | Function | Result |
| --- | --- | --- |
| 130-133 | `ref_part_keeps` | whether the ref part is kept as is (1 to 201 ASCII bytes) |
| 135-144 | `names` | `Vec<String>`: the non-empty names that end in NUL |
| 21, 315-318, 328-335 | `change_list`, `status_pairs` | `Changes { changes: Vec<Change { status, path }>, overflow }` |
| 347-352 | `numstat` | `Vec<NumstatEntry { path, added: u64, removed: u64 }>` |
| 503-510 | `tree` | `Vec<TreeEntry { path, kind: EntryKind, oid, size: Option<u64> }>` |

The host decodes the whole Git output once (lossy UTF-8) and every parser takes that `&str`. NUL is never inside a
multi-byte sequence, so this gives the same strings as decoding each part (fixed cases cut a sequence right before a
NUL).

`status_pairs` drops empty parts, keeps an unterminated tail and drops an odd last part. `diffDirect` passes
`Some(change_list())` (2000) as the cap; `diffSnapshots` has no cap and passes `None`. Overflow is set only when a
further full pair exists past the cap. A repeated path in `numstat` and `tree` keeps its first position and takes the
last valid entry.

## Structure against hand Rust

No difference: `run.py --only structure` compares every fn with its parameter names, in file order, and every type with
its member names. Both sides walk `u8` bytes with `usize` indexes, use one borrowed-key map `HashMap<&str, usize>`
(R-6g9-22) and update a repeated row in place. Both check `is_char_boundary` before a text view (LMAPHA-G1) and check
the stored row index before they write through it (LMAPDO-V1: a map value carries no bound).

## Known differences and gaps

| Row | Scope |
| --- | --- |
| KD-1 | JS `Number` rounds a large count or size, or gives `Infinity`. The port's spec is `min(BigInt(digits), i64::MAX)`. The judge runs the same Lair text with that integer reader and flags the cases where Lair's own result differs. |
| LMAPDO-V1 | `map_get` gives no fact about the stored value, so the row check above is a run-time branch. |
| LMAPE-G6 | Facts about `Vec` elements are not carried, so contracts state counts and the overflow flag, not element text. |
| LMAPLJ-C1 (LMAPKF-C1, LMAPFU-V1, LMAPGS-E1) | `ref_part_keeps`, `names` and `status_pairs` pin boundary values. Order and the full ref verdict are not restated in contracts. `numstat` and `tree` only state an upper bound on the length, which an empty result satisfies: there is no fact that `map_get` on an empty map gives `None`. These parts are covered by the cases and mutants. |

## Run

Needs Node 22.13 or later, Rust, Clang and a built pruvc (`PRUVC_RS`, `RUSTC`, `CLANG` override the paths). The pinned
source is read from `LAIR_REPO` (default `~/Projects/lair`). On a machine without a Lair checkout, pass a folder that
holds `src/backend/checkpoints.ts` taken from the pinned commit.

```sh
python3 bench/l3/gitzparse/run.py --only cases --lair-copy DIR
python3 bench/l3/gitzparse/run.py --only mutants --lair-copy DIR
python3 bench/l3/gitzparse/run.py --only structure
python3 bench/l3/gitzparse/run.py --only perf --rounds 9 --sizes 128,8192
```

`--backend rust|llvm` picks one back end.

Last run (PC Linux, LMAP-ADV): 3,206 cases per back end (3,159 generated + 47 fixed), hand and Pruv, 0 unexplained
differences (495 are KD-1); 7 of 7 mutants killed on each back end; structure difference 0.

## Perf (PC Linux, LMAP-ADV smoke, 9 alternating rounds, 2026-12-11)

Ratio = Pruv / hand. Max RSS was equal in every cell. Cells over 1.0x are GAPS rows LMAPADV-P1..P8.

| back end | cell | time | peak heap |
|---|---|---|---|
| rs/rust | names-L n=8192 | 0.99 | 1.00 |
| rs/rust | status_pairs-M n=128 | 0.98 | 1.00 |
| rs/rust | status_pairs-L n=8192 | 0.99 | 1.00 |
| rs/rust | numstat-M n=128 | 0.97 | 1.00 |
| rs/rust | tree-M n=128 | 1.06 | 1.00 |
| rs/rust | tree-L n=8192 | 1.03 | 1.00 |
| rs/llvm | names-L n=8192 | 1.18 | 1.00 |
| rs/llvm | status_pairs-M n=128 | 1.04 | 1.00 |
| rs/llvm | status_pairs-L n=8192 | 1.03 | 1.00 |
| rs/llvm | numstat-M n=128 | 0.67 | 2.40 |
| rs/llvm | tree-M n=128 | 0.94 | 1.91 |
| rs/llvm | tree-L n=8192 | 1.31 | 1.86 |

The rs/llvm peak heap excess is the string map's table (40-byte slots, lower maximum load than the hand std map).
