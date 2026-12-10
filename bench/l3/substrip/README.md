# Sub-session strip

Port of the pure decisions in Lair commit `dc75b4738`, from
`src/renderer/sub-session-strip.ts`: lines 25–37 (`childIndex`), 40–52
(`attentionIndex`), 60–67 (`worktreeIndex`), 69–72 (`worktreeRecord`), 75–77
(`subRunning`), 80–83 (`mergeableWorktree`) and 86–109 (`chipState`). No Lair
text is committed here: `run.py` cuts those ranges from the pinned source and
asserts each one by line number and sha256 before the Node judge loads them
with stub host dependencies.

| Entry | Decision |
| --- | --- |
| `child_rows(Vec<SessionLink>, parent) -> Vec<usize>` | Indexes, in list order, of the non-temporary sessions whose parent id is `parent`. An empty `parent` gives an empty list, so an empty or absent parent id is never a parent. |
| `answer_kinds(Vec<AttentionRow>, session) -> Option<AnswerKinds>` | Which of plan / question / approval / browser wait the session has. `None` when it has no recognized item or `session` is empty. |
| `worktree_pick(Vec<WorktreeRecord>, Option<id>) -> Option<usize>` | The last record with that id. An absent or empty id finds nothing. |
| `sub_running(SessionStatus, compacting) -> bool` | Running, stopping, or compacting. |
| `mergeable(Option<WorktreeRecord>) -> bool` | A record of kind `Worktree`, inside the root, at stage `Ready`. |
| `chip_state(ChipInput, Option<AnswerKinds>, Option<WorktreeRecord>) -> ChipState` | The chip's dot and text key, in Lair's precedence order. |

The host maps Lair's strings to the enums (any other attention kind is
`None`), maps the three optional counts to `Boolean(n)` (they are only read
for truthiness), supplies `merged?.length ?? 0` as `merged`, supplies
`summary.delegating` to the `DelegPlain` text, and passes an empty list when
the snapshot has no worktrees. It owns the WeakMap caches, snapshots,
localization, DOM, menus and `hasBrowserWait`. Strings are compared as UTF-8;
the judge uses Unicode scalar text representable by Rust strings.

## Running

Use Node 22.15+ with `stripTypeScriptTypes`, Python 3, Rust, and the repo's
Pruv toolchain.

```sh
python3 bench/l3/substrip/run.py
python3 bench/l3/substrip/run.py --only cases
python3 bench/l3/substrip/run.py --only mutants   # --mutants a:b for a slice
python3 bench/l3/substrip/run.py --only structure
python3 bench/l3/substrip/run.py --only perf --rounds 9
```

The pinned source is read with `git show` from `$LAIR_REPO` (default
`~/Projects/lair`). On a machine without that repository pass
`--lair-copy DIR`, a folder holding `src/renderer/sub-session-strip.ts` at the
pin (`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/substrip` makes one).
`--hand-only` compares Node and hand Rust without a Pruv compiler. Set
`PRUVC_RS` to select a compiler. Generated files go under `work/`.

Cases cover the chip precedence grid and mixed counters, missing and empty
ids, Unicode equality, duplicates, seeded random data (`--seed`, `--random`),
and a fixed list: every control character U+0000–U+001F in every id field,
empty and absent parents / sessions / worktree ids, an unrecognized attention
kind, a missing mergeable record, and each status against each precedence arm.
A mutant is killed by a verifier rejection or a difference against Node. The
structure check compares types (with member names) and functions, and per
function the number of loops, ifs, matches, equality tests and pushes.

## Contracts and backend bindings

The child result contract checks index range, strict order, matching parent,
temporary exclusion and completeness. The answer-kinds contract says each set
flag has a matching item, every matching item sets its flag, and `None` means
no recognized item. The worktree contract covers the miss and the last
matching row. Chip results have one exact postcondition per arm with its
precedence guard. `sub_running` and `mergeable` use boolean equality. There
are no caller preconditions.

Both back ends give the same Rust signatures. On rs/llvm the typed entry
builds a host view of each `Vec` of records on every call (one allocation per
call in the three list cells); `chip_state` allocates nothing and loses to the
conversion of its records and enums at the boundary.

## Results

### 2026-12-10, pin dc75b4738 in Rust shape (LMAP-AAX)

Main a1c5587f plus this change.

- Cases (macOS): 12,703 (325 of them fixed) on hand, rs/rust and rs/llvm,
  0 differences from Node.
- Mutants (macOS, rs/rust): 10 of 10 killed — 9 rejected by the verifier;
  `temporary` gets only `verify_unknown`, so it is built with `--no-verify`
  and killed by Node (541 differences).
- Structure against the hand: 0 differences (6 functions, 12 types).
- Perf smoke (PC Linux WSL, one run of 9 alternating rounds, 12,000 calls per
  sample). Ratios are Pruv / hand; allocations and peak heap are per sample.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs | rs/llvm peak heap B |
| --- | ---: | ---: | ---: | ---: |
| chip_state | 1.053x | 1.858x | 0 / 0 | 0 / 0 |
| child_rows, 200 rows | 1.124x | 1.811x | 20600 / 8600 | 8032 / 32 |
| answer_kinds, 200 rows | 1.457x | 2.000x | 12000 / 0 | 9600 / 0 |
| worktree_pick, 200 rows | 1.320x | 2.631x | 12000 / 0 | 11200 / 0 |

rs/rust allocations and peak heap equal the hand code in every cell; max RSS
is within 0.1% everywhere. The losing cells are GAPS LMAPAAX-P1 to P8.
