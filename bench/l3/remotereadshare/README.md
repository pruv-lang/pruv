# LMAP-ALG · Pending Git read sharing

`share_eligible` uses two binary64 values by value and returns a Boolean. Hand Rust and Pruv subtract in the same order and use an inclusive comparison. A backwards clock remains eligible. The work is constant time, with no scans, aggregate copies or allocations.

The host owns the clock, folder normalization, the full, light and badge maps, the ordered backend calls, and the lifetime and identity of each Promise. The shared path samples before the map lookup. A light read can borrow an eligible full read; it reads that clock only when a full entry exists and the request is not fresh. On a miss it samples again in the shared path. Completion removes the entry only if it is still current.

Run `python3 bench/l3/remotereadshare/run.py --inspect` with the release compiler or set `PRUVC_RS`. The judge checks the entire oracle blob in Git and `--lair-copy` modes, runs pinned host code with synthetic requests, and replays each compiled lane's answers in that host. Seed 31001 supplies 20,000 inputs. After confirming matching structure, `--bench 6` measures the predicate on prepared numeric inputs.
