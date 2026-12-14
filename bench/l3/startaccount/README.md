# Start accounts

Pure shadow of Lair `src/backend/start-account.ts` at
`ff223ee4fb69f08cdcf6bf298693d1c75b23b4b7`. A request sees the cached engine login first
and then distinct additional accounts in enumeration order. It can select an account, explain a
switch or a block, request a background refresh, or report no available target. This code never
reads real logins, schedules a refresh or initiates a turn.

## Run

Use Python 3, Node with `stripTypeScriptTypes` (tested on 26), git, tar, patch, rustc, clang 22,
and a release pruvc. From the repository root run

```sh
python3 bench/l3/startaccount/run.py --smoke
```

Set `LAIR_REPO` (default `~/Projects/lair`), `PRUVC` (default `pruvc-rs/target/release/pruvc`)
and `CLANG` as needed. Drop `--smoke` to skip timing. The runner stages files in ignored
`work/`, uses normal verification and emits Rust and LLVM together. It checks SHA-256 per
case against the archived TS. Each lane must return **3,768** lines with aggregate SHA-256
`ef478d50db0c77aabad5673d3ac1a3a53387d44ead8f4ab4b524936aed69ab41`.

## Boundaries

* `generator.mjs` builds populated engine, account, model, limit, credit, choice and session
  projections, legacy records with missing fields, absent readiness, all seven states, all ten
  engines, both subjects and languages, invalid dates, threshold neighbors, test limits,
  execution/recovery/participant exclusions, and long, empty and multilingual text.
* `oracle.mjs` evaluates the archived decision functions and their pure dependencies. It
  isolates the test-limit environment and clock, checks queued refresh arguments after
  a microtask, catches the real WireError and renders the appropriate wire dictionary.
  Only the engine dictionary is needed. No live application is imported.
* `harness.rs` decodes the test wire into typed inputs and serializes results. Each case
  includes candidate flags and window count, refresh intent, preferred identity, ordinary
  and available starts, send, send-start, recovery, receipt, chaining, login guard and text.
  It preserves absent versus empty ids. Suppressed sends carry neither account nor choice.
  The receipt hash projection returns only the account field. All other session fields pass
  through unchanged. The login guard returns a boolean alongside its structured refusal.
* `root.pruv` and `hand.rs` own decisions, label selection, ISO parsing/printing and messages.
  Request time is nonnegative epoch milliseconds. Cached timestamps follow the shared
  `../lib/isotime.pruv` UTC/date/offset grammar (years 0000–9999). Unknown or invalid
  timestamps have no value. This excludes V8's non-ISO legacy date heuristics. Percentages
  are finite f64 values in 0–100, minutes are integral, reset results must fit the ISO range.
  Absent readiness has no metadata. A session without an engine defaults to Codex.
  The hook input is off, full, or full with credits. The output refresh flag targets the
  original engine and preferred account even when the available filter discarded that account.
* `picker.patch` applies only to staged copies of the existing `../startpick` Pruv and
  hand Rust. It adds the detailed states and resolved-model lookup, checks the localized
  default-name key and empty effort/speed, uses native f64 and JS room rounding, and folds
  non-ASCII names with Unicode lowercasing. The older picker uses an optional-vector
  presence bit and an availability wrapper. No trusted product functions are used.

## Shape and compiler probes

The picker still needs the separate model/effort/speed presence fields where hand Rust
has nested optional vectors. This affects the selection path. Only receipt and wire functions
are timed, ten alternating pairs per backend, 160,000 calls per group per sample. The
measurements include generated entry checks and exclude the test wire. They are local smoke
measurements. No end-to-end performance claim follows from them.

The following standalone probes are outside the product build. The second demonstrates
the LLVM issue when the sibling account is moved after matching the switch. Both actual
implementations move it first.

```sh
cd bench/l3/startaccount
"$PRUVC" gaps/models.pruv --emit rs -o work/models.rs
"$PRUVC" gaps/partial.pruv --emit ll -o work/partial.ll
"$CLANG" -c work/partial.ll -o work/partial.o
```

Expected diagnostics on the tested compiler are `type/foreign_owned_type` for the nested
optional vectors and a clang value-versus-pointer type error at the Switched load.
