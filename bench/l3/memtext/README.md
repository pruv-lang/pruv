# LMAP-R memtext: memory and plan text

Four `string -> string | undefined/null` text cuts from Lair commit **657ef63e** (read only), each a real
`str -> Option<String>` host entry (R-6f-8):

| TS piece (Lair `src/…` at 657ef63e) | Rust / Pruv |
|---|---|
| `backend/migrate/other-tool-memory.ts` `sectionOf` (line 162, uses `LINE_BREAK` line 26) | `section_of(text, title)` |
| `shared/common-memory.ts` `normalizeMemoryText` (16) | `normalize_memory_text(text)` |
| `backend/plan-files.ts` `lastPlanBlock` (43) | `last_plan_block(reply)` |
| `desktop/update/registrations.ts` `execToken` (23) | `exec_token(path)` |

Files: `hand/memtext.rs` is the hand Rust (written first); `root.pruv` is the Pruv port with the same shape; `judge.mjs`
is the Node judge; `harness.rs` runs hand and Pruv side by side; `run.py` does the rest. `work/` is scratch (ignored).

## How to run

```
python3 bench/l3/memtext/run.py --only cases      # boundary + 4000 random cases per piece, judged by Node, both back ends
python3 bench/l3/memtext/run.py --only mutants    # 14 mutants of root.pruv
python3 bench/l3/memtext/run.py --only perf --rounds 21   # M (1e4 bytes) / L (1e6 bytes) vs hand
```

`run.py` takes the four files with `git show 657ef63e:<path>` from `/Users/spica4345/Projects/lair`. It asserts that each
judged TS block appears exactly once, so a moved or edited line stops the run. On a lane without the Lair repo, pass
`--lair-copy DIR` with the four files under `DIR/src/`. The compiler is `$PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`.

## Judge and known differences

The port reads `str` as bytes. Every regex is a byte loop. Whitespace is the ASCII part of JS `\s` / `trim()` (TAB LF VT
FF CR SPACE). `normalize` also keeps U+2028 / U+2029, which are its line breaks. Case folding is ASCII A-Z.

`judge.mjs` loads three modules that `run.py` builds from the exact lines:

- `memtext.ts`: the lines as written.
- `memtext_spec.ts`: the port's rules. `.trim()` → ASCII trim (7 places), `.toLowerCase()` → ASCII lower (2 places), and
  the two `\s` classes → their ASCII part.
- `memtext_mixed.ts`: only the trim / `\s` edits, which separates KD-1 from KD-2.

A Pruv answer must equal the hand answer and the spec answer. Where TS differs from the spec, the case is a known
difference with these labels:

| Row | TS behaviour | Class | Port (spec judge) |
|---|---|---|---|
| KD-1 | `\s` and `trim()` are Unicode whitespace (NBSP, U+1680, U+2000-200A, U+202F, U+205F, U+3000, BOM, and U+2028/2029 outside `normalize`) | accident (the intent is "blank / surrounding space"; memory files, plan replies and exec paths are ASCII-spaced) | ASCII whitespace only |
| KD-2 | `sectionOf` matches titles with Unicode `toLowerCase()` (`É`=`é`, `İ`→`i̇`, …) | accident (the intent is a case-insensitive English heading match) | ASCII A-Z folded, compared in place (no lowered copies) |

