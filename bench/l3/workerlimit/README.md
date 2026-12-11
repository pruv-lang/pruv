# workerlimit (LMAP-OM, LMAP-AEP)

The TypeScript judge executes SHA-256-checked source fragments from Lair `fc7754176` with pinned wire templates.

| Lair source | Lines | Hand Rust and Pruv |
|---|---:|---|
| `src/backend/worker-limit.ts` | 10–18 | `worker_limit_reason` |
| `src/backend/worker-limit.ts` | 22–26 | `workerUnavailable` produces the wire error consumed by the account judge |
| `src/backend/worker-limit.ts` | 29–43 | `credits_changed`, `limit_event_verdict` |
| `src/backend/worker-limit.ts` | 49–56 | `worker_limit_state_verdict` |
| `src/backend/delegation/worker-account.ts` | 24–48 | `resolve_account_verdict` |

The account decision receives the requested ID and engine, optional readiness, engine status, and the host's
credit classifier answers. It selects the message and owns the chosen wire arguments or success identity.
The host renders the English error, provides localized detail, and retains the opaque credential handle.
The differential compares the outcome, exact English text, wire key and arguments, account ID and name,
reference identity, and the complete list of `refOf` arguments. A thrown lookup returns plain error text.

The judge executes the actual limit classifiers and English renderer. Error text classification for existing
Claude and Grok controls, engine object lookups, and filesystem or credential access are fixture boundaries.
Existing structured failure precedence, credits identity, limit-event and Grok window controls are retained.

## Run

Use Node 22.13 or newer, Python 3 and the release compiler. The external copy must provide the paths in
`judge.mjs` under their original `src/` paths. With no copy, the judge reads the pinned Git blobs locally.

```sh
python3 run.py --lair-copy /path/to/lair-copy
python3 run.py --only cases --lair-copy /path/to/lair-copy
python3 run.py --only mutants --lair-copy /path/to/lair-copy
python3 run.py --only perf --lair-copy /path/to/lair-copy --rounds 11 --cells S,M,L
```

Cases use all inherited controls and 20,000 additional seeded account cases by default. Cases run on
rs/rust and rs/llvm. Inherited mutants run on rs/rust and account metadata and call mutants run on both.

Performance cells use a fixed pinned account (S), the full account case mix (M), and a fixed worker-limit
text classification (L), with at least five alternating rounds. The runner checks checksums and reports
median time and allocations per call, additional peak heap, and process max RSS.
