# Reply summary rules

This benchmark ports the pure rules from Lair commit `0441a2dc` in
`src/backend/requests/reply-summary.ts` and `src/shared/requests/reply-summary.ts`.
The host supplies the Unicode letter count from the first 4,000 UTF-16 units,
the preprocessed body flags and the trimmed lengths. Engine calls, storage,
in-flight tracking, hashing, i18n, cwd, and turn display stay in the host.

- `hand/replysum.rs` and `root.pruv` share the function, loop, borrowing and
  allocation structure. `pruv.json` is the compiler manifest.
- `judge.mjs` asserts exact executable lines from both pinned TypeScript files
  and evaluates those excerpts with host stubs. It generates the fixtures and
  applies an independent spec judge for each intentional text difference.
- `harness.rs` runs both implementations against the fixtures and times their
  calls. `run.py` builds both backends, checks the outputs and kills source mutants
  by proof rejection or a wrong answer.

Model selection and latest finished turn return an index or `-1`. Latest
finished turn also returns `-1` for unequal slice lengths. Statuses 0, 1 and 2
are growing. Language codes 0, 1, 2 and 3 mean same-language, Japanese, Korean
and Chinese. Reply-body codes 0, 1 and 2 mean OK, no reply and growing.
Selection codes 0, 1 and 2 mean OK, too short and too long. Reply length codes
0, 1 and 3 mean OK, too short and no reply.

The three text differences are ASCII case folding, ASCII whitespace trimming
and dropping a whole supplementary scalar when a UTF-16 cut splits its pair.
Lair uses Unicode lowercase and trim, and its slice can retain a lone high
surrogate.

Pieces: the length and quote constants, `matches_pattern`, `lightest_model`,
`language_code`, `summary_prompt`, `clean_reply`, `growing`, `latest_finished`,
`reply_body_code`, `selection_code`, `reply_code` and `cut_units`.

Both backends use the direct `Vec<String>` entry. The borrowed element is passed
straight to `eligible`. Contracts observe indexed elements as `ids[i]` because
`vec_get` is forbidden in contracts. The model contract pins the empty list and
singleton `mini` boundaries; the judge checks full priority over longer lists.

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
python3 bench/l3/replysum/run.py --only cases --lair-copy /path/to/pinned/source/tree
python3 bench/l3/replysum/run.py --only mutants --lair-copy /path/to/pinned/source/tree
python3 bench/l3/replysum/run.py --only perf --rounds 5 --size 100000
```

Omit `--lair-copy` to read the two files via `git show` from the local Lair
checkout. The performance run prepares the three datasets once per backend,
alternates lane order each round and reports median timings with no gate.
Each cell defaults to 100,000 inputs. Use `--size 100` for a small smoke run.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.3-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | language n=100000 | 1.060 (1.046-1.072) | over hand in every run |
| rs/rust | model n=100000 | 0.637 (0.635-0.639) | at or under hand |
| rs/rust | clean n=100000 | 0.896 (0.880-0.931) | at or under hand |
| rs/llvm | language n=100000 | 1.322 (1.311-1.333) | over hand in every run |
| rs/llvm | model n=100000 | 0.633 (0.632-0.635) | at or under hand |
| rs/llvm | clean n=100000 | 0.885 (0.815-0.951) | at or under hand |
