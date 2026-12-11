# Screen command timer delays

`timeout_delay` and `hurry_delay` take only the absolute deadline and the
clock sample for that timer. Each uses fixed-cost binary64 arithmetic and
one selection, with no allocation. Contracts preserve the result bits and
NaN classification for every input. The hurry subtraction is left-associative.

The desktop host calculates the dispatch deadline once and carries it through
retries. It registers the timeout and then the hurry timer with separate
clock reads. It owns page identities, subscriptions, settlement, timer
handles, destroyed-content checks, and IPC. The wait policy stays outside
the scalar entries.

Run `python3 -B run.py --lair /path/to/lair --show-entries` with a release
Pruv compiler. The runner checks the full source hash, evaluates the pinned
local command path with a virtual clock, and substitutes each native lane's
scalar results into that path. Use `--lair-copy` for a staged copy of the same
source. The fixtures use seed `0x71e1a14d`.

After the generated functions pass the structure check, use
`--smoke-after-shape --rounds 6` on a quiet Linux host to time the prepared
scalar inputs and measure allocations, peak heap growth, and process RSS.
