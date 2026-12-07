# cfwizard (LMAP-SN)

## Redesign

- Replace the code-key object and own-property test with byte comparisons. Unknown and missing codes yield Failed. The host maps variants to i18n keys (LMAPIW-P1).
- Replace login and rename sets with enum membership comparisons.
- Pass sticky login, domain, and rename flags through BlockFlags.
- Return ordered StepDef records with enum IDs and completion flags. The host supplies labels.
- Normalize with one forward byte walk and one owned output string, stripping the scheme and cutting at the first delimiter before public-host validation.
- Trim ECMAScript whitespace using the acctname UTF-8 byte table. Use ASCII lowercasing (LMAPRB-P2).
- Flatten RemoteStatus and optional chains into host-supplied scalars and Option<CfState>.

## Sources and pieces

Lair 6e0d8b40 supplies src/renderer/remote-cloudflare.ts and
src/remote/cloudflare-route.ts. DOM, i18n, IPC, timers, async runners,
RemoteStatus reads, otherModeStep, and otherModeText stay with the host.
The host defaults absent via to Cloudflare and supplies a hostname from the
same snapshot as CfState.

hand/cfwizard.rs is the Rust reference. It walks bytes with u8 and usize
(LMAPHE-S1). root.pruv ports it function for function. Its DNS helpers come
from bench/l3/tunnelargs (Lair cloudflare-route.ts, main 657ef63e) and retain
their i64 byte helpers. pruv.json identifies the package. run.py orchestrates
both back ends, judge.mjs runs the pinned TypeScript with translation and
state stubs, lair-lines.json anchors the cuts, and harness.rs bridges the ABI.

## Entry shapes

- code_of(&str) -> CfCode, retry_kind(Option<CfCode>) -> RetryKind
- block_flags(BlockFlags, CfCode) -> BlockFlags
- route_saved(bool, bool, Vec<String>, &str) -> bool
- step_defs(Option<CfState>, Option<String>, Vec<String>, bool, bool, bool, Mode, bool) -> Vec<StepDef>
- other_mode(Option<Mode>, Mode) -> Option<Mode>
- normalize_host(&str) -> String, public_host(&str) -> bool
- token_inputs_ready(Option<Mode>, bool, bool, &str) -> bool
- checked_ok(Option<Check>) -> bool, check_settled(Check) -> bool
- create_fields_in_row(Mode, bool, bool, Option<Mode>, Stage) -> bool
- run_line(RunState, i64) -> RunLine

The pinned table contains 34 named errors followed by Failed. CfState
combines Option<Mode> with scalar fields. The hostname travels separately.
The sn3 and sn3c shapes combine an optional enum and an owned field in one
entry record and were rejected under LMAPSC-G1 / GAPFIX-7b. The scalar
record follows sn3b. Vec pushes preserve step order (MAIN-RI1). RunLine
carries an i64 ready count (sn4).
Hand Rust borrows the address slice and optional hostname for the read-only
entries. The generated bindings adapt the Pruv Vec and Option<String> inputs.

## Known differences

- LMAPRB-P2 uses ASCII lowercasing. JavaScript folds Kelvin sign to ASCII k,
  while the spec preserves it and hostname validation rejects it.
  Both lanes implement the full ECMAScript whitespace set.
- The spec cuts at the first slash, question mark, or hash. JavaScript's
  regex dot skips line terminators, so a suffix with an interior line break
  can yield an empty result in Lair. The judge marks these spec rows.
- Ready counts stay exact i64 at the ABI. The judge checks the exact payload
  and compares its JavaScript Number display against Lair, including rounding
  at i64::MAX.

## Running

With a built pruvc-rs compiler, Rust, Clang and Node with stripTypeScriptTypes:

```sh
python3 bench/l3/cfwizard/run.py cases
python3 bench/l3/cfwizard/run.py mutants
python3 bench/l3/cfwizard/run.py perf --rss
```

Set LAIR_REPO to the checkout containing the pinned commit, or pass
--lair-copy DIR with the pinned sources in repository layout or directly
in DIR. The runner uses a temporary work directory inside this benchmark.
The mutant runner counts a kill when the mutant emits a wrong result.
Three mutants omit the clauses that directly rule out their changes so
the judge can exercise those faults. Baseline proofs keep every clause.
Loaded smoke alternates hand and Pruv for seven rounds by default. GNU time
reports maximum RSS on Linux. The rs/llvm step_defs and route_saved cells
are off-gate because Vec inputs incur per-call length scans
(GAPFIX-5c / LMAPGC-P1). The final status block reports ratios.
