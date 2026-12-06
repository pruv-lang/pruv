# ghevents (bundle LMAP-QL)

Port target: pure parts of Lair `src/backend/github-events.ts` at Lair commit 5f14b25b
(constants, needsOf, mergeNeeds, pollQuery, repoParts, writesAllowed, draftKey, matchEvents, mergeSeen).

## Status: PARTIAL
- `hand/ghevents.rs`: hand Rust for needs_code, merge_needs, poll_query, repo_parts, match_events, merge_seen. Compiles (`rustc --edition=2021 --crate-type lib -O`). NOT yet checked against the Lair TS by a judge.
- Not written yet: `root.pruv`, `harness.rs`, `judge.mjs`, `run.py`, `pruv.json`, perf smoke.

## Flat-array interface (host side)
PR and label rows come as i64 columns plus one joined text per field with cumulative `ends`; verdicts become i64 codes;
the host keeps pollRepo, permission lookups, timers, Date.now, logging and ISO strings.
Line numbers in the Lair file (constants 14-34, needsOf 35-39, mergeNeeds 41-43, pollQuery 64-73, repoParts 75-80,
writesAllowed 152, draftKey 224, matchEvents 237-360, mergeSeen 362-369) must be re-verified.

## Run
Not available until run.py exists.
