# broadscope (LMAP-EQ)

Port of the decision half of Lair `src/backend/broad-scope.ts` at commit **5ee126a9** (`/Users/spica4345/Projects/lair`):
is a folder too wide to work in (drive root, home, system folder, secret), is it a pseudo filesystem, does it hold the
app data folder, may a project use it (checkBroad), the broad-root cache steps, the neutral folder list, and which
child or path piece a walk skips. The `path-compare.ts` pieces it reaches (windowsForm, withinKey) come from the LMAP-Y
ports (`form.*`, `winroot.*`, copied unchanged).

| Pieces | TS | Pruv (`root.pruv`) and hand Rust (`hand/broadscope.rs`), same shape |
|---|---|---|
| constants | `BROAD_TTL_MS`, `BROAD_CACHE_MAX` | `broad_ttl_ms()`, `broad_cache_max()` |
| fold | `folded`, `within`, `inside` | `folds`, `folded -> String`, `fold_is`, `byte_eq`, `prefix_eq`, `within_fold`, `inside` |
| wide | `wideKind`, `tooWideFolder`, `isDriveRoot`, `/^\/volumes(\/[^/]+)?\/?$/` | `wide_kind`, `too_wide_folder`, `is_drive_root`, `volume_form` |
| system | `systemFolderOf(path, systems)` | `system_folder_index -> index or -1` |
| pseudo | `PSEUDO_FILESYSTEMS`, `pseudoFilesystemOf` | `pseudo_count`, `pseudo_root(i)`, `pseudo_filesystem_of` |
| kind | `broadKind`, `holdsData`, `checkBroad` (throws) | `broad_kind -> 0..4`, `holds_data`, `check_broad_code` (-1 pseudo, -2 data, -3 consent) |
| cache | `sharedFolders`, `computeBroad`, `isBroadRoot` cache steps | `shared_refresh(has, age)`, `compute_broad`, `cache_verdict(age, size, hit)` (1 hit, 2 clear+set, 3 set) |
| neutral | `registerNeutralFolder`, `isNeutralFolder` | `neutral_index -> index or -1` (host pushes on -1), `is_neutral_folder` |
| skip | `childSkip`, `blockedPathIn`, `join`, `rel.split(/[\\/]/)` | `child_skip_code -> 0..4`, `blocked_piece_index -> index or -1`, `join_sep`, `push_piece`, `skip_of` |

The host keeps realpath / `canonicalPath`, `homedir`, the env and realpath step of `systemFolders`, the secret checks
(passed as a bool, or for `blockedPathIn` as the index of the first piece the check flags), the cache map, the clock, the
neutral list itself and the wire errors (codes map to them). Platform is a code: 0 win32, 1 darwin, 2 linux, 3 other.
Inputs are canonical paths (absolute, no `.`/`..`, no doubled separator, a trailing separator only at a root, UNC roots
with their trailing `\`; win32 child-skip parents use `\`).

Known differences: KD-1 `toLowerCase` is Unicode in TS, the port folds ASCII A-Z only. KD-2 darwin input is taken as
NFC (TS normalizes; Rust std has no NFC, LG-19). The judge prints three columns (as written; `normalize` = identity;
plus ASCII `toLowerCase`) and the port is compared against the third; the run counts the cases where the columns differ.

| File | |
|---|---|
| `root.pruv`, `form.pruv`, `winroot.pruv`, `pruv.json` | the Pruv port |
| `hand/broadscope.rs`, `hand/form.rs`, `hand/winroot.rs` | hand Rust, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines of both files (LMAP-O form), host stand-ins (platform, join/parse, clock, secret flags) |
| `harness.rs` | `cases <file>` prints `hand\|pruv` per case (ops F I W D S Q K H C V N G X Y); `perf <rounds> <cell> <n>` |
| `run.py` | cases (fixed boundaries + random per op, judged), mutants, smoke perf (inside / broad_kind / blocked, 100,000 calls) |

Run (Linux lane, the Lair repo not needed there):

```
mkdir -p /tmp/x/src/backend                                                        # once, any dir
for f in broad-scope path-compare; do git -C ~/Projects/lair show 5ee126a9:src/backend/$f.ts > /tmp/x/src/backend/$f.ts; done
python3 bench/l3/broadscope/run.py --only cases   --lair-copy /tmp/x
python3 bench/l3/broadscope/run.py --only mutants --lair-copy /tmp/x
python3 bench/l3/broadscope/run.py --only perf
```

Without `--lair-copy` run.py reads the files with `git show` from `/Users/spica4345/Projects/lair`. The compiler is
`$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`. Outputs go to `bench/l3/broadscope/work/` (not committed).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | inside L calls=100000 | 0.961 (0.936-0.996) | at or under hand |
| rs/rust | broad_kind L calls=100000 | 0.819 (0.803-0.851) | at or under hand |
| rs/rust | blocked L calls=100000 | 0.991 (0.962-1.007) | noise band (under median) |
| rs/llvm | inside L calls=100000 | 1.019 (0.997-1.056) | noise band (over median) |
| rs/llvm | broad_kind L calls=100000 | 1.061 (1.060-1.103) | over hand in every run |
| rs/llvm | blocked L calls=100000 | 1.038 (0.990-1.093) | noise band (over median) |
