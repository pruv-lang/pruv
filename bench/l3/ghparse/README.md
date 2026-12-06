# LMAP-QM · ghparse

Pure parts of Lair `src/backend/github.ts` at commit `5f14b25b`: gh failure classification, remote URL parsing, host login
decision, check bucketing and summarizing.

## Step 0: redesign list

- Regex alternation over the whole text -> one ordered ASCII byte scan per pattern group.
- ISO time regex capture -> required prefix plus optional zone, returned as a byte range.
- Remote URL regexes, trim, split, replace -> a byte state machine and three ranges.
- UTF-16 indexes -> UTF-8 byte offsets (the SCP host-length test keeps the JS rule).
- Failure reason strings and i18n objects -> codes plus the time range; the host builds the text.
- Auth host lookup and token regex -> a presence flag and fixed string compares.
- String tags and `toUpperCase` -> codes and ASCII-fold compares.
- `unknown` fields and the `required` callback -> the host reads the strings, picks name / url by the kind code, calls the callback.
- `undefined` and the bucket object -> a `known` flag and six counters.
- Processes, caches, timers -> stay on the host.

## Source and entries

The Node judge compares the function bodies below plus helper lines 30 (`reasonText`), 33 (`withI18n`), 252 (`ENV_TOKEN`),
389 (`COUNT_KEYS`) and 420 (`text`) line by line with the pinned source, then runs them through `stripTypeScriptTypes`.

The table shows the hand Rust interface. Pruv uses the same enums, optional results and records, with the shared ABI
adaptations in the GAP LIST.

| Lair lines | Entry | Result |
| --- | --- | --- |
| 143-155 `classify` | `classify(text)`, `rate_limit_at(text)` | `FailureKind` and `Option<Span>` for the first ISO-shaped text |
| 255-261 `hostLogin` | `host_login(present, state, source)` | `LoginState` |
| 269-281 `parseRemoteUrl` | `parse_remote_url(raw)` | `Option<Remote>` with host, owner and repo spans |
| 335-340 `failureStatus` | `failure_status(kind: FailureKind)` | `FailureStatus` |
| 391-408 `checkBucket` | `check_bucket(kind: CheckKind, status, conclusion, state)` | `Bucket` |
| 411-418 `summarizeChecks` | `summarize_checks(buckets: Option<&[Bucket]>)` | `Summary` with a `SummaryKind` and six counters |
| 423-448 `interpretCheck` | `interpret_kind(object, type_name)`, `action_ids(url)`, `check_bucket(...)` | `Option<CheckKind>`, `Option<ActionIds>` with a run span and an optional job span, and `Bucket` |

Spans use inclusive starts and exclusive ends. The harness writes `(0, 0)` for an absent span in the judge protocol.
The host lower-cases the returned remote host slice
(JS `toLowerCase`). The kind selects CheckRun `name` / `detailsUrl` or StatusContext `context` / `targetUrl`. Status strings,
workflow, start / end times and headOid pass through unchanged; the `required` callback is called with the chosen name.
Processes, files, caches, timers and reason text stay on the host.

| Type | Variants in judge protocol order |
| --- | --- |
| `FailureKind` 0–5 | `Missing`, `Old`, `NoAccess`, `LoggedOut`, `RateLimit`, `Other` |
| `FailureStatus` 0–3 | `NoAccess`, `LoggedOut`, `GhMissing`, `Error` |
| `LoginState` 0–4 | `NoEntry`, `Success`, `EnvToken`, `BadState`, `UnspecifiedBadState` |
| `Option<CheckKind>` 0–2 | `None`, `Some(CheckRun)`, `Some(StatusContext)` |
| `Bucket` 0–5 | `Pass`, `Fail`, `Pending`, `Cancel`, `Skip`, `Unknown` |
| `SummaryKind` 0–6 | `Unknown`, `NoChecks`, `Fail`, `Pending`, `Cancel`, `Pass`, `SkipOnly` |

