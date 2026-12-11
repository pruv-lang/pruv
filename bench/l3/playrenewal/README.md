# LMAP-AIX — Bound board media renewal

`renewal_expiry` takes the original issue time and current time as independent
signed millisecond values in the ECMAScript Date range. It returns the smaller of
the ten-minute sliding deadline and the two-hour deadline from first issue. The
contract proves that both bounds hold and the result equals one of them. The
leaf has constant time and auxiliary space and uses no allocation.

The caller reads the clock and writes `expiresAt`. Token lookup, expiry sweeping,
identity and device checks stay in the Lair host. The pinned caller fixture
exercises repeated touches through the hard deadline, field preservation, and
removal at exact expiry.

Run with recent Node (including `stripTypeScriptTypes`), release pruvc, rustc,
clang and, to view linked entries on Linux, objdump:

    python3 bench/l3/playrenewal/run.py --lair /path/to/lair --show-entries
    python3 bench/l3/playrenewal/run.py --lair-copy /path/to/copied/source/tree --show-entries

Both modes hash the full pinned file before evaluating it. They use synthetic
records and explicit timestamps. The two generated lanes are proof-checked with
`--trust-callers` against inputs already inside the judged Date range. After
reviewing parity in the linked leaf, use `--bench` on a quiet Linux machine
with GNU time. This mode uses six interleaved rounds, checks a checksum of all
renewal results, reports allocations and peak heap inside the prepared batch,
and records each process's maximum RSS.
