# aitargets (LMAP-DV, re-ported by LMAP-ZX)

The redaction and limit-staleness core of Lair's `ai_targets` tool, hand Rust first (`hand/aitargets.rs`), then Pruv
(`root.pruv`) with the same 43 fns and 5 types in the same order (`run.py` compares the signatures; 0 differences).

Source: Lair `dc75b4738` (read from `$LAIR_REPO`, default `~/Projects/lair`, read only). `run.py` asserts every judged
range by line number and sha256:

| piece | Lair | Pruv / hand |
|---|---|---|
| `LIMITS_STALE_MS`, `LIMITS_RETRY_MS` | `src/backend/ai-targets.ts` 13-16, with `LIMIT_STALE_MS` / `LIMIT_REFRESH_MS` from `src/logic/limit-now.ts` 3-4 | `limits_stale_ms`, `limits_retry_ms` |
| `NAME_MAX`, `LABEL_MAX`, `NOTE_MAX`, `REDACTED` | ai-targets.ts 171-246 | `name_max`, `label_max`, `note_max`, `redacted_mark`, `mail_mark` |
| `REQUEST_ONLY_WINDOW_IDS` | `src/logic/limit-now.ts` 10 | table fns `request_only_count`, `request_only_id` |
| `redactProviderKeys` | `src/backend/provider-accounts.ts` 15-16, 27, 171-186, 248-340 | copied unchanged from `bench/l3/keyredact` as of LMAP-ZP: `Run`, `redacted`, `push_span`, `index_of`, `failure_table`, `occurrence_runs`, `merge_run_lists`, `form_runs`, `runs_of`, `replace_runs`, `redact_provider_keys` |
| `safeText`, `safeId` | ai-targets.ts 171-246 | `safe_text`, `safe_id` (+ `mail_pass`, `path_pass`, `token_pass`, `blob_pass`, `cut_at`) |
| `windowStale` | ai-targets.ts 171-246 | `window_stale` |
| `limitsView` (verdict half: known, stale, checking, failed) | ai-targets.ts 171-246 | `limits_flags` -> `LimitsFlags` |
| `accountView` (model decision half) | ai-targets.ts 171-246 | `account_models(.., AccountKind, ..)` -> `ModelsView { inherit, with_speeds, source: ModelsSource }` |
| `shouldRefreshLimits` | ai-targets.ts 287-292 | `should_refresh_limits` |

Not ported: `runningDelegations`, `buildAiTargets`, `engineView`, `modelView`, `matcherView`, `delegationAccountsView`.

Shape notes. Keys are arguments (`keys`, `escaped`) instead of module sets. `max: Option<usize>`, `None` is
`max === undefined`. `limits_flags` takes each window's `window_stale` result (`stale_of: [bool]`), as `limitsView` maps
it first; the batch stamp is `Option<String>` (`Some("")` reads as absent). Positions and counts are `usize`, no `-1`
results; times stay `i64` (JS milliseconds, can be negative). The harness turns the two records into the judge's bit
numbers. `account_models` assumes a non-empty engine model list. Constants are fns
(LMAPAL-G2), literal prefixes are byte loops (LMAPCA-G1), window ids cannot be read in contracts (LMAPDK-C1).

## Host vs spec (judged by spec)

| row | kind | host (Node at dc75b4738) | spec / port |
|---|---|---|---|
| KD-1 | accident | `Date.parse` also takes non-ISO stamps (`2025-12-05 10:00Z`, RFC 1123, `Dec 5 2025`, no zone = local) | only the ISO forms of R-6k-1 (`isotime::ms_from_iso`); other text is NaN, so stale / retry |
| KD-2 | accident | `slice(0, max)` can keep the high half of a surrogate pair | the cut drops that half (UTF-8 has no half char) |

Lair writes stamps with `toISOString()`, so KD-1 is intent-equal on real data. No bug found in the ported lines.

## Run

```
PRUVC_RS=/path/to/pruvc python3 run.py                  # structure, cases, mutants, perf smoke
python3 run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
```

`--lair-copy DIR` takes a folder with the three `src/` files (`DIR/src/...`) at `dc75b4738` (lanes without the Lair repo). Node judges
with `TZ=UTC`. Outputs go to `work/` (ignored).

## Results (LMAP-ZX, 2026-12-10, PC Linux, tree 72c63f5a + LMAP-ZX)

- Structure: 48 items (43 fns, 5 types) with the same signatures in the same order in `root.pruv` and the hand twin.
- Cases: 16368 (15133 generated + 1235 fixed) on rs/rust and rs/llvm, 0 unexplained differences; 479 host/spec differences (KD-1, KD-2) judged by spec.
- Source: 201 lines in 9 ranges of 3 files match Lair dc75b4738.
- Mutants: 13 of 13 killed (8 rejected by the verifier, 5 detected by cases).

Perf smoke, 9 rounds, ratio = Pruv / hand:

| cell | n | rs/rust time | rs/llvm time | rs/llvm allocs |
|---|---|---|---|---|
| safe_text | 65536 | 0.879 | 1.470 | 20854 / 205 |
| safe_text | 4194304 | 0.879 | 1.476 | 1364199 / 436 |
| limits_flags | 1000 | 0.795 | 0.996 | 1 / 1 |
| limits_batch | 1000 | 0.810 | 0.943 | 1 / 1 |
| limits_flags | 100000 | 0.915 | 1.034 | 1 / 1 |
| limits_batch | 100000 | 0.844 | 1.012 | 1 / 1 |

rs/rust allocation counts equal the hand twin in every cell, and peak heap is equal on both backends.
The extra rs/llvm allocations come from the `token_prefix(k)` str table (one copy per call; GAPS LMAPZX-P1).

## Perf history (PC Linux, REMEAS-2, K=5; Lair b64726c5, the earlier i64 shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | safe_text n=65536 | 0.715 (0.695-0.734) | at or under hand |
| rs/rust | safe_text n=4194304 | 0.718 (0.669-0.730) | at or under hand |
| rs/rust | limits_flags n=1000 | 0.808 (0.787-0.855) | at or under hand |
| rs/rust | limits_batch n=1000 | 0.808 (0.786-0.831) | at or under hand |
| rs/rust | limits_flags n=100000 | 0.933 (0.918-0.958) | at or under hand |
| rs/rust | limits_batch n=100000 | 0.913 (0.573-0.931) | at or under hand |
| rs/llvm | safe_text n=65536 | 1.428 (1.363-1.464) | over hand in every run |
| rs/llvm | safe_text n=4194304 | 1.414 (1.342-1.463) | over hand in every run |
| rs/llvm | limits_flags n=1000 | 1.003 (0.948-1.043) | noise band (over median) |
| rs/llvm | limits_batch n=1000 | 0.991 (0.921-1.005) | noise band (under median) |
| rs/llvm | limits_flags n=100000 | 1.028 (0.993-1.056) | noise band (over median) |
| rs/llvm | limits_batch n=100000 | 0.964 (0.933-0.967) | at or under hand |