A failed check lookup gives all counters 0 and summary `Unknown`. A successful lookup with an empty list gives
`NoChecks`. Nonempty lists follow fail > pending > cancel > unknown > pass > skip-only. The harness maps an unrecognized
failure kind code to `Other` and an unrecognized bucket code to `Unknown`. The counters retain their `i64` type.

### Remote URL and known differences

- **Intent.** HTTP/HTTPS and SSH schemes are case-insensitive. Optional userinfo and a numeric port are accepted; HTTP/HTTPS
  keep the port inside the host range, SSH drops it. SCP is `[user@]host:owner/repo` and needs a host of at least two UTF-16 units.
- **Kept source behaviour.** All trailing slashes are stripped, then one trailing `.git` (any case). Two non-empty components
  must remain. Query / fragment characters in HTTP/SSH paths can stay in the path; host grammar is not WHATWG.
- **Chosen difference.** Check status keywords fold case in ASCII only. Two explicit judge exceptions pin JS `ſuccess` /
  `Faılure` matching against this contract. The ECMAScript whitespace set of the remote URL and the UTF-16 host length of SCP are kept.
- **Input representation.** Strings are valid UTF-8; lone UTF-16 surrogates of JS are outside the benchmark input range. Hand
  Rust walks bytes as `u8` and positions as `usize`, never widened to `i64`.

## Run

Needs Node 22.13+, Rust, the Pruv compiler and LLVM link tools. `--lair-copy` takes a directory holding
`src/backend/github.ts`; without it the file at `5f14b25b` is read from the default Lair checkout. `PRUVC_RS` sets the compiler.
rs/llvm is linked through `llvm_lto.bench_link_args`.

```sh
python3 bench/l3/ghparse/run.py --only cases --lair-copy /path/to/lair-copy --seed 1 --random 500
python3 bench/l3/ghparse/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/ghparse/run.py --only perf --rounds 5
```

Boundary and seeded random cases cover error-text precedence, ISO suffixes, URL auth / port / whitespace / path, login
tokens, status and conclusion, all 64 bucket combinations, check fields and Actions ids. Mutants: `unknown flag` keyword typo,
keeping an upper-case `.GIT` suffix, and pending before fail.

## GAP LIST and smoke

| Pruv entry | Blocked shape and compiler diagnostic | Shared ABI |
| --- | --- | --- |
| `rate_limit_at`, `parse_remote_url`, `action_ids` | rs/llvm rejects the `usize` fields of the optional result payloads with `codegen/small_int_unsupported`: “unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads await P11” | Keep the optional records and use `i64` for their bounded byte offsets. The harness converts them to `usize`. |
| `summarize_checks` | Both backends reject `[Bucket]` with `type/type_argument`: “crate::Bucket cannot be an array element”. A `Vec<Bucket>` receives `type/entry_signature`: “host entry crate::summarize_checks cannot have the type Vec<crate::Bucket> in parameter buckets”. | Keep `[i64]` bucket codes at the Pruv entry. The harness translates from `Bucket`. |
| `summarize_checks` | An `Option<[i64]>` parameter also receives `type/entry_signature`: “host entry crate::summarize_checks cannot have the type Option<[i64]> in parameter buckets: it holds an Option with an owned String, array or Vec payload”. | Pass lookup availability as a boolean alongside the bucket slice. |

| Cell | Size | Status |
| --- | --- | --- |
| `classify_L` | 1 MiB gh error text | LMAPHS-G1 byte loop; smoke only |
| `remote_M` | SSH remote with auth, port, suffix | byte walk (LMAPJV-P1 family); smoke only |
| `summary_L` | 100,000 buckets | smoke only |
| `bucket_tiny`, `login_tiny` | tiny fixed input per call | rs/llvm cross-object call, LMAPJE-P1 / LMAPJP-P1; smoke only |

All five cells are off the perf gate. Perf mode prints time per call, allocation count and peak heap above the inputs; on
rs/llvm it also prints max RSS from a separate process per cell and implementation.
