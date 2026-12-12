# Scan order

Pure decisions from Lair commit `5f14b25b`, `src/renderer/migrate-view.ts`: the read follow-up (`follow`, line 164), the recency order and repo grouping (`byRecent`, `rebuildOrder`, lines 343-380), `totalOf` (391), `selectable` (396) and `statusKind` (549).

- `hand/scanorder.rs` is the Rust reference. `root.pruv` and `pruv.json` build the same entries.
- Columns shape: a scan is passed as parallel columns (`ids`, `repo_keys`, `has_repo`, `other`, `ts`, `has_ts`). Order results are row indices (`Vec<i64>`). `top_order` returns the head row of each top-level item and `group_children` returns the children of one repo group. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/scanorder/NOTES-GAPS.md`).
- `lair-lines.json` preserves the source lines (`judge.mjs` asserts them against the supplied copy and runs them in an isolated Node VM). `harness.rs` decodes test packets and measures smoke. `run.py` builds both backends, compares cases, runs source mutants and measures perf smoke.

The host keeps: `otherLabel` (i18n text), `missingEngines` (reads the host `installed` map), the millisecond constants and timers behind `follow`, DOM, IPC and the scan itself. Ids and repo keys compare by UTF-8 byte order; the pinned code compares UTF-16 code units. The judge also runs the pinned code on order-preserving re-encoded ids to get the specified order and counts the cases where they differ.

## Run

From the Pruv worktree root, with Node providing `node:module.stripTypeScriptTypes`, Python 3, rustc, clang and the rs compiler. `--lair-copy` defaults to the adjacent `_lair` directory and must contain `src/renderer/migrate-view.ts` at the pinned commit.

```sh
python3 bench/l3/scanorder/run.py cases --lair-copy bench/l3/scanorder/_lair
python3 bench/l3/scanorder/run.py mutants --lair-copy bench/l3/scanorder/_lair
python3 bench/l3/scanorder/run.py perf --rounds 7
```

The LLVM build links through `tests/llvm_lto.py` `bench_link_args`.
