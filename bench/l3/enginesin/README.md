# LMAP-MC engine and system input validation

Rust and Pruv ports of Lair `b7af0679` `inputs/engines.ts`, `engine-import.ts`,
`sync.ts` and `system-resources.ts`.

- Valibot and `unknown` field reads become host-supplied type/presence facts plus integer verdict codes.
- Per-request verdict calls, returned-object assembly and optional-field retention stay with the host.
- The engine ID set is ten literal comparisons (`==` chain in hand Rust, `string_eq` chain in Pruv). The list checks the original length and items; the host removes duplicates in first-seen order.
- Regexes become ASCII byte checks; UTF-16 length caps count code units from UTF-8 bytes.
- `isAbsolute`, `validAccountId` and `checkSyncRequest` are computed by the host.

## Sources and verdict conventions

| Check | Pinned source |
|---|---|
| 10 engines, list cap 10 | `src/shared/contracts.ts:472`, `src/backend/inputs/engines.ts:17` |
| Engine path 4096 UTF-16 units, batch ID 1-100 | `src/backend/input-limits.ts:2`, `src/backend/inputs/engines.ts:11-18` |
| Import source 1-80, thread 1-200 | `src/backend/inputs/engine-import.ts:8-14` |
| Absolute path 8192 UTF-16 units | `src/backend/inputs/common.ts:103`, `src/shared/input-limits.ts:3` |
| UUID 36 ASCII bytes, model 1-128 ASCII bytes, base URL 2048 UTF-16 units | `src/backend/requests/common.ts:71`, `src/backend/inputs/common.ts:22,94,97`, `src/shared/requests/system-resources.ts:6-8` |
| 10 sync kinds | `src/shared/sync-contract.ts:113`, `src/backend/inputs/sync.ts:14-16` |

UUID and `utf16_fits` reuse `bench/l3/viewinput`. Threads accept only the ASCII
characters of JS `[\w.-]` without the `u` flag. The judge matches pinned source
lines, strips only TypeScript type annotations and runs the result against a
minimal Valibot.

Verdict 0 is reject and 1 is accept. Code 2 means a null path in `engine-path`,
and retention of the optional field in the five requests that have one; an
empty list is retained. Sync verdicts pass the host codes -1 (dedicated
reject), 0 (no return value) and 1 (returned object) through unchanged. The
pinned tree has no account validator, so the judge injects true and false host
verdicts to check rejection and retention of the optional field.

## Host differences and contract scope

| Item | Coverage |
|---|---|
| KD-1 (LG-DX) | POSIX and Windows absolute-path differences are checked with Node `path.posix.isAbsolute` and `path.win32.isAbsolute`; e.g. `C:\work` is absolute only on Windows. |
| UTF-16 | A lone surrogate travels as a same-length U+FFFD; the host reassembles the original string. Non-ASCII length boundaries are covered by Node cases. |
| LMAPKF-C1 | The engine contract pins the empty string and `codex`; the list contract pins empty-list accept and over-cap reject. Full item/order/duplicate coverage is the Node comparison. |
| LMAPKO-G1 | Pruv string indices and `vec_get` use i64 as in sibling ports; Rust bytes and indices are u8 and usize. |
| LMAPMC-G1 | Pruv cannot return a static `str` from a lookup function (`static_text`), so an index-to-name table is not expressible. Both lanes use the literal chain instead; the function shape matches. |

## Running

```sh
python3 bench/l3/enginesin/run.py --lair-copy .lair-pin --only cases --hand-only
python3 bench/l3/enginesin/run.py --only cases
python3 bench/l3/enginesin/run.py --only mutants
python3 bench/l3/enginesin/run.py --only perf --rounds 3
```

The source path defaults to `.lair-pin` at the repository root. Pruv runs need
the shared L3 supervisor's compiler and linker.

## Results (smoke, PC Linux)

2,460 cases, 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv
lanes. Mutants: 5/5 killed (three by the verifier, two by the judge). Perf is
smoke only (9 rounds, one million calls each), not a counted measurement; every
cell over 1.0x is owed to REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| engine_update_all_verdict M | 0.760x | 0.789x |
| thread_id_ok L | 0.982x | 1.522x |
| system_resources_verdict tiny | 0.999x | 1.003x |

Related perf entries: LMAPIZ-P1, LMAPGC-P1, LMAPEK-P1 (lists), LMAPJE-P1,
LMAPKR-P1 (tiny calls).
