# xferpkg — LMAP-FH: transfer package open checks

Port of the decision half of Lair `src/backend/transfer/package.ts` at commit **efbc399e** (the `src/backend/transfer/`
folder is unchanged up to Lair d4ba65e3). Written hand-first: `hand/xferpkg.rs` came first, `root.pruv` has the same
fns in the same order with contracts that pin the boundary values (12-byte minimum and MAX_BYTES, MAX_HEADER, the
1..200 id length and byte class, the 24 h edge, the empty-input results, the `-9` host guards).

## Pieces

| Lair efbc399e | Here | Notes |
|---|---|---|
| `package.ts:17-20` `MAGIC`, `MAX_BYTES`, `MAX_HEADER`, `KEEP_MS` | `magic()`, `max_bytes()`, `max_header()`, `keep_ms()` | constants as fns (LMAPAL-G2) |
| `package.ts:21-24` `safeId` + `schema.ts:12` `ID` | `id_byte`, `safe_id(id) -> bool` | byte length 1..200 and `[a-zA-Z0-9_-]`; the host throws `transfer-invalid-id` |
| `package.ts:253-257` size / magic / header length | `header_problem(size, prefix) -> i64` | the 12 prefix bytes compared byte by byte, `readUInt32BE` as shifts; -1 size, -2 header, else the length |
| `package.ts:261-272` `held` / `only` / `kindOk` | `held`, `allowed`, `only`, `kind_ok(kind, counts, blobs) -> bool` | kind codes 0 notes .. 6 mcp; `counts` per key in the `keys` order (-1 absent, else the length; folder 0 when present) |
| `package.ts:273-281` the blob walk | `own`, `blobs_problem(names, offsets, bytes, session_ok, kind, size, header) -> i64` | local `HashSet<String>`; `session_ok[i]` is the host's `sessionBlobName`; -3 blob, -1 total size |
| `package.ts:282-287` the items walk | `fold_own`, `digits`, `file_named`, `items_problem(source_ids, versions, file_counts, file_names) -> i64` | ASCII fold (ids passed `ID`), `${id}/${version}-` as a byte prefix compare without a joined text; -4 duplicate, -5 file |
| `package.ts:319-337` `sweepTransferPackages` | `same`, `sweep_old(now, mtimes) -> Vec<i64>`, `stage_dir(side, is_dir, name) -> bool` | `mtimes` = floor(mtimeMs): `now - m > K` iff `floor(m) < now - K` for integer now, K |

Not ported (host): the fs calls (`openRegular`, `fstatSync`, `readExact`, `readdirSync`, `lstatSync`, `rmSync`),
`packagePath`, the manifest `JSON.parse` + valibot parse, `sessionBlobName`, `validateFolder`, `checkSessions`,
`validateSkills`, `validateMcp`, `checkPaneSets`, `Date.now`, the returned object (`close` / `stage` / `extract`).
`harness.rs` holds the host flow in the TS order (id, size, header, kind, blobs, total size, items).

## Intent / bug / accident

- Intent (kept): every check and its order (first failure wins); the blob `bytes > size - 12 - length - end` guard;
  case-insensitive item ids; the file prefix check; files older than 24 h removed, `in/stage/*` children too, a failing
  lstat skips the rest of that entry.
- Bug: none found. Accident (kept, same answer): `name.startsWith(`${id}/`)` is implied by the second startsWith (one
  check here); `toLowerCase` over non-ASCII cannot be reached (the parse checks `ID` first; `items_problem` re-checks
  `safe_id` and returns the host guard -9).
- Known differences: none. The spec column of `judge.mjs` is the TS column.

## How to run

```
python3 bench/l3/xferpkg/run.py                    # structure, cases, mutants, perf (needs /Users/spica4345/Projects/lair at efbc399e)
python3 bench/l3/xferpkg/run.py --only cases       # or mutants / perf
python3 bench/l3/xferpkg/run.py --lair-copy DIR    # DIR/src/backend/transfer/{package,schema}.ts as they are at efbc399e
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/xferpkg/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). `run.py` asserts each copied range by line number, first
line and sha256 prefix (schema.ts l12, package.ts l17-24 and l250-337), writes `work/lair/lair.ts` (a stub for the
imports, fs, valibot, the validators and the clock, then the Lair lines), runs `judge.mjs` (Node strips the types) and
compares every case on rs/rust and rs/llvm.

## Results (2026-12-05)

- Cases (PC Linux lane): 30,850 (1 `K`, 3,624 `I`, 26,134 `P`, 1,091 `W`), 0 unexplained differences on rs/rust and
  rs/llvm; no KD rows.
- Mutants (PC Linux lane): 40, all killed — 22 by cases, 18 rejected by the verifier.
- Structure vs hand: 0 (20 fns, same names in the same order).

Perf, smoke, loaded (Mac, 1-min load 3.8-3.9; median ns over 11 alternated rounds; ratio Pruv / hand; two runs):

| Cell | rs/rust ratio | rs/llvm ratio | allocs Pruv / hand (rust; llvm) |
|---|---|---|---|
| blobs_problem L 100,000 blobs | 1.03-1.07 | 1.32-1.38 | 100,016 / 100,016; 100,014 / 100,016 |
| items_problem M 10,000 items x 10 files | 0.87-0.88 | 0.88-0.90 | 10,013 / 10,013; 10,011 / 10,013 |
| safe_id L 100,000 ids | 1.01-1.02 | 0.32 | 0 / 0 |

No cell >= 1.5x. Cells over 1.0x (blobs rs/rust, blobs rs/llvm, safe_id rs/rust): smoke only, owed to REMEAS-n.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.1-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | blobs cell=L | 1.151 (1.085-1.154) | over hand in every run |
| rs/rust | safe_id cell=L | 0.995 (0.993-1.005) | noise band (under median) |
| rs/rust | items cell=M | 1.051 (1.037-1.057) | over hand in every run |
| rs/llvm | blobs cell=L | 1.513 (1.454-1.571) | over hand in every run |
| rs/llvm | safe_id cell=L | 1.209 (1.192-1.230) | over hand in every run |
| rs/llvm | items cell=M | 1.040 (1.022-1.045) | over hand in every run |
