# replypaths (LMAP-EG)

Port of the decision half of Lair `src/backend/reply-paths.ts` at commit **654d6c67** (`/Users/spica4345/Projects/lair`):
does a path the AI wrote in its reply really appear as a path, what kind of path is it, and where does a relative path
that is missing under the project turn up instead (same rel under other roots, then a bounded suffix walk).

| Pieces | TS | Pruv (`root.pruv`) and hand Rust (`hand/replypaths.rs`), same shape |
|---|---|---|
| constants | `4096`, `budget 20000`, `depth > 6` | `max_value_units()`, `walk_budget()`, `max_depth()` |
| appears | `appearsAsPath(text, form)` | `appears_as_path` (+ `match_at`, `before_blocks`, `after_blocks`, `is_alnum`) |
| kind | `NETWORK_PATH`, `/^file:\/\//i`, `~/`, `isAbsolute` in `pathInTexts` | `is_network_path`, `path_kind(v, platform) -> 1..6` (+ `has_prefix_fold`, `fold_eq`, `is_absolute`) |
| value guard | `!value \|\| value.length > 4096 \|\| includes('\0')` | `path_value_ok` (UTF-16 units counted from UTF-8 bytes) |
| encode | `encodeURI` | `encode_uri -> String` (+ `uri_keep`, `hex_digit`) |
| find | `texts.find(.. forms.some(appearsAsPath))`, literal pick | `find_text(texts, value, decoded) -> index or -1`, `literal_is_value` |
| roots | `replyPathRoots`, `new Set([project, ...roots])` | `reply_path_roots`, `walk_roots` (+ `dedup_roots`, `own`) |
| rel | `outsideRel`, `rel.split(/[\\/]/).filter(Boolean)` | `outside_rel(rel, platform)`, `rel_parts -> Vec<String>` |
| walk | `findBySuffix` steps, `SKIP_DIRS`, best / tie | `walk_enter`, `entry_code`, `skip_dir`, `suffix_score`, `best_code` |
| elsewhere | `replyPathElsewhere` head and tail | `elsewhere_code(present, rel, platform)`, `suffix_verdict` |

The host keeps fs (`existsSync`, `lstatSync`, `readdirSync`), `join` / `relative` / `resolve`, `homedir`, `decodeURI`
(passes the decoded form, or the value when it throws), `fileURLToPath`, the Session / Delegation walks that gather
the root list, the recursion of the walk and the wire errors (codes 2 / 4 and `path_value_ok` false map to them).
The second `NETWORK_PATH` test in `pathInTexts` runs on the resolved path, so it is host side too. Platform is a code:
0 win32, else posix.

Known differences (not generated): KD-1 `encodeURI` of a lone surrogate throws `URIError` in TS; a UTF-8 `str` cannot
hold one. KD-2 an empty form makes `appearsAsPath` loop forever in TS; the port has `requires len(form) > 0` (callers
never pass one: the value is non-empty, so are its decoded and encoded forms).

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/replypaths.rs` | hand Rust, written first, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host stand-ins (in-memory fs, recorded resolve calls) |
| `harness.rs` | `cases <file>` prints `hand\|pruv` per case (one host composition per op, run with each lane); `perf <rounds> <cell> <n>` |
| `run.py` | cases (fixed boundaries + random per op A/U/O/P/R/E, judged), mutants, smoke perf |

Run (Linux lane, the Lair repo not needed there):

```
mkdir -p /tmp/x/src/backend                                                        # once, any dir
git -C ~/Projects/lair show 654d6c67:src/backend/reply-paths.ts > /tmp/x/src/backend/reply-paths.ts
python3 bench/l3/replypaths/run.py --only cases   --lair-copy /tmp/x
python3 bench/l3/replypaths/run.py --only mutants --lair-copy /tmp/x
python3 bench/l3/replypaths/run.py --only perf
```

Without `--lair-copy` run.py reads the file with `git show` from `/Users/spica4345/Projects/lair`. The compiler is
`$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`. Outputs go to `bench/l3/replypaths/work/` (not committed).

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 0.7-9.2 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | appears M calls=1000 | 0.294 (0.271-0.326) | at or under hand |
| rs/rust | appears L calls=100000 | 0.299 (0.140-0.305) | at or under hand |
| rs/rust | encode L calls=100000 | 0.841 (0.803-0.877) | at or under hand |
| rs/rust | roots L calls=10000 | 1.417 (1.336-1.445) | over hand in every run |
| rs/llvm | appears M calls=1000 | 0.297 (0.277-0.315) | at or under hand |
| rs/llvm | appears L calls=100000 | 0.299 (0.289-0.405) | at or under hand |
| rs/llvm | encode L calls=100000 | 1.080 (1.073-1.397) | over hand in every run |
| rs/llvm | roots L calls=10000 | 1.139 (1.064-1.805) | over hand in every run |
