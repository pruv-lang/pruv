# bench/l3/narration (LMAP-AA, re-ported as LMAP-ACX)

Progress narration: Lair splits an AI reply into body text and the short "› " progress lines it narrates while it
works. This piece ports that split from Lair `src/logic/narration.ts` at commit **dc75b4738** (lines 6-126, `const MARK`
to the end of `stripMarkers`), hand Rust first, then Pruv with the same types and functions.

| file | what |
|---|---|
| `hand/narration.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same fns and types in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`narration.ts`) and the spec copy (`spec.ts`, KD-1 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, mutants, structure check, perf smoke |

Ported: `splitProgress` and `stripMarkers`, and what they use (`isSeparator`, `splitInline`, `scan`, the regex
constants as byte tests). Not ported: `narrationOn`, the Activity/Turn folds after line 126, and `reply-blocks.js`.

## Shapes and entries

- `enum Item { Body(start, end, fenced), Progress(start, end), Hidden }` is Lair's `Item` union with spans into the text.
- `fence` returns `Option<Fence { ch: u8, run: usize, rest: usize }>`; positions are `usize`.
- Entries: `split_progress(text, streaming) -> Split { body: String, progress: Vec<String>, ends_with_progress: bool }`
  and `strip_markers(text) -> String`, on both back ends. Both require `len(text) <= 2^30`.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR holds src/logic/narration.ts at LAIR_COMMIT
```

run.py asserts the judged lines by number and sha256, writes `work/lair/{narration,spec}.ts`, generates the cases
(boundary lines, pinned texts, 3000 random texts of 1..10 lines; each text as stripMarkers, and splitProgress with
streaming off and on) plus 16 fixed boundary texts, and compares every lane with the spec column.

## Results

- Structure: 27 fns and 4 types, hand and root.pruv the same (loops, reservations and pushes per fn too).
- Cases: 9435 (9387 generated, 48 fixed) on rs/rust and rs/llvm: 0 unexplained differences; 752 cases where Lair and
  the spec differ are judged by the spec (KD-1).
- Mutants: 20 of 20 killed (17 by cases, 3 rejected by the verifier: `fence_min3`, `cell_3`, `fence_none`).
  `if gap {` for `if gap && any_text {` is equivalent (a gap line before any text is a leading blank line, trimmed after
  the loop either way) and is not counted.
- Perf smoke (PC Linux, 2026-12-11, 9 alternating rounds, load about 0.1; ratio = Pruv / hand; M = 2000 texts, L = 20000):

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| strip | 0.99 | 0.96 | 0.98 | 1.00 |
| split | 0.96 | 0.96 | 1.00 | 0.99 |

Allocations are equal in every cell and max RSS is within 1%. Peak heap is equal on rs/rust and 1.32x-1.33x on
rs/llvm (the sizes fit a 32 B `Item` element there against 24 B in Rust). Gap rows LMAPACX-P1..P4.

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

- The verifier carries no facts about `Vec<Item>` elements (LMAPE-G6), so `join_lines` and `progress_of` guard every
  slice with runtime checks that always hold (`span_ok` + `is_char_boundary`), and `join_lines` has a room test before
  each push and on the capacity sum; the hand does not need them.
- A `str` byte reads as `i64` in Pruv, so the helpers that take a `u8` are called with `u8(t[i])`.
