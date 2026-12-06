# closedtab

LMAP-OT. `hand/closedtab.rs` and `root.pruv` implement the pure parts of `src/desktop/browser/closed-tabs.ts` at Lair
commit `ebf521df` (75 lines, judged lines 9-75): the closed-log order / eviction rule (`closed.note`, lines 25-27, limit
`CLOSED_LIMIT` line 10), the record's session source (line 26), `unusableTabText` (lines 40-47), `tabUsable` (lines 51-52)
and `tabDenied` (lines 67-74).

Host code stays in Lair: the `Map<string, ClosedTab>`, tab-id Strings, `Date.now`, the `engineText` / `RT` texts, `isFileUrl`,
`isWebUrl`, `callAllows`, `fileInside` and the `getURL()` / `suspended` choice (the host passes the resulting kind).

Encoding: `note_plan(pos, len)` gets the id's position in the oldest-first log (-1 absent) and returns 0 append / 1 replace
the old record then append / 2 append then evict the oldest. Reason codes tidy 1, room 2, user 3, agent 4, other 5;
`unusable_code` returns 0 (generic text) or the reason 1..4. `tab_denied` returns 0 allowed / 1 unusable / 2 outside address;
op codes other 0, close 1, handoff-start 2, handoff-end 3, navigate 4; current kind other 0, web 1, file 2. No Vec<String>
entry (LMAPIZ-P1 / LMAPLD-P1) and no text results (LMAPIW-P1).

`judge.mjs` runs the exact source lines (stand-ins for the imports, asserted by line number and hash) through fake deps; the
harness simulates the host log with a `Vec<i64>` and compares the set of tab numbers still remembered. Run
`python3 bench/l3/closedtab/run.py` from the repository root; `--lair-copy DIR` (a folder holding
`src/desktop/browser/closed-tabs.ts` at the pinned commit) replaces `git show`. `--only cases|mutants|perf`, `--random`,
`--seed`, `--rounds`.
