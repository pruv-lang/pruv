# Copy preview

This benchmark ports the pure classifications from Lair commit `8bd72631`,
`src/backend/isolated-copy.ts`. The hand Rust baseline and Pruv use the same
walks, borrowed keys, and insertion sort.

| Entry | Source and host inputs |
| --- | --- |
| `manifest_new`, `manifest_counts` | Lines 201–205. Parallel include flags and integer sizes, checked once into a sealed `Manifest` (R-6f-20) that `manifest_counts` takes by read. |
| `parent_code` | Lines 126–138. One host stat kind per slash, in path order. |
| `original_code` | Lines 215–224. Parent verdict, fresh/changed flag, target stat kind, and successful read with matching hash. |
| `excluded_above` | Lines 248–252. Concatenated UTF-8 manifest paths, cumulative byte ends, and include flags. Later duplicate keys replace earlier positions. |
| `apply_code` | Lines 253–289. Scan flags, exact manifest status, excluded ancestor, read success, hash equality, and original verdict. |
| `deleted_list` | Line 291. Stable indices into included manifest rows whose paths are absent from the scan. Duplicates survive. |
| `apply_counts` | Lines 292–294. Count write and conflict action codes. |
| `clean_code`, `lose_name`, `in_skip_dir` | Lines 446–459, 435, and 18. File kind and equality flags, the ten-name cap, and exact slash-delimited skip segments. |

The host supplies filesystem observations and hash equality. Filesystem traversal,
exceptions, version hashing, and wire messages are outside the port.

Stat kinds are missing (0), directory (1), symlink (2), regular file (3), and
other (4). Parent verdicts are clear, missing, link, and non-directory (0–3).
Original verdicts are clear, parent link, parent non-directory, exists, gone,
link, directory, and changed/unreadable (0–7). Apply manifest statuses are
absent, excluded, and included (0–2). Apply results are silent (0), skip new or
changed (1–2), exact or ancestor exclusion (3–4), unreadable (5), write new or
changed (6–7), and conflict new or changed (8–9). Clean results are ignore,
unsupported, walk directory, rule directory, untracked, and changed (0–5).

The manifest counter accepts up to 200,000 rows with integer sizes in
`0..=2^40`, covering normal Lair scan inputs and keeping aggregate arithmetic
exact. Path ends may repeat for empty entries and must be UTF-8 character
boundaries. Parent stat flags cover the slash boundaries up to the first
verdict. A missing flag yields the missing-parent verdict.

## Run

Build the Rust compiler with LLVM 22 and put Rust and Clang on PATH. Use Node
22.13 or newer for TypeScript stripping. From the repository root:

```sh
python3 bench/l3/copypreview/run.py --seed 41 --random 300 --rounds 7
python3 bench/l3/copypreview/run.py --only cases --seed 41 --random 300
python3 bench/l3/copypreview/run.py --only mutants --seed 41 --random 300
python3 bench/l3/copypreview/run.py --only perf --rounds 7
```

Set `PRUVC_RS` to override compiler discovery. The judge reads the pinned
source from `LAIR_REPO` (default `~/Projects/lair`) or
`--lair-copy <folder>`, which must contain `src/backend/isolated-copy.ts`.
It checks the copied excerpts line by line, strips their TypeScript types, and
executes them against in-memory host fakes. For the PC lane, put that source
under `bench/l3/copypreview/_lair`, pass its repository-relative path with
`--lair-copy`, then remove the temporary source. Both backends run with proof
checking. A mutant is detected by proof rejection or an oracle mismatch.
Smoke timings report median Pruv time divided by median hand Rust time.

## Known differences and proof gaps

- KD-1. Deleted paths sort by UTF-8 byte order in both ports. Lair uses
  JavaScript UTF-16 unit order, which reverses the relative order of
  supplementary characters and BMP characters U+E000–U+FFFF. The judge
  records Lair's order and checks the port against a separate stable byte-order
  spec. All other entries are checked against the pinned Lair behavior.
- LMAPDO-V1 family. The prefix contract pins the index range and exclusion
  flag. The oracle checks existence, shortest matching prefix, and duplicate
  precedence. A proof attempt for the positive singleton case failed when
  looking up a borrowed empty subview as the empty literal. Both
  implementations use the same index check.
- LMAPJR-V2 / LMAPFU-V1 family. The deleted list contract bounds its length
  and returned indices and requires included rows. The empty-set membership
  fact needed to prove a positive singleton result was unavailable.
  LMAPKG-G1 / LMAPKF-C1 also apply to sorting and filter completeness.
- LMAPHE-S1. The hand byte walks use native byte and index types. Pruv byte
  indexing and loop counters use i64.
- Shape (language): the insertion sort in `deleted_list` writes `out[pos]` with
  `replace(inout out[pos], ..)` where hand Rust assigns the element.

## Perf smoke (PC Linux, loaded, 9 rounds, two runs)

Pruv time divided by hand Rust time. Not counted numbers; owed to REMEAS-n.

| Cell | rs/rust | rs/llvm | Row |
| --- | --- | --- | --- |
| `excluded_above` L | 1.01, 1.01 | 3.28, 2.86 | rs/llvm: LGBK-L1 (borrowed map; rs/rust from the same source matches hand). Off the gate. |
| `apply_code` M | 1.07, 0.99 | 1.26, 1.28 | Under 1.5x: smoke only, owed to REMEAS-n. |
| `manifest_counts` L | 1.36, 1.32 | 1.51, 1.45 | LMAPHZ-P1 family: the `forall` over `sizes` runs at entry. Removing only that line from the generated rs/rust gave 0.74 against hand (1.45 with it). The bound is needed to prove the byte sum in range. rs/llvm off the gate. |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | excluded_above-L | 1.011 (1.009-1.014) | over hand in every run |
| rs/rust | apply_code-M | 1.005 (0.987-1.020) | noise band (over median) |
| rs/rust | manifest_counts-L | 1.320 (1.316-1.326) | over hand in every run |
| rs/llvm | excluded_above-L | 2.779 (2.776-2.804) | over hand in every run |
| rs/llvm | apply_code-M | 1.287 (1.285-1.317) | over hand in every run |
| rs/llvm | manifest_counts-L | 1.456 (1.454-1.462) | over hand in every run |

## Perf after GAP-SEAL-1 (PC Linux, 11 rounds, 3 runs, ratio = Pruv / hand, range)

`manifest_counts` now takes a sealed `Manifest` built once by `manifest_new`; the per-call `forall` over `sizes` is gone. Memory is not measured by this harness. Cases 4024/4024 and 4/4 mutants on both back ends.

| cell | rs/rust | rs/llvm |
|---|---|---|
| manifest_counts-L | 0.71-0.74 | 0.84 |
| manifest_new-L (one-time constructor, copies both arrays) | 1.69-1.71 | 1.76-1.83 |
| excluded_above-L | 1.01-1.03 | 2.81-2.87 |
| apply_code-M | 1.29-1.35 | 1.22-1.25 |

`manifest_new` copies the arrays with `copy()` (hand: `to_vec`), a one-time cost that is still over 1.0x (new GAPS row). `excluded_above` and `apply_code` are unchanged by this work and keep LMAPKM-P1.
