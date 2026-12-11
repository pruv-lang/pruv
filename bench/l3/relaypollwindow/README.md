# LMAP-ALH · Browser relay polling windows

| Entry | Hand Rust and Pruv shape |
|---|---|
| `poll_recent` | A Boolean and two binary64 values by value, returning a Boolean. The first-poll flag short-circuits subtraction and the inclusive comparison. |
| `poll_delay` | Two binary64 values by value, returning a u64 duration in milliseconds. Subtraction precedes the strict comparison that selects 2000 or 5000. |

Both functions are constant time with no scans, aggregate copies or allocation. The host owns tab identity, event sequencing, listeners, timers, login refresh and relay requests. It reads the recency clock after a successful tab reply while listeners remain, and uses a separate scheduling clock after login refresh when a timer is needed. A capture attempt stamps its time before sending.

Run `python3 bench/l3/relaypollwindow/run.py --inspect` with the release compiler or set `PRUVC_RS`. The judge pins the whole source in Git and `--lair-copy` modes. It drives the original public relay and replays the compiled results in its virtual host. Seed 31002 supplies 20,000 cases containing both numeric decisions. After confirming matching structure, `--bench 6` measures both entries on prepared inputs.
