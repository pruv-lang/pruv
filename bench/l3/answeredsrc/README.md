# LMAP-CG: answered source: `LEGACY_LOCAL_ANSWER` and `answeredSource` (Lair @ cabeafa5)

The whole of Lair's `src/logic/answered-source.ts` (18 lines): which side answered an approval or a question (this PC,
a phone, or an old record that only has the answerer's text). Callers (context only): the PC approval card and the
phone's answered label.

Hand Rust came first (`hand/answeredsrc.rs`). Pruv follows with the same 14 fns in the same order (`root.pruv`). The
judge is Node running the Lair lines themselves.

## Pieces (Lair commit cabeafa5, `src/logic/answered-source.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 4 | `export const LEGACY_LOCAL_ANSWER = '호스트 창'` | `legacy_local_answer() -> String` (a fn: `pub const` is not exported, LMAPAL-G2) |
| 13 | `answeredSource(a: Pick<Approval, 'answeredFrom' \| 'answeredBy' \| 'answeredDevice'>)` | params `from: i64` (code), `by: str`, `device: str` |
| 14 | `if (a.answeredFrom === 'local') return { from: 'local' }` | kind 1 |
| 15 | `if (a.answeredFrom === 'device') return { from: 'device', ...(deviceId), name }` | kind 2 |
| 16 | `if (!a.answeredBy && !a.answeredDevice) return null` | kind 0 |
| 17 | `return { from: 'legacy', name, ...(deviceId), hostText: a.answeredBy === LEGACY_LOCAL_ANSWER }` | kind 3 |
| — | the result union | `answered_source_kind` (0 null, 1 local, 2 device, 3 legacy) and one entry per field: `answered_source_name -> String`, `answered_source_has_device -> bool`, `answered_source_device -> String`, `answered_source_host_text -> bool`, all with the same params |
| — | the codes | `from_absent` 0, `from_local` 1, `from_device` 2, `from_other` 3; `kind_none` 0, `kind_local` 1, `kind_device` 2, `kind_legacy` 3 |

The result union has `String` fields; a struct with an owned `String` field as an entry result is LMAPAH-G1, so the port
gives a kind code plus one entry per field and the host rebuilds the object. Key order as the TS writes it:
device = `from, deviceId?, name`; legacy = `from, name, deviceId?, hostText`. The judge compares the rebuilt JSON.

The host keeps:
- the `answeredFrom` string → code map: absent → 0, `'local'` → 1, `'device'` → 2, any other string (`''`, `'Local'`,
  `'legacy'`, `'remote'`, ...) → 3. The strict `===` of the TS is exactly this map;
- reading an absent `answeredBy` / `answeredDevice` as `''` (see below);
- building the object from the entries.

Port notes:
- `answeredBy` and `answeredDevice` are plain UTF-8 `str`, not `Option<String>` and not a `(has, text)` pair: in this
  function `undefined` and `''` behave the same for both (line 16 tests truthiness, `name` is `answeredBy ?? ''`, the
  `deviceId` spread tests truthiness, and `'' === '호스트 창'` is false like `undefined === ...`). So `''` stands for both.
- `hostText` is a whole-text compare (`string_eq` with the literal), the same as `===` on the UTF-16 texts.
- The text constant fn is not called per record (STRCOPY-F1): both hand and Pruv compare `by` with the literal directly.

## Run

```
python3 bench/l3/answeredsrc/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/answeredsrc/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/answeredsrc/run.py --only perf      # M and L cells vs hand (11 rounds)
```

`cases` needs Node 26 and the Lair checkout (`git show cabeafa5:src/logic/answered-source.ts`), or `--lair-copy DIR`
holding that file at that commit. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go to `work/`,
which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 7 lines in 2 ranges (4 and 13-18). Each range is asserted against the file at cabeafa5 by
line number, first line and sha256 prefix. The type import of line 1 is not copied (types only, stripped by Node).

