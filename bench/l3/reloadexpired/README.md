# LMAP-AJK: expired crash-reload history prefix

`expired_prefix(&[i64], i64) -> usize` leaves timer scheduling, per-target
history, pending state, admission and reload side effects in the host. The
host passes the live slice and can drain the returned prefix. History order is
insertion order even across clock rollback. The first retained entry ends the
scan. With exact signed millisecond samples, subtracting 60,000 from `now`
once gives the same strict test as computing an age for each sample.

The contract bounds the count by the input length, proves all preceding
timestamps expired and proves the first remaining timestamp retained. There
is no element-wise entry precondition. For `k` expired entries the core makes
`k` timestamp comparisons plus one when a survivor remains. It has constant
auxiliary space and performs no heap allocation or buffer copy.

Run from the repository root with a release Pruv compiler, rustc, clang and
Node 26:

```sh
python3 -B bench/l3/reloadexpired/run.py --lair <Lair-git-checkout> --show-entries
python3 -B bench/l3/reloadexpired/run.py --lair-copy <source-tree> --show-entries
```

The judge checks the entire blob before extracting the callback and shift
loop. It exercises the original callback with two synthetic targets and
simulated timers, then compares count and complete retained history for 10
fixed plus 20,000 seeded inputs. Seed `0x9adea209`. The three mutants change
strict expiry, remove expired entries beyond the first survivor, and refuse
the third reload.

All three Rust hosts agree on 20,010 results each on PC Linux. The generated
Rust body uses the same borrowed slice iterator and native count. The LLVM
body lowers the iterator to a counted index loop with a separate visit
index. Both default entries retain length representation and domain checks.
The LLVM binding passes a borrowed pointer and length without copying.
Structural differences preclude a performance smoke.
