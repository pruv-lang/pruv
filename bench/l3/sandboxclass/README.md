# Codex sandbox probe verdict

This LMAP-MS piece ports the pure parts of Lair `src/backend/codex-sandbox-probe.ts`
at commit `417befa1`: the constants (lines 14-26), `ARGUMENT_REJECTED` (line 128),
`firstLine` (204-210), the `classify` ladder (247-271), `remember` (272-277) and the
cache-age test in `probeCodexSandbox` (line 316). The Node judge asserts every pinned
line against the Lair copy, then runs the real TypeScript (types stripped) with fake
host facts (`existsSync`, `bwrapPolicyExists`, `wire`, `unchecked`, `blocked`, the cache map).

## Encoding

| Entry | Inputs and results |
| --- | --- |
| constants | `timeout_ms`, `max_output`, `cache_ms`, `cache_failed_ms`, `cache_limit`, `max_policy_files`, `max_policy_bytes`. |
| `argument_rejected` | The six error alternatives as byte-loop substring finds (gap row LMAPHS-G1). |
| `classify_code` | Host facts become ints and flags: exit code, problem length, probe output, bwrap state (0 none, 1 `/usr/bin/bwrap`, 2 other), restricted, apt, extra profile present, policy (0 exists, 1 none, 2 unknown). Result 0 ok, 1 unchecked, 2/3 bwrap missing (3 with apt), 4 other, 5 uid-map maybe, 6 bwrap path, 7 existing policy, 8 unverified, 9 commands, 10 commands with `apt install apparmor-profiles`. |
| `first_line` | Offsets into the UTF-8 text (gap row LMAPJU-G1): first line, and the joined second line when the first ends in `:`. The 200 UTF-16 unit budget is counted once from UTF-8 (4-byte lead = 2 units). |
| `cache_fresh` | Age below 60 s when failed, below 10 min otherwise. |
| `remember_order` | Cache key order after delete, append and eviction past 8. |

## Known differences (KD)

- KD-1: the Pruv entry trims ASCII whitespace only; JS `trim()` also drops non-ASCII space (` `, `　`, ` `, `﻿`). The judge asserts the TS result differs and judges the Pruv rule.
- KD-2: a surrogate pair cut at unit 200 leaves a lone surrogate in TS; the Pruv entry stops before the pair. The judge removes that trailing half before comparing.
- Contract gap LMAPKF-C1: `contains` and the ladder are pinned only partly (short text never matches; result ranges and branch conditions); the text-dependent leaves and `first_line` content rest on the Node judge.

## Running

```sh
python3 bench/l3/sandboxclass/run.py --lair-copy <dir holding src/backend/codex-sandbox-probe.ts>
python3 bench/l3/sandboxclass/run.py --lair-copy <dir> --perf
```

`--perf` is smoke only: classify with 4 KiB output, `first_line` with many blank lines,
a tiny `cache_fresh` (LMAPJE-P1) and `remember_order`.
