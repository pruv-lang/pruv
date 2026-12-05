# Project filter decisions

This bench ports the decision kernels of Lair `src/logic/project-view.ts` at commit `2572645e`. The hand-written Rust and Pruv share loop order, branches, borrowed inputs, owned map keys, and allocation sites. `harness.rs` feeds both lanes, `judge.mjs` executes the pinned TypeScript, and `run.py` drives verification, differential cases, mutations, and smoke timing.

| Pruv function | Arguments and result |
| --- | --- |
| `stats` | Session ID and home ID columns, temporary/busy/unread/failed flags, updated time and validity, attention session ID and result flag, project ID and created time and validity. Returns a flat `Vec<i64>` of rows of 7 in insertion order: `[key_ref, count, attention, running, unread, failed, last_active]`. |
| `group_code` | `(has_group: bool, known: bool) -> i64`, where 1 selects the supplied group and 0 selects `none`. |
| `rule_empty` | `(n_states: i64, activity: i64, n_groups: i64) -> bool`. |
| `kept_groups` | `(rule_groups: Vec<String>, group_ids: HashMap<String, bool>) -> Vec<i64>`. The host passes the group ID set as the map's keys (values are ignored). Returns original indices in order, including duplicates. |
| `since` | `(activity: i64, now: i64, day_start: i64) -> i64`. |
| `group_listed` | `(rule_groups: Vec<String>, project_group: str, has_group: bool, known: bool) -> bool`. |
| `matches` | State codes `[i64]`, stat-presence flag, four state counts, activity code, last-active time, current time, day start, rule-group count, group-hit flag. Returns `bool`. |

## Host contract and known differences

The host handles `viewClock`, `Date.parse`, `homeOf`, the busy-status expression, and object assembly. It passes a validity bit for parsed timestamps, and it supplies `has_group = false` for missing or empty group IDs. `none` is reserved. The host carries the original states/activity through `effectiveRule` and takes group IDs at the returned kept indices.

State codes are 0 attention, 1 running, 2 unread, 3 failed. Activity codes are 0 absent, 1 today, 2 seven days, and 3 thirty days. The time entries require sufficient i64 headroom for the relevant subtraction. Reference inputs use safe JS integers and UTF-8 strings.

For stats, `key_ref` names the first source of the row's project ID: `i < len(session_ids)` means `home_ids[i]`, otherwise it is `project_ids[key_ref - len(session_ids)]`. No key text is copied into the result. The key order is first non-temporary home appearance followed by unseen project IDs. Attention follows the last non-temporary session occurrence, and the empty ID occupies a normal slot. Session max timestamps start at zero. A project with no sessions takes its parsed creation time, including negative values, or zero on parse failure. Counts stop at 1,000,000,000 and the entry requires each of the three lists to be shorter than that.

- **KD-1**. Misaligned input columns produce an empty result. Lair accepts structured objects and has no corresponding malformed-column input. The judge defines the separate guard result.
- **KD-2**. `since(0, now, day_start)` returns zero. Lair only computes a cutoff for a present activity. The judge checks zero separately and recovers the exact threshold for present activity by querying the original predicate.

## Results (PC Linux)

- Cases: 7,121 fixtures, hand and Pruv, rs/rust and rs/llvm, 0 unexplained differences (KD-1 10, KD-2 248).
- Mutants: 6/6 killed on both back ends (5 by proof, `count_results` by the judge).

Perf smoke, PC Linux, smoke only, owed to REMEAS-n (Pruv / hand medians; two runs on 2026-12-05):

| back end | cell | run 1 | run 2 |
| --- | --- | --- | --- |
| rs/rust | `stats` (100,000 sessions, 1,000 projects) | 1.07 | 1.01 |
| rs/rust | `kept_groups` (2,048 rule groups) | 0.80 | 0.81 |
| rs/rust | `matches` (1,000,000 calls) | 1.34 | 0.89 |
| rs/llvm | `stats` | 1.83 | 1.83 |
| rs/llvm | `kept_groups` | 1.63 | 1.67 |
| rs/llvm | `matches` | 0.99 | 1.04 |

