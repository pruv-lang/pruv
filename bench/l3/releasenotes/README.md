# Lair release-note kernels

Lair revision `8bd72631`, `src/renderer/release-notes-view.ts`: sorting (32–34), language fallback and trim (37–40), sections and plain text (42–53), versions (56–64), history including date extraction (204–218). Kind codes 0–3 follow `RELEASE_NOTE_KIND_ORDER` in `src/shared/release-notes.ts:25`: notice, new, improved, fixed.

- `sorted_items` returns stable indices grouped by kind. `plain_text` folds section construction into the kind scan and writes to one String. It checks the parallel lengths and four names at entry. Text falls back before trimming and appends a borrowed UTF-8 range.
- `parse_version` returns the byte offsets of both dots, or two zero offsets when invalid. `compare_versions` compares ASCII digit runs after stripping leading zeros and returns 2 if either input is invalid.
- `history_plan` emits bundled indices, -1 for current and -2 for latest. The lookahead resolves latest suppression before any output is written. Both implementations parse the current version once per call and reuse the parsed offsets in the comparison helper without allocating. `date_end` accepts the ten-byte numeric prefix, including out-of-calendar values.
- The host supplies the build's known versions, language, localized kind names and history flags. UI state and handling of lone UTF-16 surrogates stay with the host.

## Known difference

| Case | Pinned TypeScript | Port and spec judge |
| --- | --- | --- |
| Adjacent version parts above the exact precision of JavaScript Number, or distinct parts that overflow to Infinity | Can compare equal, affecting history filtering | Compare digit runs exactly. The judge injects a BigInt parser into the copied comparison and history logic. |

## Verification and gaps

- Contracts cover empty and singleton sorting, valid parse offsets and short input rejection, comparison range, the full date-prefix predicate, the empty plain-text header and the identity history plan for `!host && !has_latest`. The parser also proves that a five-byte ASCII digit-dot-digit-dot-digit version succeeds with dot offsets 1 and 3. This postcondition rejects the always-failing parser mutant on both backends.
- LMAPHM-G2: the Pruv runtime caps String length at 2^40 bytes. Both implementations guard the version and date header groups, each heading and each selected item before appending. The guard returns the accumulated text if the group would exceed the cap. This branch is unreachable in practice for release notes.
- The oracle checks the complete rendered text. The plain-text postcondition covers the empty header case.
- LMAPFA-G1: lend vector elements directly to read-only helpers. The heading helper is needed because a direct element argument to `string_push_str` is rejected.
- LMAPGF-P1 / LMAPIZ-P1 / LMAPEK-P1: generated `Vec<String>` entry checks can scan input; smoke includes entry overhead. LMAPFM-P1: output vectors use normal growth. Pruv's conservative representation bounds are `4 * len(kinds) <= 2^40` for sorting and `len(versions) + 2 <= 2^40` for history. LMAPIS-P1: LLVM String pushes are measured through the generated builder.
- LMAPHE-S1 / LMAPHS-G1: the port uses explicit byte walks and no substring search. Hand Rust uses native u8 byte values and usize indices.

## Running

Set `PRUVC_RS` to an already-built compiler. The runner uses Node with `stripTypeScriptTypes`, Rust and Clang. Run from this directory.

```sh
python3 run.py --lair-copy ../../../lair-copy-lmapjg
python3 run.py --only perf
```

With no copy path, the judge reads the revision with `git show` from `~/Projects/lair` or `LAIR_REPO`. It checks every selected source line against its hash and evaluates the extracted declarations without loading Lair imports. Use `--only judge|hand|cases|mutants|perf` to select stages and `--random`, `--seed`, and `--rounds` to change the workload.

Verification run on PC Linux with `--random 300 --seed 42 --lair-copy`: 2,434 cases, including six known Number/BigInt differences. Hand, rs/rust and rs/llvm had zero differences against the chosen oracle. Each verified Pruv backend detected all six mutants, three during verification and three through the oracle. The normalized structure check reported zero differences.

Performance (smoke, PC Linux), six rounds, Pruv/hand time in two runs and hand/Pruv allocation or reallocation calls per operation. Fixture setup is outside the measured loop. Cells over 1.0x are smoke only and still need a quiet re-measurement.

| Cell | rs/rust run 1 / run 2 | rs/llvm run 1 / run 2 | Allocations per call on either backend |
| --- | ---: | ---: | ---: |
| history-M, 256 versions | 0.76 / 0.75 | 0.84 / 0.89 | 7 / 7 |
| plain-M, 128 items | 0.86 / 0.86 | 0.94 / 0.91 | 10 / 10 |
| sorted-L, 8,192 kinds | 1.02 / 1.01 | 1.00 / 1.01 | 12 / 12 |

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.1-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | history-M | 0.760 (0.752-0.767) | at or under hand |
| rs/rust | plain-M | 0.860 (0.846-0.867) | at or under hand |
| rs/rust | sorted-L | 1.034 (1.028-1.037) | over hand in every run |
| rs/llvm | history-M | 0.862 (0.855-0.890) | at or under hand |
| rs/llvm | plain-M | 0.932 (0.926-0.957) | at or under hand |
| rs/llvm | sorted-L | 1.004 (1.000-1.010) | noise band (over median) |
