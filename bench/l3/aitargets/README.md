# aitargets (LMAP-DV)

The redaction and limit-staleness core of Lair's `ai_targets` tool, hand Rust first (`hand/aitargets.rs`), then Pruv
(`root.pruv`) with the same 43 fns in the same order.

Source: Lair `b64726c5` (`/Users/spica4345/Projects/lair`, read only). `run.py` asserts every judged range by line
number, first line and hash:

| piece | Lair | Pruv / hand |
|---|---|---|
| `LIMITS_STALE_MS`, `LIMITS_RETRY_MS` | `src/backend/ai-targets.ts` 12-15 | `limits_stale_ms`, `limits_retry_ms` |
| `NAME_MAX`, `LABEL_MAX`, `NOTE_MAX`, `REDACTED` | ai-targets.ts 170-245 | `name_max`, `label_max`, `note_max`, `redacted_mark`, `mail_mark` |
| `REQUEST_ONLY_WINDOW_IDS` | `src/logic/limit-now.ts` 7 | table fns `request_only_count`, `request_only_id` |
| `redactProviderKeys` | `src/backend/provider-accounts.ts` 15-16, 27, 171-186, 240-332 | copied unchanged from `bench/l3/keyredact` (LMAP-AY) |
| `safeText`, `safeId` | ai-targets.ts 170-245 | `safe_text`, `safe_id` (+ `mail_pass`, `path_pass`, `token_pass`, `blob_pass`, `cut_at`) |
| `windowStale` | ai-targets.ts 170-245 | `window_stale` |
| `limitsView` (verdict half: known, stale, checking, failed) | ai-targets.ts 170-245 | `limits_flags` -> bits 1/2/4/8 |
| `accountView` (model decision half) | ai-targets.ts 170-245 | `account_models` -> bits 1 inherit, 2 speeds, 4 saved, 8 reported |
| `shouldRefreshLimits` | ai-targets.ts 286-291 | `should_refresh_limits` |

Not ported: `runningDelegations`, `buildAiTargets`, `engineView`, `modelView`, `matcherView`, `delegationAccountsView`.

Shape notes. Keys are arguments (`keys`, `escaped`) instead of module sets. `max < 0` is `max === undefined`.
`limits_flags` takes each window's `window_stale` result (`stale_of`), as `limitsView` maps it first; batch stamp
present / absent is `has_batch`. `account_models` assumes a non-empty engine model list. Constants are fns
(LMAPAL-G2), literal prefixes are byte loops (LMAPCA-G1), window ids cannot be read in contracts (LMAPDK-C1).

## Host vs spec (judged by spec)

| row | kind | host (Node at b64726c5) | spec / port |
|---|---|---|---|
| KD-1 | accident | `Date.parse` also takes non-ISO stamps (`2025-12-05 10:00Z`, RFC 1123, `Dec 5 2025`, no zone = local) | only the ISO forms of R-6k-1 (`isotime::ms_from_iso`); other text is NaN, so stale / retry |
| KD-2 | accident | `slice(0, max)` can keep the high half of a surrogate pair | the cut drops that half (UTF-8 has no half char) |

Lair writes stamps with `toISOString()`, so KD-1 is intent-equal on real data. No bug found in the ported lines.

## Run

```
PRUVC_RS=/path/to/pruvc python3 run.py                  # structure, cases, mutants, perf smoke
python3 run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
```

`--lair-copy DIR` takes a folder with the three `src/` files at `b64726c5` (lanes without the Lair repo). Node judges
with `TZ=UTC`. Outputs go to `work/` (ignored).

## Perf (PC Linux, REMEAS-2, K=5)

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
