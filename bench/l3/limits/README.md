# Engine limit windows and live evidence

Shadow of Lair `08769f2b7`, covering `src/backend/limits.ts` and
`src/logic/limit-now.ts`. No services, accounts or real logs are used.

## Reproduce

Use a full Pruv checkout. The harness uses sibling fixtures, the shared ISO library and the compiler runtime. From the repository root, with Python 3.9+, Node with stripTypeScriptTypes
(tested on 26), git, tar, rustc, LLVM 22 clang and release pruvc:

```sh
python3 bench/l3/limits/run.py --smoke
```

Set LAIR_REPO (default ~/Projects/lair), PRUVC (default
pruvc-rs/target/release/pruvc) or CLANG to override paths. Omit --smoke for
the differential test alone. The runner extracts only the pinned TS sources
by git archive to a temporary directory. Node executes both modules with
TZ=UTC and their original wire constructors. No translations are needed.
The same explicit millisecond clock drives all four lanes. The runner stages
root.pruv, the test-only judge.pruv, pruv.json and the shared lib/isotime.pruv
in ignored work/. Normal verification runs once with --emit rs --also-llvm.
Rust uses the matching isotime/hand/isotime.rs. The shared EngineInfo fixture
comes from startaccount/generator.mjs.

The expected 3,731 rows have aggregate SHA-256
`3873cf98a93d4b5d3b4bb58a34f5650d2ea29fca7a77863ae8645147b8b28d7d`.
The runner pins the oracle, checks each row's SHA-256 against hand Rust,
generated Rust and LLVM, then prints each aggregate.

| Rows | Tests on each row |
| --- | --- |
| T 542 | Reset text, Claude usage, Grok free text and agy quota. Empty, long, Korean, split surrogate, CRLF, invalid, DST, two-day and calendar rollovers |
| E 283 | Claude event entries, Codex windows, balance and reset credits, Grok billing. Old, malformed and complete records, raw seconds and milliseconds, safe integer boundaries and error keys with messages |
| L 2,906 | Both merges, full query replacement, success filtering, evidence, next change, all credit policies and reset proximity. Includes duplicate incoming keys, scope folding, caps, absent snapshots, expiry equality and the inclusive 48-hour edge |

## Boundary and limits

* All business logic, including lexical checks, date conversion, clipping,
  label choice, error text and merge decisions, lives in root.pruv. There
  are no trusted product functions. The judge carries UTF-8 as hex, optional
  fields as tagged values and output doubles as exact binary64 bits. Raw numeric tokens preserve -0.
  Its raw JSON projection reads only fields of the expected primitive or
  container type. Wrong or missing fields become None or empty collections.
  Object entry order is preserved. The test protocol is private to the judge.
* Window and Limits carry every field. Wire arguments are opaque JSON
  preserved across merges. Info borrows the state, reset and limits projection.
  with_limit_evidence returns the state field. The TS judge checks deep equality
  on every other EngineInfo field. Window duration is integral as emitted by
  the producers. A missing duration is distinct from zero. The clock contract
  is 0 <= now < 10^14 milliseconds. Input strings and derived keys must fit
  the Pruv collection bound. The TS input and the host use valid Unicode.
* Time-zone data is an input like the clock. Supply rows ordered by effective
  instant, with the offset in minutes east of UTC and an initial row per zone.
  Empty zone means UTC. Unknown names fail. Fixtures cover UTC aliases,
  Seoul, Kolkata and both 2026 New York transitions. These fixtures are not
  a complete timezone database. The parser chooses the zone, resolves the
  wall time in up to three steps and handles next day or next year itself.
* Date.parse coverage is the engine ISO grammar, with additional short
  numeric forms, year-month, omitted seconds, optional fractions, local UTC,
  lowercase t/z and compact offsets. When a four-digit input rolls across a year boundary, formatting also
  handles -000001 and +010000 by shifting one Gregorian cycle.
  Arbitrary V8 legacy dates (e.g. English RFC dates or slash-separated
  dates), expanded year inputs and fractional stored minutes are outside this
  comparison. No host Date.parse result is passed to either implementation.

## Structure

Source comparison by function. A zero covers the value shape, ownership,
loops and allocation sites, excluding generated ABI code. Signed byte
indices in proof expressions versus Rust usize are noted as I where exposed
in the helper type. Inline operations are named by their Pruv functions.
The implementation retains typed borrowed vectors for G2–G4, with a
different parameter type from a Rust slice. No such function is timed.

