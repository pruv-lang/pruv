# LMAP-NE Codex login output and verdicts

The pure logic below is taken from Lair `417befa1:src/backend/codex-login.ts`.
`judge.mjs` checks the SHA-256 of each source line range, then runs the original
functions in Node. The error helpers at lines 30-31 are pinned the same way.

| Entry | Source lines | Input / output |
| --- | --- | --- |
| `scrub` | 34-37 | replaces the exact code, then ASCII `user_code=` values, then the auth URL, in that order |
| `redact` | 38 | after scrubbing, returns at most 300 UTF-16 units, cut at a character boundary |
| `policy_verdict` | 40-44 | allowed tag 0 unset, 1 false, 2 true; result 0 pass, 1 managed store blocked, 2 login blocked |
| `begin_attempt`, `attempt_current` | 47-57 | current number 0 means unregistered; increment and match within the JS safe-integer range |
| `logged_in` | 59-61 | 0 undefined, 1 null, 2 account present |
| `cleanup_error_kind` | 250-253 | 0 plain, 1 message contains marker, 2 blocked; blocked wins |
| `prioritize_account_error` | 239-248 | 0 keep original error, 1 blocked plain error, 2 blocked wire error |
| `server_note_code` | 306-319 | 0 confirmed, 1 failed, 2 unknown; the host picks text and key from the tag |
| `login_cancelled` | 260-262 | true if aborted or not the current attempt |

The attempt Map, real policy and cleanup state lookups, `CodexServer` and
JSON-RPC, the handshake, probes, file access, logout execution, AbortController,
and error object construction and translation are host scope. The marker branch
of the priority source returns the same error on both sides, so it is judged by
two flags; the oracle crosses both flags with marker presence.

## Cases and running

With the default seed 2026 there are 4,209 rows: 2,071 each for scrub and redact
(71 fixed, 2,000 generated), 6 policy, 4 attempt increment, 20 current attempt,
4 login, 16 cleanup classification, 8 error priority, 3 server note, 6 cancel.
Fixed strings cover codes inside long tokens and repeated codes, overlapping
codes, URL adjacency, empty code, mixed case, JS whitespace and look-alike
spaces, Korean, accented and non-BMP characters at the 300-unit boundary, and the
1 MiB input cap.

Needs Python 3, Node with `stripTypeScriptTypes`, pruvc, rustc and the LLVM link
tools; set `NODE`, `PRUVC_RS`, `PRUV_CLANG` as needed. The source copy lives at
`.lair-copy/src/backend/codex-login.ts` and is not tracked. Run from the
repository root.

```sh
python3 bench/l3/codexlogin/run.py --lair-copy bench/l3/codexlogin/.lair-copy
```

Result (PC Linux): rs/rust and rs/llvm, hand and Pruv, 4,209 cases each,
0 mismatches. 6/6 mutants killed on rs/rust (scrub-first-only,
case-sensitive-prefix, ascii-url-space-only, cap-off-by-one,
ignore-managed-store, ignore-stale-attempt); mutant builds use `--no-verify`.
`--perf` runs scrub L, redact M and policy_verdict tiny (smoke, PC Linux; max
1.404x Pruv/hand on rs/rust; smoke only, owed to REMEAS-n).
