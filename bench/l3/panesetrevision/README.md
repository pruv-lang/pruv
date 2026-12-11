# Pane-set revision (LMAP-AJD)

After a successful nonempty write, the manager advances its revision to the
larger of the previous revision plus one and the second clock sample. The
pure leaf accepts exact JavaScript integers as native Rust i64 values. The
prior revision must be below Number.MAX_SAFE_INTEGER, so the result can still
be represented exactly. The proof covers both lower bounds, selection of a
candidate and range. The leaf uses constant time and space with no allocation.

The host owns row changes, conflict replies, initialization, both clock reads,
transaction failure and notification. The pinned adapter runs with a
synthetic set store and a scripted clock. The scalar judge compares complete
results to the pinned JavaScript and independent Rust across ties, rollbacks,
jumps and exact-integer boundaries.

```sh
python3 -B bench/l3/panesetrevision/run.py --lair /path/to/lair --show-entries
```

Both `--lair` and `--lair-copy` verify the complete source hash. The judge
requires Node with TypeScript (`GROK_TS_TRANSPILER` can name an installation),
a release Pruv compiler, rustc and clang. Use `--trust-callers` to inspect the
vetted scalar boundary, and only use `--bench` after reviewing both generated
entry shapes.
