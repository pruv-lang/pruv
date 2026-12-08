# LMAP-VB · ghwatch

Pure port of the PR record change test, watch cadence and watch note, rate-limit stamp, PR create-input checks, check-event text, branch title, regex escape, latest stamp, registered-secret line mask and review cut in `src/backend/github.ts` from Lair commit `eaaf5fab3` (read-only source; byte-identical to `8abc683d7`). Base: Pruv `30427a54`.

## Step 0 · design

- The host passes facts, not Lair objects: `Snap` (state, checks summary, head OID, draft, review decision), `Check` (name, run id, job id, bucket), `Entry` (retry, watch-until and once times). State, summary and bucket are enums (`none` is `Summary::Empty`).
- `pr_differs` compares the five typed fields; a missing record is `None`.
- `is_pending` is one loop; `new_work` is watchNote's "new head OID or a job id the stored record did not have" with a set of the stored job ids (empty ids left out, as `filter(Boolean)` does).
- `next_check` takes `Date.parse(lastCheckedAt) || 0`, the viewed time of a non-empty folder (`Option<i64>`) and `ghPausedUntil` from the host; the cadence list and `Math.min` are two `Option<i64>`.
- `watch_note` returns the decision `Note { Drop, Arm(until), Clear, Keep }`; the host changes its map and timer.
- `pause_stamp` is a byte scanner for the first match of `/\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:?\d\d)?/`; `Date.parse` stays in the host and `rate_limit_pause` picks the time.
- `check_create` returns `Result<String, CreateBad>` for the four `WireError` throws; `typeof` reads stay in the host (`Option<String>`, `draft_ok`, `Option<bool>` session found). Trim uses the JS whitespace set on bytes, lengths count UTF-16 units from UTF-8.
- `event_parts` builds the sorted `name|runId|jobId|bucket` rows joined by `\n` (the sha1 and `githubPrId` stay in the host).
- `branch_title`, `escape_re` and `latest` are single byte walks; `mask_lines` splits on `\n` and takes the host's `redactProviderKeys` / `redact` answer per line as `Line { masked, whole }`; `cut_review` keeps the first 4000 UTF-16 units.
- Hand Rust and Pruv share the same shape (enums, `Vec<Struct>`, `Option`, `usize`; bytes as `u8`). `space_width`, `space_before`, `trim_start`, `trim_end`, `units_over`, `units_prefix` are copied from [actionpick](../actionpick/) (wide = false).
- Differences from the hand, all language gaps: `pr_differs` takes `Option<Snap>` and `check_create` takes `Option<String>` (the hand takes `Option<&Snap>` / `Option<&str>`); `new_work` keeps owned job ids in `HashSet<String>` (the hand borrows `&str`); `digit` / `stamp_at` take `str` (a `ref [u8]` helper param is refused); a few proof guards that never fire on valid input.

Entries: `pr_differs`, `is_pending`, `new_work`, `next_check`, `watch_note`, `pause_stamp`, `rate_limit_pause`, `check_create`, `event_parts`, `branch_title`, `escape_re`, `latest`, `mask_lines`, `cut_review`.

## Known differences (KD)

- `checkEventKey` and `latest` sort with JS `.sort()` (UTF-16 unit order); the port compares bytes (code point order). They differ when U+E000..U+FFFF meets an astral character. The judge answers flagged cases with the same lines sorting by code point.
- `cut` keeps a lone surrogate when the 4000-unit cut splits an astral pair; the port drops the character. The judge answers flagged cases with a whole-character cut.
- Host work, not ported: `lineOf` and `text()` (JSON type reads), `Date.parse`, sha1, `githubPrId`, the watch map and timer, `redactProviderKeys` / `redact`, the session lookup.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `github.ts` at `eaaf5fab3` (420, 531-532, 535-538, 564-567, 608-616, 650-662, 665-673, 710-714, 812, 1028, 1097-1104, 1106, 1318, 1349-1360, 1401-1404), then runs them type-stripped with stubs (see the top of `judge.mjs`). The judge also gives the host values the harness needs (`Date.parse` of `lastCheckedAt` and of the stamp JS found). Cases are fixed grids plus seeded random cases; `--count` reports how many cases JS and the KD spec disagree.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show eaaf5fab3:<path>`) or `--lair-copy DIR` holding `src/backend/github.ts` at the pinned commit.

```sh
python3 bench/l3/ghwatch/run.py --only cases --seed 1 --random 10000
python3 bench/l3/ghwatch/run.py --only mutants
python3 bench/l3/ghwatch/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