- rs/llvm `kept_groups`: the root entry builds a borrowed native table over the host map on every call (LG16-L2 / LG-MAP-L3, `host_map_param`), 1,024 entries here; the hand version probes the caller's prebuilt `std::HashMap`. Read from the compiler source, not timed in isolation.
- rs/llvm `stats`: native string-keyed tables and owned keys against `std::HashMap` (LMAPFU-P1 / LGMAPL2-M1), plus the entry's views over the `Vec<String>` columns. The split between these was not isolated.

## Running

```sh
for f in src/logic/project-view.ts src/shared/requests/project-groups.ts src/shared/attention.ts; do
  mkdir -p "bench/l3/projfilter/lair-copy/$(dirname "$f")"
  git -C /Users/spica4345/Projects/lair show "2572645e:$f" > "bench/l3/projfilter/lair-copy/$f"
done
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/projfilter/run.py --lair-copy bench/l3/projfilter/lair-copy'
rm -rf bench/l3/projfilter/lair-copy
```

For a local run use `python3 bench/l3/projfilter/run.py`. By default the runner extracts the three pinned files into its temporary work directory unless a local `lair-copy/` exists. The judge checks the digest of each source line, strips type imports, substitutes the pinned group constant, and runs Lair in Node 26 without Electron.

`--only cases|mutants|perf` selects a phase. The mutant phase checks the baseline before counting proof rejections or oracle mismatches as kills. The perf inputs are 100,000 sessions across 1,000 projects, 2,048 rule-group IDs, and 1,000,000 calls to `matches`. Paired cells alternate lane order. Timings are smoke only, owed to REMEAS-n.

## Gap rows

- **LMAPAM-P1 / LGRECOUT-L1**. Inputs are per-field columns and the stats rows are one flat `Vec<i64>`, so no record with strings crosses the host boundary.
- **`Vec<i64>` is not indexable**. `rows[k]` on a `Vec<i64>` is rejected with `type/not_array`, so stats accumulates in local `[i64]` columns of capacity sessions + projects and copies the used prefix into the result. The hand version does the same.
- **LMAPFA-G1 / LMAPEZ-C1 / LGCF-L1/L2**. Elements pass directly to callees, with matching Rust helpers. Parallel lengths are checked in the body and there are no runtime text preconditions.
- **LMAPDO-G1 / LMAPFU-P1 / LGMAPL2-M1**. Map writes own their String keys and the native table has a separate header. Lookups use the available borrowed text form.
- **LMAPFM-P1**. `kept_groups` reserves its index vector in each implementation; the stats result grows by push in each.
- **LMAPDT-G1/G2**. Stats contracts pin the empty-result boundaries (mismatch; no projects and only temporary sessions), bound the result length, and pin all seven values of the one-project, no-session row. General map ordering and aggregate values are checked by fixtures. The kept-index contract proves valid ordered indices, membership of returned indices, and retention of a qualifying final index. The general completeness invariant hit a solver limit.
- **L-LG13** (worked around). The first shape returned key text and filled `inout [i64]` columns; rs/llvm rejects borrowed `Vec<String>` columns next to `inout` arrays. The flat result avoids the mix.
- **LG1-2** (worked around). A root entry cannot take `HashSet<String>` (`type/entry_signature`), so the group ID set crosses as `HashMap<String, bool>` keys.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | stats n=100000 | 0.988 (0.975-0.998) | at or under hand |
| rs/rust | kept_groups n=2048 | 0.762 (0.747-0.806) | at or under hand |
| rs/rust | matches n=1000000 | 0.991 (0.950-1.000) | at or under hand |
| rs/llvm | stats n=100000 | 1.456 (1.358-1.477) | over hand in every run |
| rs/llvm | kept_groups n=2048 | 1.680 (1.471-1.748) | over hand in every run |
| rs/llvm | matches n=1000000 | 0.987 (0.884-0.999) | at or under hand |