Intent, matched exactly: the level-2 section and its stop at the next heading of level ≤ 2; levels 1-6 need a space or tab
after the `#`s; trailing `#`s are stripped; lines split at CRLF, CR and LF and are joined with LF; a whitespace run holding a
line break becomes one space; C0/DEL/C1 controls are dropped after that join; empty → undefined; the last non-blank lazy
`<plan>` block wins; `"` `` ` `` `$` `\` `%` CR LF reject the exec path; reserved characters make it quoted.

The port also matches these accidents of TS. They are not KD rows:

- `normalize` joins breaks before it drops controls, so in `a \u0007\n b` the BEL splits the run and the result is
  `a  b` with two spaces.
- A heading of level 7 or more is body text.

No TS bug was found. KD-1 and KD-2 are the chosen accidents.

## Results (this commit, pruvc-rs from merge a7180cb8)

- **Cases.** 16111 cases (seed 1: fixed boundaries plus 4000 random per piece). Unexplained differences: **0 on rs/rust,
  0 on rs/llvm**. Known differences: KD-1/M 1771, KD-1/S 354, KD-1/E 89, KD-1/P 53, KD-2/S 32, KD-1+2/S 4. On ASCII
  input, TS, spec and mixed agree (asserted).
- **rs/llvm.** Every Pruv cell waits on L-LG11. The exact error is `codegen/unsupported_type` "host entry
  crate::section_of has owned collections in its signature, which have no C ABI". The hand lane still runs.
- **Mutants.** 14 of 14 killed: 11 detected by cases and 3 rejected by the verifier (`plan_overlap` and `exec_allow_pct`
  by `invariant_preserved`, `exec_no_quote_end` by `ensures`).
  - The first draft had a `section_level7` mutant (`level <= 7`). It is equivalent, because a level-7 heading is body text
    either way. It was replaced by `section_level1_body`.
- **Contracts.** They are not true of an always-None or always-error answer:
  - `exec_token`: None exactly when a bad byte is present; the quoted length is `len+2` exactly when a reserved byte is present.
  - `normalize`: an empty input gives None; a result is 1..len bytes.
  - `last_plan_block`: input under 14 bytes gives None; a result has length ≥ 1 and is at least 13 bytes shorter than the reply.
  - `section_of`: empty text gives None; a result is no longer than the text.
- **Proof weakness.** `section_of` and `normalize` do not state which section or which text they return. The case judge
  and the mutants cover that, not the contracts.
- **LG-24 not hit.** There is no `is_char_boundary` guard in the port. Every `subview` cut is proved to be a char boundary
  from R-6b-5 (after an ASCII byte) and R-6b-5a (UTF-8 validity, after U+2028/2029). The inner loop of `join_breaks`
  carries `is_char_boundary(text, j)`.
- **Length bounds.** Each entry has `requires len <= 2^39`, so the catalog `len(s) + len(t) <= 2^40` push preconditions
  hold. The output-length invariants:
  - `section_of`: `lines > 0 ==> len(out) + 1 <= a`.
  - `join_breaks` / `drop_controls`: `len(out) <= start`.

## Structure vs hand: 0 differences

Same functions, loops and allocations, one for one:

| Function | Hand | Pruv (generated Rust) |
|---|---|---|
| helpers `is_ws`, `trim_start`, `trim_end`, `same_byte`, `same_folded`, `ws_width`, `is_break`, `control_width`, `exec_bad`, `exec_reserved` | byte loops / predicates | same, inlined |
| `section_of` | one line scan, `push('\n')` + `push_str(&text[a..b])` | same (`out.push('\n')`, `push_str` of a borrowed `subview`) |
| `join_breaks`, `drop_controls` | `with_capacity(n)`, push borrowed runs | same |
| `normalize_memory_text` | 3 allocations: joined, clean, result | 3 allocations: `string_into_str(move …)` hands each String over without a copy |
| `last_plan_block` | lazy scan, keep the last range, one exact allocation | same (`eq_range` for the tag compare) |
| `exec_token` | `String::from` or `with_capacity(len+2)` + quotes | same |

The remaining guards are from the catalog, not the shape: one length check at each entry, and the `push_str`
`len(s)+len(t) <= 2^40` check per push.

## Perf (PC Linux lane, rs/rust, median ns, ratio = Pruv / hand)

| Piece | M (1e4 bytes, 21 rounds) | L (1e6 bytes, 21 rounds) | Allocs per round |
|---|---|---|---|
| exec | 0.976 | 0.960 | equal (259 / 25473) |
| normalize | 1.124 (1.020 at 201 rounds) | 0.919 | 3 / 3 |
| plan | 0.925 | 0.844 | 1 / 1 |
| section | 0.921 | 0.967 | 4 / 0 (equal) |

The first run had `string_to_str` copies (5 allocations vs 3, normalize 1.10x / 1.09x). They became `string_into_str`.
At 21 rounds the M normalize cell (≈15 µs) is noisy; at 201 rounds it is 1.02x. rs/llvm perf waits (L-LG11).
