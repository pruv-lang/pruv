# Lair custom skills

LMAP-QP ports the pure custom-skill rules from Lair `5f14b25b`.
In the pinned `src/backend/lair-custom-skills.ts`, the limits are at lines
15–17, the folder expression is at line 19, copy decoding is at lines 31–40,
global scope and record decoding are at lines 43–82, the metadata cap is
at lines 84–89, and frontmatter is at lines 91–108. Project path construction
and containment are at lines 240–250, and summary filtering and engine order
are at lines 262–271. The ID expression comes from
`src/backend/input-limits.ts:8`.

The hand Rust walks bytes as `u8` with `usize` offsets. Both implementations
borrow text inputs. Records use typed facts, and summary filtering reads a
sequence of structs and returns ordered indices. The host decodes unknown
values, supplies account-ID, safe-integer and path comparison facts, and
assembles retained records from their original fields. Project equality is
also supplied as a row fact, using exact string equality and requiring a
selected project. Path builders accept normalized absolute POSIX roots
and validated folder components. Filesystem operations, platform-specific
path normalization, and registry I/O belong to the host.

Frontmatter scans at most 80 lines, handles BOM and CRLF, and counts UTF-16
units while copying names into Rust strings. See NOTES.md (`pruv-internal/notes/bench/l3/customskills/NOTES.md`) for
the clipping difference and proof boundaries.

Run from the Pruv root with Node 26, Python 3, a Rust toolchain, clang, Z3,
and a release `pruvc-rs` compiler. Set `PRUVC_RS` to select a different
compiler binary. The Node judge reads the TypeScript directly from the pinned copy.

```sh
python3 bench/l3/customskills/run.py --only cases --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/customskills/run.py --only mutants --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/customskills/run.py --only perf --rounds 5 --lair-copy work/lmapqpqqqr/lair
```

Perf alternates separate hand and Pruv processes. The displayed time is
median in-process nanoseconds per call, and RSS is the largest process
peak across the rounds, in KiB.
