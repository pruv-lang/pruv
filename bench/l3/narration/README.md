# bench/l3/narration (LMAP-AA)

Progress narration: Lair splits an AI reply into body text and the short "› " progress lines it narrates while it
works. This piece ports that split from Lair `src/logic/narration.ts` at commit **657ef63e** (lines 6..126, `const MARK`
to the end of `stripMarkers`), hand Rust first, then Pruv in the same structure.

| file | what |
|---|---|
| `hand/narration.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, same fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`narration.ts`) and the spec copy (`spec.ts`, KD-1 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, mutants, structure check, perf |

Ported: `splitProgress` (one entry per field: `split_progress_body` → String, `split_progress_progress` → bare
`Vec<String>`, `split_progress_ends` → bool), `stripMarkers`, and what they use (`isSeparator`, `splitInline`, `scan`,
the regex constants as byte tests). Not ported: `narrationOn`, the Activity/Turn folds after line 126, and
`reply-blocks.js`.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/logic/narration.ts at 657ef63e
# PC Linux lane (cases, mutants; perf stays on the Mac):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'python3 bench/l3/narration/run.py --only mutants --lair-copy <copy inside the tree>'
```

run.py asserts the 121 judged lines occur once, contiguous, in the Lair file, writes `work/lair/{narration,spec}.ts`,
generates the cases (≈80 boundary lines, ≈40 pinned texts, 3000 random texts of 1..10 lines; each text as stripMarkers,
and body / ends / progress with streaming off and on) and compares every lane with the spec column.

## Results (2026-12-04)

- Structure: 25 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases: 21903 (seed 1) on rs/rust and rs/llvm: **0 unexplained differences**; 836 cases where Lair and the spec differ
  are judged by the spec (KD-1). The hand alone was 0 against the spec before the Pruv port existed.
- rs/llvm: `split_progress_progress` waits (LG-27: a bare `Vec<String>` entry result is rs/rust only). run.py asserts
  the exact refusal `unsupported_type: host entry crate::split_progress_progress has owned collections in its
  signature, which have no C ABI`, compiles the file above the ENTRIES line, and counts those 6258 cells as waiting.
  The String entries return `PruvOwned<u8>` there (the harness reads `.as_slice()`).
- Mutants (PC Linux lane, rs/rust): 17/17 — 15 detected by cases, 2 rejected by the verifier (`fence_min3`, `cell_3`,
  ensures). `if gap {` for `if gap && any_text {` is equivalent (a gap line before any text is a leading blank line,
  trimmed after the loop either way) and is not counted.
- Perf (Mac, load 4-30, 9 rounds, median; Pruv / hand, allocations equal in every lane):

| lane | rs/rust M (n=2000) | rs/rust L (n=20000) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| strip | 0.942 | 0.941 | 0.700 (noisy hand) | 0.955 |
| body | 0.973 | 1.057 | 0.971 | 0.959 |
| ends | 0.915 | 0.939 | 0.884 | 0.881 |
| progress | 0.919 | 0.890 | waits (LG-27) | waits |

## Rules

Intent (ported as is): progress lines ("› " at line start, and inline pieces after `[.!?。…] › `) leave the body;
fences (``` / ~~~, length ≥ 3, closer at least as long with nothing after), tables (a `|` line next to a separator
row, and the rows after it), indented / quote / list lines stay body; blank lines touching a progress line go; one
empty line marks a removed progress line between two body parts; outside fences a blank run keeps two; a lone `›` as
the last line while streaming is hidden.

Accident (kept, Lair's behaviour): `endsWithProgress` counts a progress piece with empty text (`"› "`, `"a. › "`)
although `progress` drops it.

Bug: none found.

| KD | Lair | port | judged by |
|---|---|---|---|
| KD-1 | `trim()` and `\s` are Unicode white space (NBSP, U+3000, U+FEFF, U+2028, …) | ASCII 9..13 and 32 | spec.ts (`T()` and the SEPARATOR_CELL class) |

## Gaps and guards

- LG-27: bare `Vec<String>` entry result is rs/rust only; on rs/llvm the progress entry waits (asserted refusal).
- The verifier carries no facts about `Vec<Item>` elements, so `join_lines`, `body_of` and `progress_of` guard every
  slice with runtime checks that always hold (`span_ok` + `is_char_boundary`, and a room test before each push) —
  LMAPE-G6 style. Entries require `len(text) <= 2^30` so offsets and capacities stay far from i64 / 2^40 limits.
- Enum items are i64 kind constants (`BODY`, `FENCED`, `PROGRESS`, `HIDDEN`) to stay off the enum-in-Vec rows
  (LMAPD-G1/G5); the hand uses the same constants to keep the structure equal.
