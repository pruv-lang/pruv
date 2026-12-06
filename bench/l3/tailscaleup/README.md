# Tailscale up ladder and reason text (LMAP-NL)

Pure decisions from Lair commit `d0be5789`, file `src/remote/tailscale-up.ts` (identical to `417befa1`). The Node oracle runs the exact pinned source lines (SHA-256 asserted line by line: 23-27, 32-38, 63-65, 67, 76, 149-185) and drives the real `work()` with scripted host fakes (binary, `backendState` reads, tray launch, `runUp` results, `closing` flips). Pass a directory holding that one file at `src/remote/tailscale-up.ts` as `--lair-copy` (untracked; the PC has no Lair checkout).

| Entry | Lair lines | Result |
|---|---|---|
| `reason_text(text)` | `reason` 63-65 | every `https?://\S+` run becomes `[url]` (case-insensitive scheme, needs one non-space char after `://`), trim, then at most 200 UTF-16 units |
| `failed_reason(err, out)` | 184 | `reason(err \|\| out)`: a whitespace-only `err` still wins over `out`; an empty result means the host writes `exit <code>` |
| `denied_hint(win32)` | `deniedHint` 67 | 0 none (Windows), 1 `sudo tailscale up` |
| `up_text_class(err, out)` | 176-177 | 0 none, 1 needs-app, 2 denied, tested on `err + "\n" + out` without building it |
| `retry_up(launched, login, timed_out, closing)` | 167 | the retry rule |
| `pre_verdict(missing, running, closing)` | 151-160 | 0 run, 1 missing, 2 running, 3 error (closing) |
| `retry_verdict(running, closing)` | 170-171 | 0 run again, 1 running, 2 error (closing) |
| `final_verdict(login, text_class, state_code, timed_out)` | 174-184 | 0 login, 1 needs-app, 2 denied, 3 running, 4 machine-auth, 5 timeout, 6 error with reason |

Host: child processes, timers, `tailscaleBinary`, `backendState`, `launchTrayApp`, `stopChild`, module state and all `t(...)` texts. The flow between the stage verdicts (when to read the state, when to start a child) stays in the host; each stage is judged against the real `work()` (rows P, Q, T, V).

Known differences (KD): whitespace is the ASCII set (tab..CR, space), not the full JS set (KD row; the judge never generates other whitespace). UTF-16 units are counted from UTF-8 (4-byte chars = 2 units) and a cut never splits a code point (KD-2; the judge drops a trailing lone high surrogate from the TS result). `[url]` can be cut mid-text by the 200-unit slice (`[`, `[u`, `[ur`, `[url`), as in TS. The `profiles access denied` / `checkprefs access denied` alternatives are subsumed by `access denied`; they are kept for fidelity. Trim is applied before the url replace in the port; this is equal because a url never ends in whitespace.

## Run
```sh
python3 bench/l3/tailscaleup/run.py --lair-copy bench/l3/tailscaleup/.lair-copy [--perf --rounds 3]
```
Seed 2026 gives 6,106 rows (R 2,023, F 2,008, X 2,009, H 2, T 16, P 8, Q 4, V 36). All rows match on hand and Pruv, rs/rust and rs/llvm (home PC Linux), 10/10 runtime mutants killed.
