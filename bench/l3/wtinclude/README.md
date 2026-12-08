# wtinclude (LMAP-UU): worktree include preview, base changes parse, base file path / kind / hidden picks, undo outside list

Port of the pure decisions of Lair `src/backend/worktrees.ts` (and `NAME_STATUS_KIND` of `git-changes.ts`) at commit `f332d96f1`:
`includePreview` (candidate limit / `killed`, the ignored filter, skip reasons nested / link / not-file / unreadable, the two sorts,
the byte total, over-files / over-bytes picks with en-US digit groups and `Math.ceil(MB)`, `approved` / `changed`), `baseChanges`
(numstat and name-status `-z` records, `NAME_STATUS_KIND`, the sort, the `BASE_DIFF_LIMIT` cut), `baseFile` (path check, kind of the
first status record, which sides are read, the hidden-reason pick) and the `undoSource` outside list (first five paths joined).
Not ported (host): `gitRun`, `lstat` / `readFile`, `hasLinkPiece`, the sha256 of pattern + list, `mergeBaseOf`, `blobText`
(including `includes("\0")`, K11), `WireError` / `wire` / `gitReason`, the `.worktreeinclude` size gate (a host fact `has_pattern`).

- `hand/wtinclude.rs`: hand Rust first. `root.pruv`: same fns, same order (28 fns, 12 pub), verified on rs/rust and rs/llvm.
  `harness.rs`: lane trait (hand / Pruv), cases and perf. `judge.mjs` runs the exact Lair lines (6 pieces, 107 lines, each a run of
  consecutive lines; `run.py` checks it; `assemble.py` builds the judge tree): `NAME_STATUS_KIND`, `byCodePoint`, `includePreview`,
  `baseChanges` and `baseFile` whole (git, lstat, `hasLinkPiece`, `blobText`, sha256 are table stubs fed by the case) and the
  `undoSource` fragment (two lines).
- Entries (Rust shape): `include_plan(cands: Vec<Cand{path, ignored, link, file, readable, size}>, has_pattern, killed, cand_limit,
  file_limit, byte_limit) -> Include{files, skipped, bytes, over: Option<OverKind>, over_count}`, `include_flags`, `over_text`,
  `group_digits`, `base_changes(names, stats, limit) -> BaseChanges{entries, dropped}`, `base_path_ok`, `base_kind`, `blob_before` /
  `blob_after`, `pick_hidden`, `undo_outside` / `undo_why`. The host passes the facts per candidate (`ignored`, `link`, `file`,
  `readable`: false when `hasLinkPiece` or `lstat` threw) and the stats as `""` when the stats git command failed.
- Redesigns: the over reason is `over: Option<OverKind>` + `over_count: u64` (LMAPPLAN105-G1 workaround, uu1b shape; `Option<Over{payload}>`
  is rejected on rs/llvm). The counts text is built by `group_digits` (LG-25 int text, no `toLocaleString`). Stats are looked up through
  an owned-key `HashMap<String, i64>` (the last record of a path wins), the family of LMAPTL-G1 / LMAPTR-P1 / LMAPFU-P1.
  `undo_outside` uses a `HashSet<ref str>` over the `Vec<String>` element view (K08).
- Sorting: JS `byCodePoint` and `a < b` both compare UTF-16 code units, so `cmp16` is that exact order: byte order, except that an
  astral character (lead byte F0..F4) sorts below U+E000..U+FFFF (lead EE / EF). `byCodePoint` is reimplemented here as `cmp16`
  (not copied from wtpreview, which sorts by plain byte order and records a KD-2 gap for it); there is no KD row in this port and the
  judge rows with astral and U+E000 / U+FFFF paths pin the exact order.
- `base_path_ok` is `baseFile`'s own check (UTF-16 length at most 4096, no NUL / backslash, no empty / `.` / `..` part, first part not
  `.git` in any case). It is not the UH `target_path` check of gitfail and shares no code with it. `.git` is matched ASCII-only
  (`toLowerCase()` of `İ` is not `i`), pinned by judge rows.
- Domain (stated, judged inside it): numstat numbers have 1..15 digits (a longer run stops growing); the record `digits\t-` (removed is
  `NaN` in JS) is not generated; candidate paths are unique; sizes and totals stay below 2^53 (`sat_add` caps at 2^53-1); link implies
  readable; a stats record with an empty path does not match (`.+`).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/wtinclude/run.py
python3 bench/l3/wtinclude/run.py --only cases|mutants|structure|perf [--random N] [--lair-copy DIR]
```
`--lair-copy DIR` holds `src/backend/worktrees.ts` and `src/backend/git-changes.ts` at `f332d96f1` (untracked; never commit it).
