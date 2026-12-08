# Sync push / pull / folder name benchmark (LMAP-UY)

The Pruv and hand Rust ports implement the pure decisions of Lair `src/backend/sync-engine.ts` at `8abc683d7`:
`wanted` (settings / records switch), the push row plan (`needs_stamp`, `push_act` skip / done / same / bump, `push_blobs`),
the version vector bump (`vv_bump`), the excluded list compare, the manifest rewrite need (`manifest_due`) and `lastPushAt` need (`last_push_due`),
the pull candidate filter and order (`pull_order`: kind, `wanted`, session id check, rank then id), the candidate device order (`sort_devices`)
and `fixFolderNames` (group by lowered name, rename every later folder to the first free `name N`, name cut at 60 UTF-16 units).
`Ver` / `vv_bump` are copied from `bench/l3/syncpick` (the fn is `pub` here, name unchanged), `trim_end` / `js_space` from `bench/l3/gitstatus`,
`cut_units` / `unit_of` from `bench/l3/wtmerge`.
The `SAFE_ID` check (`/^[A-Za-z0-9_-]{1,64}$/`-style ids, a 36 char uuid text is inside it) is subsumed by the session id check, so `safe_id` was not ported separately.
Not ported: the stores and vault, `readManifest` / `flushManifest`, `consider`, `vvValid`, the blob and file moves, every await / retry, i18n texts.
The host passes the facts it read (current record, hash, vault presence, stale flag, own manifest entry) as params.

Entry shapes: `push_act(ref Row)` is called per row (`Vec<Act>` with a `Vec` payload is rejected, GAPFIX11-D3 / K02), `Row` has `Option<String>` fields,
`manifest_due` takes flat facts, `vv_bump(Vec<Ver>, str)` is a separate public fn.

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-1: a version counter at 2^53-1 stays put in the port (Lair `n + 1` loses precision, the host guard is in `vvValid`).
- KD-2: ids / pull keys / device ids compare in byte order, Lair `localeCompare`-free default sort compares UTF-16 units.
- KD-4: only ASCII white space is trimmed (`trimEnd` in the folder suffix).
- KD-8: an astral character that would straddle the 60 unit cut is dropped in the port; Lair keeps a lone surrogate.
- KD-9: a pull key without `:` is dropped (Lair accepts e.g. `settingX` as a setting).
- KD-10: folder names are lowered by ASCII only (Lair `toLowerCase` is Unicode).

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. The push facts, manifest due and pull key tables are run
exhaustively before the random rows. The Lair functions are run from exact line cuts (asserted, `--print-cuts`) with host stubs.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 5 [--cells push_act_M,bump_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing `src/backend/sync-engine.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 7660 (seed 1, 3000 random + exhaustive tables); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD-9 122, KD-2 43, KD-10 7, KD-4 7, KD-8 2, KD-1 1
- Mutants killed: 80/80
- Structure diff vs hand: 0 (11 public signatures)
- Smoke (PC Linux, K=9): max 2.00x (rs/llvm order_L, sort comparator cost, GAPS LMAPUY-P1), rs/rust max 1.44x (folders_M); allocations equal except folders_M (+30%)
