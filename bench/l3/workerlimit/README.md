# LMAP-OM worker limit and account verdicts

The pure decision ladders of Lair commit `ea9c703a` are ported to hand-written Rust and to Pruv with the same functions in
the same order. A Node judge strips the types from the exact TypeScript source (`stripTypeScriptTypes`), runs it in a VM
and compares it with an independent spec written from the comments of the Rust port.

## Ported scope

| Lair file | Lines | Port |
|---|---:|---|
| `src/backend/worker-limit.ts` | 10-18 | `worker_limit_reason` |
| `src/backend/worker-limit.ts` | 24-39 (credits compare at 30) | `credits_changed`, `limit_event_verdict` |
| `src/backend/worker-limit.ts` | 45-52 | `worker_limit_state_verdict` |
| `src/backend/delegation/worker-account.ts` | 23-42 | `resolve_account_verdict` |

## Host scope

- The `EngineFailure` / `WorkerTimeoutError` class checks, the plain Error vs AbortError split, the Codex structured
  classification and the Claude / Grok error-text classifiers stay in the host. The judge's classifier stubs read
  `text_usage` and `text_overloaded`.
- `limitBlocksPicked`, `limitBlocksNoCredits`, `hasLiveLimitEvidence`, `mergeLimits` and `withoutRequestOnlyWindows` are host
  functions; the judge uses flags or small object stubs. Window arithmetic is covered by `bench/l3/limitmerge`.
- `AccountReadiness`, engine and turn account lookups, the real `refOf` and its exception, `ENGINE_LABELS`,
  `workerLimitedText`, `message` and user-visible text are host scope. The account judge reads outcomes from the error text and
  from the turn id passed to `refOf`. The `refOf` exception has no independent verdict code.
- The credits balance compare walks the two balance strings byte by byte (Pruv has no `str ==`); the other functions are
  plain `i64` / `bool` ladders.

## Input codes

| Input | Code |
|---|---|
| engine | 0 Codex, 1 Grok, 2 other (Claude classifiers) |
| error kind | 0 EngineFailure, 1 non-Error value / AbortError / WorkerTimeoutError, 2 any other Error |
| structured failure | 0 other, 1 usage-limit, 2 retry-later |
| limit state / previous state | 0 ready, 1 usage-limit, 2 other |
| limit event status | 0 none, 1 allowed, 2 allowed_warning, 3 rejected |
| account readiness | 0 other, 1 login-required, 2 missing or unsupported-version |
| flags, balance | flags are 0/1. Balance strings are empty, `0`, `12.5`, `-1`; field presence is a separate flag |

## Result codes

| Port | Codes |
|---|---|
| `worker_limit_reason` (R) | 0 none, 1 usage limit, 2 overloaded |
| `credits_changed` (C) | 0 keep the current object, 1 replace with the event credits object |
| `limit_event_verdict` (E) | 0 keep current result, 1 rejected without reset time, 2 rejected with reset time, 3 released then ready, 4 released with state kept |
| `worker_limit_state_verdict` (W) | 0 undefined, 1 usage-limit without windows merged, 2 usage-limit with the error windows merged |
| `resolve_account_verdict` (A) | 0 default account, 1 login removed, 2 no such account or engine mismatch, 3 account blocked, 4 login required, 5 limit blocked, 6 engine unusable, 7 plain ref, 8 ref pinned by the main turn |

## Running

Node 22.13 or newer and Python 3. By default the judge reads the pinned commit from the local Lair repository with
`git show`; `--lair-copy DIR` reads the relative paths of the table above under `DIR`.

```sh
mkdir -p work
node judge.mjs --generate work/cases.json 1 320
node judge.mjs work/cases.json work/cases.txt
node judge.mjs --lair-copy /path/to/lair-copy work/cases.json
```

Seeded account samples are added to every valid combination of codes and flags. A `-` in a case row is the empty balance.
The judge prints `ts<TAB>spec<TAB>-` per row; the Rust harness prints `hand<TAB>pruv`.

Compilation comparison and performance run on the Linux PC through the shared driver. The runner checks function names and
order and writes to `work/`. Cases are compared on rs/rust and rs/llvm; mutants are caught on rs/rust by verifier rejection or
a case mismatch.

```sh
python3 run.py --only cases --lair-copy /path/to/lair-copy
python3 run.py --only mutants --lair-copy /path/to/lair-copy
python3 run.py --only perf --rounds 11 --cells S,M,L
```

| Cell | Measures |
|---|---|
| S | repeated `resolve_account_verdict` on a fixed account, LMAPJE-P1 family smoke |
| M | sum of `resolve_account_verdict` over 100,000 seeded states |
| L | repeated `worker_limit_reason` on a fixed error, LMAPJE-P1 family smoke |

Each cell checks that both implementations return the same sum and reports the median and allocations per round.

## Results

- Cases: 5172 on rs/rust and rs/llvm (R 216, C 4096, E 48, W 108, A 704), 0 mismatches. The judge also compared TS == spec
  on all 5172.
- Mutants: 13 killed, 0 survived, all by verifier rejection.
- Function structure: 5 Pruv and 5 hand functions, same names in the same order.
- Performance (smoke, PC Linux, 11 rounds, pruv/hand, allocations 0/0):

| Backend | S | M | L |
|---|---:|---:|---:|
| rs/rust | 1.001 | 1.026 | 1.000 |
| rs/llvm | 1.153 | 0.988 | 1.111 |
