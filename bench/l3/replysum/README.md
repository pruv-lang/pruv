# Reply summary rules

This benchmark ports the pure rules from Lair commit `dc75b4738`
(`dc75b47387aa08588e86098859d61bbf3e1d59a4`) in
`src/backend/requests/reply-summary.ts` and `src/shared/requests/reply-summary.ts`.
The host supplies the Unicode letter count from the first 4,000 UTF-16 units,
the preprocessed body flags and the trimmed lengths. Engine calls, storage,
in-flight tracking, hashing, i18n, cwd, and turn display stay in the host.

- `hand/replysum.rs` and `root.pruv` share the types, functions, loops,
  borrowing and allocation structure; `run.py --only structure` checks it. The
  one language-forced difference: the hand keeps the pattern priority in a
  `[Pattern; 8]` array, and Pruv walks it with `next_pattern` because it has no
  arrays of enums (LMAPPLAN136-G1). `pruv.json` is the compiler manifest.
- `run.py` checks the judged Lair line ranges by number and sha256 and writes
  them to a temporary file. `judge.mjs` evaluates that file with host stubs,
  generates the fixtures and applies a spec judge for each intentional text
  difference. No Lair source text is committed here.
- `harness.rs` converts case codes to the enums, runs both implementations
  against the fixtures, times their calls and counts allocations and peak heap.
  `run.py` builds both backends, checks the outputs and kills source mutants by
  proof rejection or a wrong answer.

Kinds and verdicts are enums: `Pattern`, `Status`, `Language`, `Body`,
`Selection` and `Reply`. Model selection and the latest finished turn return
`Option<usize>`. A turn is a `Turn { status, has_body }` record, and
`latest_finished` takes the list of them. `Running`, `WaitingApproval` and
`Stopping` turns are growing. Counts and positions are `usize`, bytes are `u8`.

The three text differences are ASCII case folding, ASCII whitespace trimming
and dropping a whole supplementary scalar when a UTF-16 cut splits its pair.
Lair uses Unicode lowercase and trim, and its slice can retain a lone high
surrogate.

Pieces: the length and quote constants, `matches_pattern`, `lightest_model`,
`language_code`, `summary_prompt`, `clean_reply`, `growing`, `latest_finished`,
`reply_body`, `selection_check`, `reply_check` and `cut_units`.

Both backends use the direct `Vec<String>` and `Vec<Turn>` entries. The borrowed
id is passed straight to `eligible`. Contracts observe indexed elements as
`ids[i]` because `vec_get` is forbidden in contracts. The model contract pins the
singleton `mini` boundary; the judge checks full priority over longer lists.
The byte contracts of `equal_at` and `scan` spell the ASCII fold and the letter
test out as integer comparisons, because a contract index is an integer, not a
`u8`.

`language_code` walks `text.chars()` in both ports. The character iterator proof
does not relate non-ASCII scalar values to the input bytes, so the contract does
not pin single non-ASCII inputs. The threshold boundaries are pinned on
`language_vote` and the code-point ranges are checked by the judge.

`cut_units` finds the end offset in a byte walk (continuation bytes count 0
UTF-16 units, lead bytes 240 and above count 2) and copies one borrowed view.
Contracts cannot assume byte-level UTF-8 validity, so the zero-limit pin carries
a "first byte is not a continuation byte" premise and the whole-text pin needs
`max_units >= 2 * len(text)`.

Run from the repository root with Python 3, Node.js, Rust, Clang, Z3 and a built
`pruvc-rs` compiler. Set `PRUVC_RS` if the compiler is installed elsewhere.

```sh
python3 bench/l3/replysum/run.py --only cases
python3 bench/l3/replysum/run.py --only mutants
python3 bench/l3/replysum/run.py --only structure
python3 bench/l3/replysum/run.py --only perf --rounds 5 --size 100000
```

The two files are read with `git show` from `LAIR_REPO` (default
`~/Projects/lair`). Without a checkout, pass `--lair-copy DIR`, a source tree
holding both files at `dc75b4738`. The performance run prepares the three
datasets once per backend, alternates lane order each round and reports median
timings, allocation counts and peak heap with no gate. Each cell defaults to
100,000 inputs. Use `--size 100` for a small smoke run.

## Perf (smoke, PC Linux, K=5)

Measured 2026-12-10 on main e0185868 plus this re-port, `--rounds 5 --size 100000`.
Ratio = Pruv / hand. Allocation counts and peak heap are equal in every cell.

| back end | cell | time ratio | allocs (hand / Pruv) | peak heap bytes |
|---|---|---|---|---|
| rs/rust | language | 0.757 | 0 / 0 | 0 / 0 |
| rs/rust | model | 0.724 | 0 / 0 | 0 / 0 |
| rs/rust | clean | 0.825 | 100000 / 100000 | 21 / 21 |
| rs/llvm | language | 1.252 (GAPS LMAPAAH-P1) | 0 / 0 | 0 / 0 |
| rs/llvm | model | 0.678 | 0 / 0 | 0 / 0 |
| rs/llvm | clean | 0.847 | 100000 / 100000 | 21 / 21 |

## Perf history (PC Linux, REMEAS-3, K=5; Lair 0441a2dc, integer-code shape)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.3-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replaced the earlier Mac and smoke numbers.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | language n=100000 | 1.060 (1.046-1.072) | over hand in every run |
| rs/rust | model n=100000 | 0.637 (0.635-0.639) | at or under hand |
| rs/rust | clean n=100000 | 0.896 (0.880-0.931) | at or under hand |
| rs/llvm | language n=100000 | 1.322 (1.311-1.333) | over hand in every run |
| rs/llvm | model n=100000 | 0.633 (0.632-0.635) | at or under hand |
| rs/llvm | clean n=100000 | 0.885 (0.815-0.951) | at or under hand |
