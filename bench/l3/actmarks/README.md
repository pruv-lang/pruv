# Activity groups, file rows, and Git marks

This benchmark ports the pure renderer rules from Lair commit `08544590`.
The Node judge checks every selected source line at its pinned line number
before stripping the types and running those lines.

| Source | Lines and pieces |
| --- | --- |
| `src/renderer/activity-kinds.ts` | 10 `ORDER`, 13 `OPEN_BY_DEFAULT`, 15–25 `kindGroupOf`, 59–65 `activityFilePath`, 68–70 `fileRowKey`, 73–89 `collectFileRows` |
| `src/renderer/git-mark.ts` | 17 `RANK`, 20–23 `markOf`, 26–28 `dirMarkOf`, 30–32 `strongerDir` |

The host owns `appendFileStats`, `addToKind`, `kindSections`, `gitMarkName`,
`fillGitMark`, `paintGitMark`, and `gitChip`.

## Entry points

| Entry | Inputs and results |
| --- | --- |
| `kind_group(kind, action, has_title_key)` | Returns a group code. The host uses the truthiness of `titleI18n` for the flag. |
| `kind_order(i)` | Group at position 0–5. Returns −1 outside the table. |
| `open_by_default(group)` | True for changed. |
| `activity_path(path, title)` | Returns `{code, start, end}`. Code 0 means none, 1 means use the path field, and 2 means use the title's half-open UTF-8 byte range. Offsets are zero for codes 0 and 1. The host supplies an empty string for an absent or non-string path field. |
| `file_row_key(path)` | Owned string with a six-byte prefix, NUL + `file` + NUL. Input length is bounded by Pruv's string capacity minus six. |
| `collect_file_rows(paths, titles, keys, has_stat, added, removed)` | Returns seven integers per row in first-appearance order. See the row layout below. |
| `mark_of(mark, kind, untracked)` | Uses an explicit mark when present, otherwise derives it from Git kind and the untracked flag. |
| `dir_mark_of(mark)` | Takes a resolved file mark and returns a directory mark. |
| `rank(d)`, `stronger_dir(a, b)` | Directory priorities are 0, 2, 1, 3 for codes 0–3. The stronger entry wins, with ties retaining the first entry. |

| Code family | Meaning by code, starting at 0 |
| --- | --- |
| Activity kind | file-change, web-search, agent, image, command, tool, other |
| Activity action | read, search, list, other or absent |
| Activity group | read, changed, command, app, delegate, web |
| File mark | absent, M, U, A, D, R, ! |
| Git kind | conflict, deleted, added, other |
| Directory mark | none, M, U, ! |

The row layout is first activity index, calls, last activity index, counted,
has stat, added, removed. The host supplies `keys[i]` from its `keyOf` for the
selected path. That key is ignored if the activity has no path. The first
activity supplies the displayed path, and the last activity supplies the mark.
The two flags are 0 or 1. Missing stats zero both sums and keep the flags
cleared for the remainder of that row. Unequal column lengths return an
empty vector. The verified input domain permits up to 1,000,000 activities
and requires each supplied added and removed value to be in 0–1,000,000,000.
The largest possible sum is 10^15, which is exact in both i64 and JS.

## Source behavior

- Intent. The port preserves group order and initial expansion, explicit path
  precedence, first-appearance row order, last-call status, permanent stat
  loss after a missing stat, explicit Git mark precedence, and directory
  priority.
- Bugs. No source behavior was corrected within the selected rules.
- Accidents and representation. The literal title heuristic admits cases
  such as a bare slash and rejects only the exact comma-space and
  space-arrow-space delimiters after trimming. These quirks are preserved.
  UTF-8 byte offsets are the host interface. The judge converts the pinned
  JS title result to byte offsets before comparison. The trim set consists of
  U+0009–U+000D, U+0020, U+00A0, U+1680, U+2000–U+200A, U+2028, U+2029,
  U+202F, U+205F, U+3000, and U+FEFF. U+0085 and U+180E stay in the text.
  Input strings are Unicode scalar text suitable for UTF-8.

## Structure diff against hand Rust