| Function(s) | Shape | Diff |
| --- | --- | --- |
| iso_text, parsed_date, epoch | Borrowed ISO or scalar/optional number, one owned ISO on success | 0 |
| safe_count, lower, white, clock_hour | Scalar checks and arithmetic, no allocation | 0 |
| decimal, prefix, same_ascii, named | Borrowed text, digit or ASCII scan, no allocation | 0 |
| codex_credits | Borrow snapshot, trim and validate, one optional balance copy | 0 |
| codex_reset_credits | Borrow snapshot, single minimum scan, optional timestamp | 0 |
| window, codex_window, event_window | Owned id and checked text, optional reset, one optional scope loop for events | 0 |
| codex_windows | Two optional pushes to one vector, one shared checked string | 0 |
| claude_event_windows | Read entries once with early cap, shared checked string, one vector | G2 |
| is_request_only, expiry, evidence_alive, instant | Borrow record or optional text, numeric or boolean, no allocation | 0 |
| has_request, has_live_limit_evidence | Borrow optional limits, short-circuit scan, no allocation | 0 |
| next_limit_change_at | Borrow Info, optional minimum in one scan, no allocation | 0 |
| is_limited_now | Evidence scan, optional reset, fallback scan with seen flag, no allocation | 0 |
| credits_available, limit_blocks_no_credits, limit_blocks_picked, limit_spends_credits, limit_spend_state, reset_is_near | Borrowed inputs, branches and predicate calls, scalar or enum | 0 |
| with_limit_evidence | Borrow Info and prior limits, short-circuit evidence calls, owned state | 0 |
| key | Clone id, append colon and optional Unicode lowercase copy | 0 |
| copy_text, copy_window | Rust clone operations on optional string and record | 0 |
| without_request_only_windows | Move optional Limits, compact survivors in order using swaps, drain the tail once. No allocation. Standalone take entry blocked | G1 |
| merge_limits | Borrow previous and incoming, incoming set, two capped scans, cloned rows and metadata | G3 |
| queried_limits_info | Full merge, replace credit fields, scan for request evidence, owned Query | G3 |
| skip, trim | Borrowed view, leading scan and trailing reverse scan. Pruv visits UTF-8 boundaries explicitly | 0 |
| left, tail, digits, number_len, column, clipped | Borrowed byte views or indices, scans for digits, tabs or UTF-16 length, only clipped allocates a copy | I |
| format_date | One ISO string, plus an expanded output buffer only on rollover outside 0000–9999 | 0 |
| grok_billing_windows, failure_text | Typed result, owned window with conditional labels or two owned error strings | 0 |
| quota_line, agy_quota_windows | Tab field scans and one clipped scope, optional ISO, capped line scan to owned vector or enum error | 0 |
| rolling, ratio, grok_limit_text_windows | Borrowed matches, one text scan for first of each, optional scalars, one resulting window or empty vector | 0 |
| offset, zoned_time | Read transition list, bounded offset correction, no allocation | G4 |
| month, after_comma, reset_body, all_models | Borrowed tokens, ASCII checks and month lookup, no allocation | 0 |
| date_part | Borrowed scans, returned date fields with byte end index | I |
| clock, year_at | Scalar clock and binary year search using shared civil day arithmetic, no allocation | 0 |
| reset_at, parse_reset_text | Borrow text and transitions, split zone, calendar arithmetic, optional owned ISO. reset_at is inline in Rust | G4 |
| claude_line, parse_claude_usage | Borrow lines and transitions, scope/reset clipping, shared checked string, capped output vector | G4 |
| unsigned, pair, zone_minutes, iso_parse | Borrowed decimal and time fields, scalar option results, shared ISO fast path, no allocation | 0 |

I denotes a signed byte index or length instead of usize, with explicit
bounds checks/proofs at subviews. G1–G4 are SHADOW-LIMITS-G1 through G4.
The judge consumes the synthetic Info after all borrowed reads and observes
the internal optional result together with the state in a test record. Minimal standalone diagnostics are in gaps/.
From this directory after a run:

```sh
for f in gaps/*.pruv; do "$PRUVC" "$f" --emit ll -o work/probe.ll; done
```

G1 (without) rejects the standalone owned optional parameter on both backends.
G2 (events), G3 (windows) and G4 (transition) reject the corresponding
nominal slices on both backends. Each repro contains the actual diagnostic.

## Smoke, loaded

Mac, ten alternating pairs per backend, 20,000 calls per sample. Fixture
decoding is outside timing. Generated entry checks and LLVM conversions
are included. Paired median Pruv / hand Rust:

| Function | Rust | LLVM |
| --- | ---: | ---: |
| is_limited_now | 0.768 | 3.981 |
| next_limit_change_at | 0.890 | 4.058 |
| reset_is_near | 0.846 | 0.909 |

Only the first two LLVM calls exceed 1.5x. Both go through view_Info and
view_Limits in the generated bindings, collecting a temporary vector of
window views per call. reset_is_near passes an optional text descriptor.
This is an observed extra allocation path, not an isolated cost measurement.
