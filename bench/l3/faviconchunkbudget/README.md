# Favicon stream count projection (LMAP-AKZ)

`received_total(total, chunk_bytes)` proves the exact unsigned sum given
a prior total at most 8192 and a representable sum.
The host passes the view's byte length. It owns declared-length checks, reads,
the size comparison, retention, cancellation and concatenation. Equality can
continue to EOF. Overflow cancels once and returns null before retaining the
offending view. The UI host retains generation, caching and rendering policy.

Run from the repository root with proof-enabled release `pruvc`, Rust, Clang
and Node supporting `stripTypeScriptTypes`:

```sh
python3 bench/l3/faviconchunkbudget/run.py --lair ~/Projects/lair
python3 bench/l3/faviconchunkbudget/run.py --lair-copy /path/to/pinned/copy --bench 6
```

Both modes check the complete source blob. The judge compares exact bytes,
reader calls and UI application traces from pinned `readLimited` and
`createFavicon.update` on 18 fixed and 20,000 seeded cases. It exercises four
stream mutants. Optional smoke measures prepared counts after inspecting the
trusted release shapes, independently of stream reads and data URI encoding.
