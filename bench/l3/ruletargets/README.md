# LMAP-AG: rule target files (bench/l3/ruletargets)

Port of Lair `src/backend/migrate/rule-targets.ts` (whole file) at Lair commit **657ef63e** (SHA-256 of the file
`8c3a88e5...cf31a`, asserted by run.py): `targetsFor` (56), `linkTargetOf` (101), `bridgeSourceOf` (107), `claudeFileOf`
(40), `linkLineOf` (45), `hasAgentsLink` (133), with `existsOf` (37) and `outsideFences` (112).

## Pieces

| file | what |
|---|---|
| `hand/targets.rs` | hand Rust, written first; same behaviour as the TS |
| `root.pruv` | the Pruv port, same shape as the hand Rust; contracts pin the code ranges, `has_engine` / `any_but_override` as exists, `add` keeps `body` a set of codes 1..5, `link_line_of` lengths, `indent_end` / `run_len` / `line_end` ranges |
| `judge.mjs` | Node output judge: imports run.py's Lair copy (exact lines 6-138, type-only imports 3-4 replaced by string aliases) |
| `harness.rs` | `cases <file>` prints `<hand>|<pruv>` per case; `perf <rounds> <n>` |
| `run.py` | generated cases, both back ends, the rs/llvm refusal check, mutants, perf |

Codes (LMAPK-N2): engines claude 1, codex 2, grok 3, opencode 4, qwen 5; TargetRel AGENTS.md 1, AGENTS.override.md 2,
CLAUDE.md 3, .claude/CLAUDE.md 4, QWEN.md 5 (0 = undefined); role body 1, link 2; RuleWriteAction create 1 .. strip 6;
RuleNoteCode index + 1 (link-unknown 9); `opencodeAbove` 0 absent, 1 agents, 2 claude. Optional `qwen` / `claudeLocal`
are `=== true` -> bool. `Set<TargetRel>` (insertion order) is a `Vec<i64>` with a contains check before each push.
`TargetFile.line` is always `linkLineOf(rel)` when present: the port carries `has_line` and the judge compares the text
through the `link_line_of` entry.

`hasAgentsLink`: the dynamic RegExps are byte loops. Lines split on CR / LF / CRLF; a fence opens on `^ {0,3}(`{3,}|~{3,})`
and closes on `^ {0,3}<ch>{size,}[ \t]*$`; inline code `` `[^`\n]*` `` is removed (joining its neighbours); the link is `@`
at the start or after a byte not in ASCII `[\w@/.-]`, then `AGENTS.md` (`./` optional for CLAUDE.md, `../` for
.claude/CLAUDE.md), then the end or a byte not in `[\w.-]`. `\w` has no `u` flag, so it is ASCII and the byte loop is
exact: a non-ASCII char before `@` (including U+2028, where the `m` flag's `^` also matches) is a byte >= 0x80, which the
class also admits.

## Behaviour split

- intent: everything in the TS doc comment (body / link choice per engine set, Qwen after the rest, OpenCode reading
  CLAUDE.md only without an AGENTS.md, Grok picking one file it reads).
- bug: none found.
- accident (kept, judged as is): an engine listed twice or in any order gives the same plan (Set + `includes`);
  `declaringRel` other than the two exact names gives false; removing inline code concatenates its neighbours, so
  ``a`x`@AGENTS.md`` reads `a@AGENTS.md` (no link). The port keeps all of these.
- known differences: none.

## Gaps

- **LG-27 (LLVM half)**: on rs/llvm the `targets_for` entry (a struct holding `Vec<i64>` / `Vec<TargetFile>` as param and
  result) is refused: `host entry crate::targets_for has owned collections in its signature, which have no C ABI`.
  run.py checks that exact error, then builds an llvm copy where `targets_for` is a module fn and the flat driver
  `targets_for_codes` (`[n, (rel, role, action, has_line) * n, notes...]`, LMAPK-N2) is the entry. rs/rust calls
  `targets_for` directly.
- **LG-28** (R-6e-17): a `Vec` passed to a `[i64]` param is refused on rs/llvm, so the scans take `Vec<i64>` in both the
  port and the hand Rust (`&Vec<i64>`).
- `vec_reserve::<TargetFile>` needs the Rust backend: `files` grows from empty in both (hand `Vec::new()`).

## Run

```
python3 bench/l3/ruletargets/run.py                  # cases + mutants + perf
python3 bench/l3/ruletargets/run.py --only cases     # judge both back ends
python3 bench/l3/ruletargets/run.py --only hand      # judge the hand Rust only (no compiler)
python3 bench/l3/ruletargets/run.py --lair-copy DIR  # DIR holds src/backend/migrate/rule-targets.ts at 657ef63e
```

## Results

PC Linux lane (WSL pruv-ubuntu), 2026-12-04, branch lair/pc-b32b7ee1 with d199 + faa3 merged:

- cases: 136153 judged (every engine subset x 432 fact shapes x 8 flag sets, L / B / C over all facts, N, K link x fence x
  declaring-rel grid, 4000 random): rs/rust 0 unexplained, rs/llvm 0 unexplained (after the checked LG-27 refusal), 0 wait.
  The hand Rust alone (`--only hand`) is also 0.
- mutants 11/11 killed: 9 by the judge (override_first, linked_off, grok_body, qwen_md, above_claude, fence_size, code_nl,
  before_slash, after_dot), 2 by the contracts at verify (fence_four: `indent_end` ensures; bridge_nested:
  `bridge_source_of` ensures). Dropping only `link == 0` from the Grok branch is an equivalent mutant (a link needs codex
  without the override, so body already holds AGENTS.md) and is not counted.
- structure diff vs hand: 0 (same functions in the same order, same loops, same allocation spots).
- perf (REPORT-2, 2026-12-08: PC Linux WSL, --release, median of 9 rounds, hand / Pruv alternating; ratio Pruv / hand):

| back end | cell | n | Pruv ns | hand ns | ratio | allocs Pruv/hand |
|---|---|---|---|---|---|---|
| rs/rust | link | 2000 (63 KB) | 46317 | 47998 | 0.965 | 2/2 |
| rs/rust | targets | 2000 | 111519 | 101568 | 1.098 | 5695/5695 |
| rs/rust | link | 200000 (6.5 MB) | 4600559 | 4935552 | 0.932 | 2/2 |
| rs/rust | targets | 200000 | 12181642 | 12353674 | 0.986 | 569805/569805 |
| rs/llvm | link | 2000 | 55407 | 55751 | 0.994 | 2/2 |
| rs/llvm | targets | 2000 | 137978 | 188183 | 0.733 | 10588/10588 |
| rs/llvm | link | 200000 | 5530360 | 5759472 | 0.960 | 2/2 |
| rs/llvm | targets | 200000 | 15278682 | 18781829 | 0.813 | 1065342/1065342 |

  LMAPAG-G2 closed (REPORT-2): `has_agents_link` lends `fenced` to `strip_code` and walks `visible` directly (R-6d-3),
  so the two `string_to_str` copies are gone and link allocates 2/2 like hand Rust. targets M rs/rust 1.098x is the
  unchanged entry (GAPS REPORT2-P7). rs/llvm targets lanes both go through the flat driver.
