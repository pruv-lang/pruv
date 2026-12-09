# LMAP-WB · ghsched

Pure port of the GitHub PR watch schedule and the failed-check log steps in `src/backend/github.ts` from Lair commit `9c8d6e0f8` (read-only source; byte-identical to `eaaf5fab3`, the ghwatch pin): which stored PRs are due now, the timer delay, the kick / boot `once` stamps, the busy-folder skip, the result handling after one check (reset, rate-limit pause, backoff), and the log CR LF fold, blank test and 20000-unit tail. Base: Pruv `6251a64c` (on `e5d70398`).

## Step 0 · design

- The host passes the stored PRs as records: `Pr { key, state, folder: Option<String>, last, checks, entry }` with `last = Date.parse(lastCheckedAt) || 0` and `entry` the watch entry (`failures: 0` and no stamps when the map has none, as `entryOf` makes). `ghPausedUntil` and `viewedAt` come in as `paused: i64` and `&HashMap<String, i64>`.
- `due` is the `filter` as an index walk (`Vec<usize>`, store order); `sleep_ms` is watchArm's earliest + `Math.min(Math.max(earliest - now, 500), 60000)` as `Option<i64>` (`None`: no timer).
- `kick` gives the PRs whose folder equals the real folder (`Vec<usize>`); the host stamps them with `kick_at(now)` (`now + 15000`). `boot_at(now, Option<i64>)` is `now + (bootMs ?? 2000)`.
- `busy_skip(entry, now)` sets `retry_at = now + 3000`; the `refreshingReal` test stays in the host.
- `after_result(entry, Outcome { Done, RateLimit { at }, Other }, now, paused) -> Step { entry, paused }`: Done clears retry / once and failures; RateLimit counts a failure, raises the pause to `rateLimitPause` (`at` is `Date.parse` of the stamp, done by the host as in ghwatch) and sets `once` to the new pause; Other counts a failure and sets `retry_at` from the backoff table.
- `log_text(stdout) -> Option<String>`: `None` when the log is blank after a JS trim (CR and LF are whitespace, so the test runs first), else the text with each CR LF made LF, one byte walk.
- `log_tail(masked) -> LogTail { text, dropped }`: UTF-16 units counted from UTF-8; `dropped` is the JS `droppedChars`.
- `next_check`, `is_pending`, `rate_limit_pause`, `space_width`, `trim_start` are copied from [ghwatch](../ghwatch/) (`next_check` reads the PR record).
- Differences from the hand (language gaps, see `GAPS.md`): the Pruv `Pr` is flat, entry fields inlined and checks as a range `check_start .. check_start + check_count` of one `checks: Vec<Check>` param (LMAPPLAN114-G1, LMAPVU-G2; hand keeps `Pr { checks: Vec<Check>, entry: Entry }`), the harness converts at the boundary; `next_check` has a proof guard on `last` (no cadence outside the JS Date range, never sent by the host); `log_tail` is its own piece (`tail/`) because rs/llvm refuses its result record (LMAPWB-G1), so its cells run on hand and rs/rust only.

Entries: `due`, `sleep_ms`, `kick`, `kick_at`, `boot_at`, `busy_skip`, `after_result`, `log_text` (root); `log_tail` (tail).

## Known differences (KD)

- KD-1: `masked.slice(droppedChars)` keeps a lone low surrogate when the 20000-unit cut splits an astral pair; the port drops that character (`dropped` stays the JS count). The judge answers flagged cases with the same lines dropping a leading lone low surrogate.
- Host work, not ported: `Date.parse`, `githubPrId` / `prKey`, the entry map, the timer, `refreshingReal`, `ghRun`, `maskRegistered` / `redact`, the queue and workers.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `github.ts` at `9c8d6e0f8` (158-160, 531, 608-616, 641, 643-647, 650-662, 682-687, 694-707, 710-714, 747-751, 758, 763-768, 789-790, 1317, 1382-1383, 1393-1395), wraps the statement pieces of `watchRound`, `startGithubWatch` and `readCheckLog` in small functions with the same free names, then runs them type-stripped with stubs (see the top of `judge.mjs`). The judge also gives the host values (`Date.parse(lastCheckedAt) || 0` per PR, the busy test, the parsed rate-limit stamp). Cases are fixed grids plus seeded random cases; `--count` reports how many cases JS and the KD spec disagree.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 9c8d6e0f8:<path>`) or `--lair-copy DIR` holding `src/backend/github.ts` at the pinned commit.

```sh
python3 bench/l3/ghsched/run.py --only cases --seed 1 --random 10000
python3 bench/l3/ghsched/run.py --only mutants
python3 bench/l3/ghsched/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. rs/llvm reports the `tail` piece as refused (LMAPWB-G1) and its cases / cells as not built.
