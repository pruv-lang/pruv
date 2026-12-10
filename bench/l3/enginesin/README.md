# enginesin: engine and system input validation (LMAP-MC, re-shaped in LMAP-ABJ)

Rust and Pruv ports of the input readers of Lair `dc75b4738` `src/backend/inputs/engines.ts`,
`src/backend/inputs/engine-import.ts`, `src/backend/inputs/sync.ts` and `src/backend/inputs/system-resources.ts`.

## Shapes

| Request | Entry | Accept / reject |
|---|---|---|
| check-engine | `check_engine(object, engine: TextField)` | `Result<Option<Engine>, EngineFail>`; `Ok(None)` is no engine field |
| engine-path | `engine_path(object, engine, path: PathField)` | `Result<(), PathFail>`; `Null` reverts the path |
| engine-install, engine-update | `engine_install`, `engine_update` | `Result<Engine, EngineFail>` |
| engine-install-cancel, engine-update-cancel | `engine_install_cancel`, `engine_update_cancel` | `Result<(), JobFail>` |
| engine-update-all | `engine_update_all(object, shape: ListShape, engines)` and `engines_of(engines)` | `Result<(), ListFail>`; `engines_of` keeps the first copy of each engine |
| engine-update-all-cancel | `engine_update_all_cancel(batch)` | `Result<(), BatchFail>` |
| engine-import-list, engine-import-open | `engine_import_list`, `engine_import_open(source, folder: FolderPath, thread, mode: Option<OpenMode>, account: TextField)` | `Result<(), ImportFail>` |
| session-take-over | `session_take_over(session, request, project: FolderPath)` | `Result<(), TakeOverFail>` |
| system-resources | `system_resources(object, detail: DetailField)` | `Result<bool, DetailFail>`; `Ok(true)` keeps `detail` |
| local-model-unload | `local_model_unload(provider_ok, model, url: TextField)` | `Result<bool, UnloadFail>`; `Ok(true)` keeps `baseUrl` |

`Engine` is parsed by `engine_of` and `OpenMode` by `mode_of`.

Host-side, not ported (they read no input in the judged lines; the harness answers them):

- the ten `sync-*` kinds: the judgment is Lair's `checkSyncRequest`, outside the judged ranges;
- `engine-auto-update-state`, `engine-import-sources`, `system-resources-cleanup`.

`isAbsolute`, `validAccountId`, field reads and returned-object assembly also stay with the host.

## Sources

`run.py` asserts 16 ranges (126 lines) by line number and sha256; `judge.mjs` cuts the copy by the same ranges, strips
the TypeScript annotations and runs the result against a minimal Valibot stand-in. No Lair source line is kept here.

| Check | Source |
|---|---|
| 10 engines, list cap 10 | `src/shared/contracts.ts:466`, `src/backend/inputs/engines.ts:17` |
| Engine path 4096 UTF-16 units, batch ID 1-100 | `src/backend/input-limits.ts:2`, `src/backend/inputs/engines.ts:11-18` |
| Import source 1-80, thread 1-200 | `src/backend/inputs/engine-import.ts:8-14` |
| Absolute path 8192 UTF-16 units | `src/backend/inputs/common.ts:103`, `src/shared/input-limits.ts:3` |
| UUID, model 1-128 ASCII bytes, base URL 2048 UTF-16 units | `src/backend/requests/common.ts:71`, `src/backend/inputs/common.ts:22,94,97`, `src/shared/requests/system-resources.ts:4-11` |
| 10 sync kinds | `src/shared/sync-contract.ts:113`, `src/backend/inputs/sync.ts:14-16` |

## Notes

| Item | Coverage |
|---|---|
| LMAPPLAN181-G1 | `Result<Vec<Engine>, _>` is refused as an entry result, so the list check and the dedup are two functions in both lanes. |
| LMAPKO-G1 | Pruv string indices, `vec_get` and byte values are i64; hand Rust uses u8 and usize. The structure check folds these. |
| KD-1 (LG-DX) | POSIX and Windows absolute-path differences are checked with Node `path.posix` / `path.win32`. |
| UTF-16 | A lone surrogate travels as a same-length U+FFFD; the host reassembles the original string. |
| Sparse lists | A case names the holes (`holes`) and the judge cuts them; the stand-in `array` reads holes as `undefined`, as Valibot does. |

## Running

```sh
python3 bench/l3/enginesin/run.py                     # structure, cases (both back ends), perf, mutants
python3 bench/l3/enginesin/run.py --only structure
python3 bench/l3/enginesin/run.py --only cases
python3 bench/l3/enginesin/run.py --only mutants
python3 bench/l3/enginesin/run.py --only perf --rounds 9
```

The sources come from `git -C $LAIR_REPO show dc75b4738:<path>` (default `~/Projects/lair`). Without the Lair
repository, make a copy with `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/enginesin` and pass `--lair-copy DIR`.

## Results (2026-12-11, main ef91abb7 + this re-port)

- Cases (Mac): 3 197 (2 460 generated, 737 fixed), 0 unexplained on rs/rust and rs/llvm, hand and Pruv.
- Mutants (Mac): 10/10 killed.
- Structure (Mac): 0 differences over 30 fns and 16 types.

Performance smoke (PC Linux, 9 alternating rounds, Pruv / hand Rust; memory over 1M calls, max RSS equal in every
cell):

| Cell | rs/rust | rs/llvm | Allocs (llvm) | Peak heap rust, llvm (bytes) | GAPS (rust, llvm) |
|---|---|---|---|---|---|
| engine_update_all_M | 1.102x | 1.410x | 2x hand | 8/5, 45/5 | LMAPABJ-P1, P4 |
| thread_id_L | 0.969x | 1.540x | 0/0 | 0/0, 0/0 | -, P5 |
| system_resources_tiny | 0.984x | 1.209x | 0/0 | 0/0, 0/0 | -, P6 |
| engines_of_L | 1.108x | 1.514x | 2x hand | 10/10, 86/10 | P2, P7 |
| local_model_unload_M | 1.078x | 2.146x | 0/0 | 0/0, 0/0 | P3, P8 |

`engines_of` reserves `len(engines)` once (`vec_reserve`, hand `Vec::with_capacity`); before that rs/llvm was 2.030x
with 3 allocations per call.
