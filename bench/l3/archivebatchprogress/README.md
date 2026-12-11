# LMAP-AKX — Archive delete batch progress

`committed_total(previous, batch_len)` adds a nonempty committed batch of at
most 200 conversations to the previous counter. It returns one `usize` and
does constant work without branches, scans, copies or allocations. The host
calls it after a successful commit and emits that counter in both
`bytesRead` and `conversations`. The initial source-exclusive count stays
fixed even if later transactions see additional rows.

Selection, transactions, rollback, file cleanup and database lifetime stay
with the archive worker. The judge runs the pinned delete path and checks
progress, commit/rollback order, terminal messages, exclusive and shared
rows, indexes and sweep order on synthetic in-memory SQLite archives.

```sh
python3 bench/l3/archivebatchprogress/run.py --lair /path/to/lair
python3 bench/l3/archivebatchprogress/run.py --lair-copy /path/to/source-copy --bench 6
```

Both modes verify the full pinned source blob. Use Node 22.13+ with
`node:sqlite`, Python, a release Pruv compiler, Rust and LLVM. The checked
entries run the judge, and the trusted entries pass a shape check before
timing prepared scalar pairs.
