# LMAP-AJW: close-preflight poll wait

`poll_wait(left_ms: i64) -> i64` returns the signed minimum of the remaining
time and 100 ms. The contract proves the exact result for each branch and
the interval `1..=left_ms` on the caller's positive domain. The native leaf
has one comparison, one scalar result, no traversal, and no allocation.

The host owns the status requests, ending-work guard, one-time deadline,
clock reads, sleep, independent response-race timeout, and error handling.
Only a positive safe integral remainder crosses the scalar boundary.
The caller keeps its existing JavaScript expression for other numbers.
In particular, waking on the deadline still starts the next request. An
already settled reply can beat the zero-delay expiry timer.

From the Pruv root with a release compiler, Node 26, rustc, and clang:

```sh
python3 -B bench/l3/closingpollwait/run.py --lair <Lair-checkout>
python3 -B bench/l3/closingpollwait/run.py --lair-copy <pinned-source-tree>
python3 -B bench/l3/closingpollwait/run.py --lair-copy <pinned-source-tree> --bench 6
```

The judge hashes the full source blob before executing the pinned
`createBackendLink` with a ready synthetic backend and bounded virtual
timers. The lane results replace only the poll wait expression. The judge
checks complete status and error objects, requests, clock samples, timer
delays, fires and cancellations, and separately kills three deadline/wait
mutations. Seed `0x7a91b26d` supplies 20,000 mixed scalar inputs.
Linux smoke checks the linked leaves before timing the prepared positive
durations. All results feed a checksum. It reports timed allocations and
peak heap separately from whole-process maximum RSS.
