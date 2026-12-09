# ghissues (LMAP-WH)

GitHub issue list and issue view readout from Lair `f049c81ab` (`/Users/spica4345/Projects/lair`), src/backend/github.ts:

| Piece | Lair lines |
|---|---|
| `issue_query` | `readIssues`' query clip 1242 (`search.trim().slice(0, ISSUE_SEARCH_CHARS).trim()`, `--search` only when non-empty 1243), `ISSUE_SEARCH_CHARS` 1229 |
| `read_issues` | ghJson's `JSON.parse` try/catch 170-171, `Array.isArray` 1246, the list walk 1247-1253, `text` 420, `positive` 1232 |
| `read_issue` | `positive(number)` 1261, ghJson 170-171, `raw.number !== number` 1265, the detail record 1266-1268, `ISSUE_BODY_CHARS` 1230 |

Not ported (host): `githubStatus`, `ghRun` / `ghJson` and their failure `classify` / texts, the `gh` argument list, `wire(...)`
texts (the host maps the verdict enums below to them), `ISSUE_LIMIT`.

## Shape

- `issue_query(search: &Option<String>) -> Option<String>`: `None` when there is no `--search` argument (no text, or
  an empty clip). Whitespace is the JS `trim` set (`space_width` forward, `space_width_back` backward); the 200-unit cut
  counts UTF-16 units over UTF-8 bytes (`units_prefix`) and one `String` is built from the final borrowed view.
- `read_issues(stdout: &str) -> IssuesRead { read: ListRead { Unparsed, NotArray, Issues }, issues: Vec<IssueSummary { number: usize, title, labels: Vec<String>, assignees: Vec<String>, author, updated_at, url }> }`
  (the ghreview split instead of `Option<Vec<record>>`, GAPFIX11-D1).
- `read_issue(stdout: &str, number: i64) -> IssueRead { Found(IssueDetail { number: usize, title, body, truncated, author, url, state }), NotIssue, BadNumber, Unparsed }`
  (`BadNumber` first, as `positive(number)` runs before `gh`).
- JSON in: one tape read (hand: the jsonkeep `Node` tape; Pruv: pkgs/json), member lookup keeps the last of repeated keys
  (as `JSON.parse`), strings are borrowed unless they hold an escape, the body cut is one owned `String`.

Copied read-only: the ghreview (LMAP-WF) jsonkeep tape reader and string helpers (`get` / `text_of` / `decode` / `safe_int`
shapes), ghwatch (LMAP-VB) `space_width` / `trim_start` / `units_over` / `units_prefix`. New in this piece: `space_width_back` /
`trim_end`, `cut_value`, `positive`, `names`, `summary_of`.

Pruv differences from hand (GAPS): tape spans are re-checked at run time (LMAPVP-G2); `positive` returns an `i64` with 0 for
"not positive" so the `usize` conversion proves (hand: `Option<usize>`); `summary_of` takes the already-read number
(`Option<record with a Vec>` is refused, hand returns `Option`); the query clip goes through `clip_query(subview(..))`
(a `subview` is only a call argument); `number` fields are `usize` on both (an entry `u32` next to owned fields is
LMAPWB-G1).

## Known differences (spec judge in judge.mjs)

- KD-1 (not used).
- KD-2 `positive` / `raw.number`: an integral number written as `5.0` / `5e0`, or past 2^53, is out of the domain; the
  port reads a plain integer token in the safe range (judge: `JSON.parse` reviver `context.source` for every `number`).
- KD-3 a list item with a positive number holds `null` or an array in `labels` / `assignees` (any other value makes
  `.map` throw in Lair; the port reads it as empty). Nesting stays within the pkgs/json limit (≤ 100 in cases) and input
  under 16 MiB.
- KD-4 no lone surrogate in any text (UTF-8 `str`).
- KD-5 the 200-unit query cut and the 10000-unit body cut never split a surrogate pair (JS would keep a lone high
  surrogate; ghwatch KD).

## Run

```
python3 bench/l3/ghissues/run.py [--lair-copy DIR] [--seed 1 --random 10000] [--only cases|mutants|perf] [--k 3 --rounds 3]
```

`--lair-copy DIR` holds `src/backend/github.ts` from `f049c81ab` when no Lair checkout is at `$LAIR_REPO` (default
`~/Projects/lair`). Both back ends use the same hand types (`--rust-bindings`, K14 stage A), one `harness.rs` serves
hand, rs/rust and rs/llvm.

## Smoke (performance, smoke only; owed to REMEAS-n)

PC Linux (linuxrun slot 1), `python3 bench/l3/ghissues/run.py --only perf --k 9 --rounds 3`, alternating lane order, medians.
Time ns / allocs / peak live heap B per round (hand / rs/rust / rs/llvm):

| cell | hand | rs/rust | rs/llvm |
|---|---|---|---|
| issue_query S (1e6 queries) | 96891394 / 921875 / 230 | 103304348 / 921875 / 230 (1.066x) | 88022423 / 921875 / 230 (0.908x) |
| read_issues M (1e4 reads of 50x5x3) | 851400707 / 7670000 / 297203 | 961199065 / 7640000 / 428275 (1.129x) | 1001334740 / 7640000 / 428275 (1.176x) |
| read_issues L (50 reads of 2000 issues) | 176942943 / 1501350 / 9713451 | 209591480 / 1501200 / 13907755 (1.185x) | 225519067 / 1501200 / 13907755 (1.275x) |
| read_issue M (1e4 views of 10 KiB) | 239603387 / 90000 / 24091 | 263707600 / 70000 / 25115 (1.101x) | 249795164 / 70000 / 25115 (1.043x) |
| read_issue L (50 views of 1 MiB) | 57956748 / 450 / 1254018 | 69667869 / 350 / 1255042 (1.202x) | 65201113 / 350 / 1255042 (1.125x) |

Max RSS: hand 11751424 B, rs/rust 14745600 (1.255x), rs/llvm 14909440 (1.269x). Every cell over 1.0x has a GAPS row
(LMAPWH-P1..P5); none is over 1.5x. A first K=3 run on a busier PC showed issue_query S at 2.05x / 1.63x; the K=9 rerun
above gives 1.07x / 0.91x with the same binaries (the PC's other jobs, not the code: hand and generated `units_prefix` /
`trim_*` are the same loops). The allocation counts and heap peaks differ as the 6-word pkgs/json tape differs from the hand's `Node` (likely, not isolated).