| Functions | Shared walk and ownership | Shared allocation points | Diff |
| --- | --- | --- | ---: |
| `kind_group`, `open_by_default`, `mark_of`, `dir_mark_of` | Scalar cases | None | 0 |
| `kind_order`, `rank`, `stronger_dir` | Fixed rank/order lookups and a priority comparison | None | 0 |
| `space_at`, `space_before`, `absolute` | Bounded byte checks over borrowed text | None | 0 |
| `activity_path` | Trim left, trim right, check the absolute prefix, scan delimiters | None | 0 |
| `file_row_key` | Append the same two borrowed strings | One exact-capacity builder | 0 |
| `collect_file_rows` | Guard lengths, walk activities with borrowed map keys, then serialize rows in insertion order | One map, six parallel arrays, one output vector reserved for the emitted rows | 0 |

Hand Rust uses u8 bytes and usize offsets. The Pruv port indexes UTF-8 str
with i64 offsets. The map borrows keys directly under SPEC R-6g9-22, and its
range invariant proves bounds for previously inserted row indices. LMAPFA-G1
does not require a workaround because all string element reads in the body go
directly to function calls. There are no Vec<String> element-length
preconditions (LMAPGH-P1).

## Run

Use the release Rust Pruv compiler, Z3, Node 22.15 or later, Python 3, rustc,
and clang. Set `PRUVC_RS` to the existing compiler executable if it is outside
the checkout. `RUSTC` and `CLANG` can select existing tool installations.

```sh
python3 bench/l3/actmarks/run.py --only cases
python3 bench/l3/actmarks/run.py --only mutants
python3 bench/l3/actmarks/run.py --only perf --rounds 5
```

The cases command checks hand and generated results against the Node oracle
on rs/rust and rs/llvm. The mutant command checks the rs/rust port against the
same contracts and oracle. Use `--seed` and `--random` to vary generated cases.
Build and proof files use temporary directories under `.scratch/`.

The runner reads the two pinned files from Git by default. To use a copy,
pass `--lair-copy DIR` with both files under `DIR/src/renderer/`. A local
`_lair/` directory with the same layout is picked up automatically.

Performance is smoke only. Each back end alternates hand and Pruv first
each round. The L batch contains 10,000 activities and 1,000 paths. Each M
cell runs 100,000 calls. There is no performance gate.

## Results (2026-12-05, PC Linux)

- Cases: 2,908 on each of rs/rust and rs/llvm, 0 unexplained differences.
- Mutants: 3 of 3 killed (`image_group` by verification, `arrow_separator` by 18 cases, `restore_stats` by 269 cases).
- Perf: smoke, PC Linux, 9 rounds, median. Smoke only, owed to REMEAS-n.

| Cell | Back end | Hand (ns) | Pruv (ns) | Pruv / hand |
| --- | --- | ---: | ---: | ---: |
| `collect_file_rows` L | rs/rust | 433,197 | 347,087 | 0.801 |
| `kind_group` M | rs/rust | 140,153 | 139,264 | 0.994 |
| `activity_path` M | rs/rust | 2,019,673 | 1,094,485 | 0.542 |
| `collect_file_rows` L | rs/llvm | 448,503 | 351,628 | 0.784 |
| `kind_group` M | rs/llvm | 137,877 | 226,909 | 1.646 |
| `activity_path` M | rs/llvm | 2,041,695 | 1,183,824 | 0.580 |

`kind_group` M on rs/llvm is over 1.5x (LMAPHB-P1): hand Rust is inlined into the
loop while the Pruv entry is called in another object. With `#[inline(never)]` on
the hand function (diagnostic run only) the ratio is 1.130 (hand 200,232 ns). Keep
that cell off any gate. The same source on rs/rust is 0.994.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.5-4.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | collect_file_rows L (10000 activities, 1000 paths) | 0.786 (0.782-0.799) | at or under hand |
| rs/rust | kind_group M (100000 calls) | 0.989 (0.980-0.991) | at or under hand |
| rs/rust | activity_path M (100000 calls) | 0.542 (0.535-0.545) | at or under hand |
| rs/llvm | collect_file_rows L (10000 activities, 1000 paths) | 0.795 (0.783-0.815) | at or under hand |
| rs/llvm | kind_group M (100000 calls) | 1.622 (1.606-1.635) | over hand in every run |
| rs/llvm | activity_path M (100000 calls) | 0.582 (0.564-0.585) | at or under hand |