Case kinds: C (the codes and the bytes of `LEGACY_LOCAL_ANSWER`), A (from, by, device → the rebuilt JSON). A field is
`~` when absent (the key is not set on the object), `-` for `''`, else the hex of its UTF-8 bytes. A cases are the full
cross of 15 `answeredFrom` values × 22 `answeredBy` values (absent, `''`, `호스트 창` and near misses `호스트 창 ` /
`호스트창` / `호스트 차` / ` 호스트 창` / double space / no-break space / trailing newline, quotes, backslash,
control bytes, U+2028, emoji, ...) × 10
`answeredDevice` values, plus 4000 random ones (seed 1).

Perf cells: `answered_source_kind` and `answered_source_name` over approval records (from code 0-3, `by` from `''`,
`호스트 창`, its near misses and device names, `device` empty or an id). M is 100 records ×2000, L is 100,000 records ×2.

## Results (2026-12-04)

- Structure: 14 fns, same names in the same order.
- Cases: 7301 (C 1, A 7300). rs/rust 0 and rs/llvm 0 unexplained differences. Judge results by kind: legacy+deviceId
  4595, legacy 1324, local 450, device+deviceId 334, null 292, legacy+deviceId+hostText 148, device 109,
  legacy+hostText 48.
- Mutants (rs/rust): 14/14 rejected by the contracts.
- Perf: Mac only, PC remeasure owed (the PC Linux lane answered 91, memory free under 40%, twice; Mac load average 58-115).
  Median ns over 11 rounds, ratio = Pruv / hand, allocations equal in every cell.

| back end | cell | Pruv ns | hand ns | ratio | gate |
|---|---|---|---|---|---|
| rs/rust | kind L | 125000 | 243542 | 0.51 | on |
| rs/rust | kind M | 102875 | 54333 | 1.89 | on (LMAPCG-P2, Mac only) |
| rs/rust | name L | 634833 | 620667 | 1.02 | on |
| rs/rust | name M | 224458 | 224291 | 1.00 | on |
| rs/llvm | kind L | 112166 | 246042 | 0.46 | on |
| rs/llvm | kind M | 234542 | 124250 | 1.89 | on (LMAPCG-P2, Mac only) |
| rs/llvm | name L | 4496583 | 474750 | 9.47 | off (LMAPCG-P1) |
| rs/llvm | name M | 3465125 | 224250 | 15.45 | off (LMAPCG-P1) |

- LMAPCG-P1: rs/llvm `answered_source_name` costs about 16 ns more per call than hand with the same allocation count.
  The copy itself is the inline `pruv_copy_v2` (one memcpy, `root_gen.ll`), and rs/rust (same Pruv source) is 1.00-1.02,
  so the extra cost is in the rs/llvm owned-text result path: the runtime allocator call (`pruv_raw_alloc_v3`) and the
  `PruvOwned` drop (`pruv_owned_free_v1`) across the module boundary. Cause not split further (asm not read). Same family
  as the rs/llvm per-call / owned-result costs waiting in LG-LLVM-9; this rs/llvm cell stays off the gate.
- LMAPCG-P2: `answered_source_kind` M is 1.89 on both back ends while L is 0.46-0.51. In M the 100 records stay in cache
  and hand runs at about 0.27 ns per call; the gap is a code-shape difference in the hot loop (not read), and the Mac was
  loaded. Remeasure on the PC lane before reading it as real.

## TS behaviour rows (no known differences)

There is no KD. The port matches the TS on every case, and there is no spec copy.

| row | kind | what | kept as |
|---|---|---|---|
| B-1 | intent | `answeredFrom` `'local'` wins over any `answeredBy` / `answeredDevice` (they are dropped) | kind 1 |
| B-2 | intent | `'device'` always gives a device answer, also with no name and no device (`name: ''`) | kind 2 |
| B-3 | intent | old records (no `answeredFrom`) with neither text are "not answered" (`null`) | kind 0 |
| B-4 | accident | any other `answeredFrom` string (`'Local'`, `'remote'`, `''`) is read as legacy, not rejected | kept: code 3 |
| B-5 | intent | `undefined` and `''` are the same for `answeredBy` / `answeredDevice` | plain `str` |
| B-6 | accident | `hostText` is only the text compare: a real device named `호스트 창`, or a legacy record with only a device id, cannot be told apart | kept |
| B-7 | accident | `hostText` needs the exact text: `호스트 창 ` (trailing space), a no-break space or a double space are not host | kept: whole-byte compare |
