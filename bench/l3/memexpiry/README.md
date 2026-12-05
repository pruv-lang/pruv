# bench/l3/memexpiry (LMAP-FN): common memory expiry migration, decision half

Lair source: /Users/spica4345/Projects/lair at commit **d4ba65e3**, file `src/backend/store-memory-expiry.ts` (the decision
half). The Lair repo is read only; `run.py` reads the file with `git show`. `days_from_civil` and `iso_from_ms` are copied
unchanged from bench/l3/lib/isotime.pruv (cited in root.pruv; skipped in the per-fn structure counts).

## Pieces
| Lair (src/backend/store-memory-expiry.ts) | Port (hand/memexpiry.rs = root.pruv) |
|---|---|
| `MIN_MS`, `MAX_MS` | `min_ms()` = -30610224000000, `max_ms()` = 253402300799999 |
| `validParts` (`Date.UTC` round trip) | `valid_parts(y, m, d, h, mi)` + `month_len(y, m)`; years 0..99 fail (see below) |
| `readable` | `canonical_text(ms) -> Option<String>` (range check + copied `iso_from_ms`) |
| `CANONICAL.test` | `is_canonical(text)` (raw text, length 24, upper `T` / `Z`) |
| `WITH_OFFSET` + rebuild + `Date.parse` in `canonical` | `zoned_ms(text) -> Option<i64>` (`trim_start` / `trim_end`, `two`, `zoned_in`): direct ms arithmetic |
| `LOCAL` + `validParts` in `canonical` | `local_parts(text) -> Vec<i64>` ([y, m, d, h, mi] or empty; `local_ok`) |
| `migrateMemoryExpiry` row decision | `fix_row(text, local_ms, local_same) -> Option<String>` (Some = the value to write) |

- Not ported (host): the local Date half (`new Date(y, m - 1, d, h, mi)` and its get* round trip, LMAPBB-G2: the host
  takes `local_parts`, computes the local ms and the `same` flag and passes them to `fix_row`), the SQL reads / writes,
  the table loop and the transaction.

## Intent / bug / accident
- Intent: canonical rows stay; zoned texts (`T` / `t` / space, `:SS`, `.fraction`, `Z` / `z` / `+hh:mm` / `+hhmm`) and
  local texts (date alone = 23:59, or date + time) become `toISOString` text when they round-trip and fall in
  1000..9999; anything else stays.
- Accident (kept): years 0..99 never round-trip through `Date.UTC` (mapped to 1900..1999), so the TS rejects them; they
  are below `MIN_MS` anyway. The port says `y >= 100` and matches the TS.
- Accident (kept): `Date.parse` rejects an offset hour > 23 or minute > 59; the port says None the same way.
- Dropped: the `fixed !== row.expires_at` re-check is unreachable (a `toISOString` value always matches `CANONICAL`,
  which is skipped first); pinned by the F cases, not by a contract.

## Known differences (spec judge `judge.mjs --spec`)
- **KD-1 (accident):** JS `trim` also removes Unicode spaces, U+FEFF and U+2028 / U+2029; the port trims ASCII
  whitespace (9..13, 32) only. The spec judge turns those characters into `#`.

## How to run
```
python3 bench/l3/memexpiry/run.py --only cases       # Node judge (4 TZs) vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/memexpiry/run.py --only mutants     # 21 string mutants of root.pruv (--mutant NAME for some)
python3 bench/l3/memexpiry/run.py --only structure   # fn names / order and loops, ifs, returns per fn vs hand
python3 bench/l3/memexpiry/run.py --only perf        # smoke: fix_row L, is_canonical L, zoned_ms M
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR must hold `src/backend/store-memory-expiry.ts` at d4ba65e3.
- On the PC Linux lane: `work/gate/linuxrun.sh -- 'python3 bench/l3/memexpiry/run.py --only cases --lair-copy <copy>'`
  (exit 90-93 = no lane, run on the Mac).
- `--seed` defaults to 1, `--random` to 3000 random texts per piece on top of the boundary lists, `--rounds` to 7,
  `--sizes` to `100000,1000000,1000000`. F cases run under TZ America/New_York, Asia/Seoul, UTC and
  Australia/Lord_Howe (the host local half comes from Node under that TZ).
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut from the copy (LMAP-O form): 9 pieces, 44 lines; `run.py` checks that each cut is
  a run of lines of the copy. Types are stripped with `stripTypeScriptTypes`. Glue lines (not Lair code): the fake `db`
  answering one row, the `Date.parse` spy and the host local half (Lair lines 41-42 as the host runs them).

## Results (2026-12-05)
- Cases (Mac and PC Linux lane): 24,019 cases (F 8,788, C 4,072, Z 4,072, P 4,072, T 3,015), 0 unexplained differences
  on rs/rust and rs/llvm. TS and spec judge differ on 61 cases (KD-1: F 42, P 11, Z 8); the port equals the spec judge.
- Mutants: 21/21 killed (6 rejected by the contracts, 15 detected by the cases).
- Structure diff vs hand: 0 (17 fns).
- Perf (smoke, loaded Mac, load ~7-15, median of 7 rounds, ratio = Pruv / hand):

| cell | rs/rust | rs/llvm |
|---|---|---|
| fix_row L 100,000 (8 rows, 5 written) | 2.32 | 1.17 |
| is_canonical L 1,000,000 | 0.95 | 0.95 |
| zoned_ms M 1,000,000 | 0.85 | 0.82 |

- fix_row rs/rust >= 1.5x: the parser half is not it (zoned_ms 0.85); the cost is in writing the text. Hand
  `iso_from_ms` fills a fixed 24-byte array; the copied Pruv `iso_from_ms` builds a String with seven by-value
  `string_push_int_pad` calls and seven `push_char`s. Same source on rs/llvm is 1.17, so the rs/rust lowering of the
  by-value string builder is the split (GAPS row in work/lmapfn/NOTES.md, with LMAPAH-G2). fix_row rs/llvm 1.17: smoke
  only, owed to REMEAS-n.

## Contract limits
- A fn with a `str` param cannot be called in a contract and a branching i64 fn cannot be used there (LG-CONTRACT-F not
  on this base), so `local_ok` / `local_parts` pin digits and ranges inline; `is_canonical` pins only part of the
  layout; the exact ms of `zoned_ms` is pinned by the cases and the mutants.
- `fix_row` pins only `len(result) == 24`; that the written text is canonical is pinned by the F cases.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fix_row_L | 1.010 (0.990-1.040) | noise band (over median) |
| rs/rust | is_canonical_L | 1.080 (1.070-1.100) | over hand in every run |
| rs/rust | zoned_ms_M | 0.770 (0.760-0.770) | at or under hand |
| rs/llvm | fix_row_L | 1.310 (1.290-1.330) | over hand in every run |
| rs/llvm | is_canonical_L | 0.950 (0.940-1.280) | noise band (under median) |
| rs/llvm | zoned_ms_M | 0.580 (0.540-0.580) | at or under hand |
