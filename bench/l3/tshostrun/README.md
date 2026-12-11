# tshostrun · LMAP-OI / LMAP-AEI

This benchmark compares scripted host operations with the Tailscale host at Lair
`fc7754176`. The judge verifies the full blobs, then runs host lines 40–58 and
60–145. It also runs the bindings block at lines 138–140 independently and binds
the declaration at `src/remote/shared.ts:1226` in its factory.

The hand Rust and Pruv entries own the request guard, serialization verdict,
address replacement, port moving and reopening decisions, and settings patch
plan. The host maintains the pending promise and renders localized errors. An
invalid explicit port fails first. A valid off request reaches the off branch,
including port 8448. An explicit on request at 8448 rejects before any effects.
An omitted on port bypasses the explicit request test even if current settings
specify 8448.

The fixture lanes cover:

| Lane | Behavior |
| --- | --- |
| G | Concurrent requests share the promise or return busy, and a rejection clears the pending slot. |
| F | Off requests and removal of the address after a ready result. |
| M | Ordered mark, state, close, open, reopen, current settings and save calls. |
| L | Address replacement and rebinding independently, including duplicate removal and order. |

The wire format represents phases and origin IDs as integers and an omitted
port with a negative marker. The harness converts that marker into
`Option<i64>` at the request decision. The three lanes compare complete traces
and projected results, including localization keys and the reserved port
argument. All calls use scripted values.

```sh
python3 bench/l3/tshostrun/run.py --lair-copy /path/to/oracle
```

The external directory contains `src/desktop/remote-routes/tailscale-host.ts`
and `src/remote/shared.ts` from the pinned commit. Without the argument, the
runner uses the bundled host and reads the shared declaration from the Lair Git
checkout. The default seed is 2026 with 20,000 random cases after the fixed suite.
The runner builds Rust and LLVM and checks 15 mutant intents. LLVM requires
clang and the Node judge requires `stripTypeScriptTypes`.

On a quiet machine after shape comparison, `--perf` runs nine alternating
samples per backend and cell by default. The runner reports median time,
allocation count, peak heap above cell setup, and process maximum RSS.
