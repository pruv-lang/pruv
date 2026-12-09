# LMAP-VN · ghprrec

Pure port of the PR record builder (`prRecord`), the own-head filter and order of `readPrs`, and `isPending` / `jobIds` in `src/backend/github.ts` from Lair commit `b62841135` (read-only source; `github.ts` is unchanged since `5f14b25b` / `afb593333`). Base: Pruv `4bf332f5`.

## Step 0 · design

- The host passes facts, not gh JSON: `RawPr` (number as `Option<i64>`, `text()` of every string field, `isDraft === true`, `mergedAt` / `closedAt` as `Option<String>`, whether `statusCheckRollup` is an array, and its items as `RawCheck`), `RawCheck` (`object` = non-null object, `text()` of the read fields) and `RawHead` (`headRepositoryOwner?.login ?? ''`, `headRepository?.name ?? ''`, `headRefName` when it is a string, state, updatedAt).
- `pr_record` returns the decided record: state as `State`, checks as `Vec<Check>` (`kind`, name picked by kind, run / job id cut from the url picked by kind, `Required { Yes, No, Unknown }`, `Bucket`) with `item` = the rollup index, and the summary. `required(name)` is a set of the host's required names (`None` / `names_known == false` when the host could not read them). The host keeps what it only copies: host, repos, branch, `lastCheckedAt`, and per check the url / status / conclusion / state / workflow / times / headOid it reads back from item `item`.
- `mine_order` returns the indexes of own-head PRs in readPrs' order: `owner/repo` compared ASCII-case-folded to the head repo, `headRefName === headBranch`, then a stable sort, open first, `updatedAt` descending. The host then calls `pr_record` in that order, asking `requiredNames` for OPEN PRs only, and keeps the records found.
- `is_pending` is one loop (copied from [ghwatch](../ghwatch/)); `job_ids` keeps first-seen distinct non-empty job ids with a set of borrowed keys.
- `interpret_kind`, `action_ids`, `check_bucket`, `summarize_checks` and their helpers are copied unchanged from [ghparse](../ghparse/).
- Hand Rust and Pruv share the same shape (enums, `Vec<Struct>`, `Option`, `usize` positions, `sort_by`). Differences from the hand, all language gaps (see `work/lmapvn/NOTES.md` for the gap ids):
  - `pr_record` returns the record with `found: bool` and the summary counts as flat fields (the hand returns `Option<PrRecord>` with `summary: Summary`): an `Option` of a record holding a `Vec` is refused on rs/llvm.
  - `job_ids` keeps a copy of each new job id in a `HashSet<String>` (the hand borrows `&str`): an `Option<String>` field's match binding cannot be a borrowed set key.
  - `names` is `Vec<String>` + `names_known` (the hand: `Option<&[String]>`): an `Option<Vec<String>>` param compiles, but its `Some` binder's elements cannot be borrowed set keys.
  - `summarize_checks` takes bucket codes `[i64]` + `known` (the ghparse copy; the hand takes `Option<&[Bucket]>`).
  - `mine_order` sorts copied keys `{at, open, updated}` (a comparator cannot capture `prs`; the hand sorts indexes with a closure).
  - A run-time `is_char_boundary` guard around the id cuts (never fails: ids are ASCII digits) and a 1 MiB text bound for the copied ghparse callees.

Entries: `pr_record`, `mine_order`, `is_pending`, `job_ids`.

## Known differences (KD)

- `checkBucket` upper-cases with JS `toUpperCase` (`ſuccess` is `SUCCESS`, `faılure` is `FAILURE`); the port folds ASCII only (as in ghparse).
- The head-repo compare lower-cases with JS `toLowerCase` (`İ`, `K` (Kelvin sign) and other non-ASCII letters fold); the port folds ASCII only.
- `updatedAt` is ordered with `localeCompare`; the port compares bytes. They agree on gh's ISO 8601 UTC stamps (`YYYY-MM-DDTHH:MM:SSZ`) and the empty text; other texts are KD.
- Domain: `number` is an integer within ±2^53 (JS also takes floats and NaN); `mergedAt` / `closedAt` are strings or null.
- Host work, not ported: the gh calls, `requiredNames`, `realpath`, `text()` / `typeof` reads, `new Date().toISOString()`, the pass-through fields.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `github.ts` at `b62841135` (391-408, 411-418, 420, 423-448, 477-492, 495-511, 531-532), then runs them type-stripped with stubs for `ghJson`, `realpath`, `requiredNames`, `wire`, `withI18n` and the constants. Each case is a `prRecord` call (`P`) or a whole `readPrs` (`R`, own-head filter, order and records); the answer line lists every record field the port decides or carries, the checks and `isPending` / `jobIds` of the record. A case flagged `kd` is answered by the same lines with the three KD swaps; on every other case JS and the swapped lines must agree. Cases are fixed grids plus seeded random cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show b62841135:<path>`) or `--lair-copy DIR` holding `src/backend/github.ts` at the pinned commit.

```sh
python3 bench/l3/ghprrec/run.py --only cases --seed 1 --random 10000
python3 bench/l3/ghprrec/run.py --only mutants
python3 bench/l3/ghprrec/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun slot 3, `--release`, K=5 x 3 rounds, base `4bf332f5`)

Cases: 2450 fixed + 10000 random (seed 1, 25 KD cases), 0 differences on hand / rs/rust / rs/llvm. Mutants: 21 of 21 killed (4 by the verifier, 17 by cases).

| cell | hand ns / allocs / peak B | rs/rust | rs/llvm |
|---|---|---|---|
| pr record M (40 checks, 1e5 calls) | 461256132 / 9967187 / 5061 | 1.028x, 10035937 / 5341 | 1.091x, 9967187 / 7613 |
| mine order L (100 PRs, 1e4 calls) | 16309646 / 10000 / 800 | 1.645x, 440000 / 5176 | 1.524x, 450000 / 5176 |
| is pending M (200 checks, 1e6 calls) | 58071127 / 0 / 0 | 1.059x | 1.097x |
| job ids M (200 checks, 1e5 calls) | 259838766 / 2800000 / 5297 | 1.368x, 5400000 / 1906 | 1.179x, 4800000 / 4399 |
| max RSS B | 5734400 | 1.000x | 1.086x |

`mine order L` is the copied sort key (GAPFIX5-C1: 44 allocs per call, one `updatedAt` copy per own-head PR, against the hand's one index Vec); `job ids M` is the copied set key (LMAPVB-G1). Rows: `work/lgapplan/GAPS.md` LMAPVN-*.
