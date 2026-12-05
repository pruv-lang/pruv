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
| rs/rust | name L | 3821542 | 3493334 | 1.09 | on (2026-12-05, results black_boxed, 7 rounds) |
| rs/rust | name M | 2499083 | 2740667 | 0.91 | on (2026-12-05, results black_boxed, 7 rounds) |
| rs/llvm | kind L | 112166 | 246042 | 0.46 | on |
| rs/llvm | kind M | 234542 | 124250 | 1.89 | on (LMAPCG-P2, Mac only) |
| rs/llvm | name L | 4570958 | 3669916 | 1.25 | on (2026-12-05, results black_boxed, 7 rounds) |
| rs/llvm | name M | 3438167 | 2936500 | 1.17 | on (2026-12-05, results black_boxed, 7 rounds) |

- LMAPCG-P1 (closed 2026-12-05, LG-OPT-STR-L step 4): the 9.5-15x was a harness artifact. The name lanes only read
  `.bytes().len()` of the result, so for hand Rust and rs/rust (one Rust crate) LLVM deleted the `malloc` + memcpy +
  `free` of the dead `String` and kept only the counting allocator's `fetch_add` (the alloc column still counted them:
  hand ran at about 1.8 ns per call, below one malloc). The rs/llvm result is built by `pruv_raw_alloc_v3` (runtime
  free-block cache, a thread-local) and checked by `PruvOwned::from_raw`, which LLVM cannot drop, so it alone paid for
  the heap. With the results passed through `black_box` (all lanes do the allocation) rs/llvm is 1.17 / 1.25 and
  rs/rust 0.91 / 1.09 (Mac, 7 rounds, smoke only, counted in REMEAS-n). The rs/llvm IR of the entry is the inline
  copy plus one store; no compiler change.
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

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | kind cell=L | 0.321 (0.293-0.334) | at or under hand |
| rs/rust | name cell=L | 0.961 (0.939-0.986) | at or under hand |
| rs/rust | kind cell=M | 1.448 (1.316-1.533) | over hand in every run |
| rs/rust | name cell=M | 1.011 (0.997-1.022) | noise band (over median) |
| rs/llvm | kind cell=L | 0.322 (0.317-0.343) | at or under hand |
| rs/llvm | name cell=L | 1.047 (1.005-1.058) | over hand in every run |
| rs/llvm | kind cell=M | 1.546 (1.537-1.557) | over hand in every run |
| rs/llvm | name cell=M | 1.028 (1.022-1.038) | over hand in every run |
