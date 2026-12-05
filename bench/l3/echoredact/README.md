# LMAP-CM: echo redact: `redactCommandEcho`, `PRECHECK_TIMEOUT_MS`, `SHELL_DIAGNOSTIC` (Lair @ f5eacd9d)

Lair's schedule precheck runs one shell command and shows its output; when the command has a syntax error the shell
prints the command text back. `redactCommandEcho` hides that echo: it drops the shell's own diagnostic lines, then
replaces a short trimmed command with `…` or drops every line holding a long one. Callers (context only): the precheck
runner in `schedule-precheck.ts`, which keeps the child process, the time limit and the secret masking.

Hand Rust came first (`hand/echoredact.rs`). Pruv follows with the same 14 fns in the same order (`root.pruv`; the
hand's private `find_byte` is the `memchr` wrapper the Pruv builtin `find_byte` stands for). The judge is Node running
the Lair lines themselves.

## Pieces (Lair commit f5eacd9d)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| schedule-precheck.ts 8 | `export const PRECHECK_TIMEOUT_MS = 60_000` | `precheck_timeout_ms() -> i64` (a fn: `pub const` is not exported, LMAPAL-G2) |
| local-command.ts 27 | `SHELL_DIAGNOSTIC = /^\s*(?:-?(?:\/[^\s:]*\/)?(?:ba\|z\|da\|k\|mk\|fi\|tc\|c)?sh\|\(eval\))(?:\[\d+\])?:/` | `shell_diagnostic_line(line: str) -> bool`, a hand byte matcher (no regex engine, in hand too): `skip_space`, `shell_name_end`, `colon_tail` |
| schedule-precheck.ts 15 | `redactCommandEcho(text, command)` | `redact_command_echo(text: str, command: str) -> String` |
| 17 | `text.split('\n').filter(line => !SHELL_DIAGNOSTIC.test(line)).join('\n')` | `drop_diagnostic_lines`: one pass over line ranges into one builder |
| 18 | `command.trim()` | `skip_space` + `trim_end`: a borrowed range of `command` (`subview`, no copy) |
| 19 | `if (!needle \|\| !text.includes(needle)) return text` | `a == e` → the filtered text; `find_in` (memchr on the first byte + byte compare) < 0 → the filtered text, moved out (`take`) |
| 20 | `if (needle.length < 12) return text.split(needle).join('…')` | `utf16_units(needle) < 12` → `replace_all`: left to right, non-overlapping, one builder |
| 21 | `text.split('\n').filter(line => !line.includes(needle)).join('\n')` | `drop_lines_with`: one pass over line ranges, `find_in` inside each line |

Not ported: the rest of `local-command.ts` (child process, promises, environment) and the rest of `schedule-precheck.ts`.

Port notes:
- **Unit choice.** `needle.length` counts UTF-16 units. The port counts them from the UTF-8 bytes (`utf16_units`):
  one per lead byte (`< 128` or `>= 192`), one more per 4-byte lead (`>= 240`, an astral char is a surrogate pair). So
  `aaaaaaaaaaa` (11) and `😀😀😀😀😀a` (11) are replaced, `😀😀😀😀😀😀` (12) and `가` ×12 (12, 36 bytes) drop lines.
- **White space.** `\s` in the regex and `trim()` use the same JS set: U+0009-000D, U+0020, U+00A0, U+1680,
  U+2000-200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF. Both hand and Pruv match exactly that set in UTF-8
  (`space_len`, as LMAP-AZ diagredact), so there is no KD for white space. Near misses (U+0085, U+180E, U+200B, U+2060,
  ...) are cases.
- **The regex.** After `\s*` the next char is never white space, so the run is taken whole; `-?` is taken when there.
  The name `(?:ba|z|da|k|mk|fi|tc|c)?sh` is deterministic (no prefix starts with `s`). Only the path group
  `/[^\s:]*/` can end at several places: every `/` of the `[^\s:]` run after the first `/` is tried (linear in the line).
  `\d` is ASCII.
- **Joins.** `split('\n')` keeps empty lines, so both line passes use a `first` flag: an empty kept line still costs
  its `\n`. A text that ends in `\n` keeps its empty last line.
- **find_in boundary checks.** A match also checks `is_char_boundary` at both ends. That always holds for valid UTF-8
  (the needle is whole chars), so behaviour is unchanged; it is there so the verifier knows the match can be cut out
  with `subview`. The hand has the same two checks.
- **Multi-line commands.** The needle may hold `\n`. The filtered text is built first (owned `String`), then searched,
  the same order as the TS.

Contracts (root.pruv) pin boundary values, not just bounds: `space_len` is 1 on ASCII white space and 0 on other ASCII;
`skip_space` stays put on a non-space ASCII byte; `shell_name_end` is `p + 2` on `sh`; `colon_tail` is true on `:` and
true only if a `:` follows; `shell_diagnostic_line` is true on `sh:`, false on lines under 3 bytes and true only if the
line holds a `:`; `trim_end` moves past a non-space ASCII start; `utf16_units` is the byte length on ASCII; `find_in`
returns a match inside the range whose bytes equal the needle, cut on char boundaries; the line passes do not grow the
text and keep an empty text empty; `redact_needle` keeps the length when the text is shorter than the needle; the entry
at most triples the text (`…` is 3 bytes) and keeps an empty text empty.

## Run

```
python3 bench/l3/echoredact/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/echoredact/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/echoredact/run.py --only perf      # smoke cells M and L vs hand (11 rounds)
```

`cases` needs Node 26 and the Lair checkout (`git show f5eacd9d:<file>`), or `--lair-copy DIR` holding
`src/backend/schedule-precheck.ts` and `src/backend/automation/local-command.ts` at that commit. The compiler is
`PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go to `work/`, which is ignored. Every run also checks the
structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 10 lines in 3 ranges (local-command.ts 27, schedule-precheck.ts 8 and 15-22). Each range is
asserted against the file at f5eacd9d by line number, first line and sha256 prefix (LMAP-O). The import of
schedule-precheck.ts line 1 is not copied: line 27 defines `SHELL_DIAGNOSTIC` in the copy itself.

Case kinds: T (`PRECHECK_TIMEOUT_MS`), D (`SHELL_DIAGNOSTIC.test(line)`), R (text, command → result). A text is `-` for
`''`, else the hex of its UTF-8 bytes. D cases: every shell name (sh, bash, zsh, dash, ksh, mksh, fish, tcsh, csh) and
22 near misses × 14 tails (`:`, `[pid]:`, `[]:`, `[a]:`, ` :`, none, ...), with and without a login `-`; 11 paths
(`/`, `/bin/`, `//`, a space or `:` inside, emoji, no-break space) × 5 names × 4 tails; `(eval)` and near misses; every
JS white space and 10 near misses as lead and inside. R cases: short, 12-unit edge, long and multi-line needles × 9
paddings (none, space, tab, newline, U+3000, U+FEFF, mixed, U+0085, U+200B) × texts holding the needle (alone, echoed
in diagnostic lines, doubled, cut short, upper case, empty lines); empty and white-space-only commands; then random
cases (seed 1, 4000).

Perf cells (smoke): `redact_command_echo` over shell output built from diagnostic lines of every shell form, near
misses, plain output and lines echoing the needles, with a short (10 units), a long (47), an absent and an empty
command. M is 100 lines ×2000, L is 10,000 lines ×20.

## Results (2026-12-05)

- Structure: 14 fns, same names in the same order.
- Cases (PC Linux lane): 9436 (T 1, D 2741, R 6694). rs/rust 0 and rs/llvm 0 unexplained differences. Judge results:
  R shorter 3133, R same 2973, R longer 588; D false 2372, D true 369.
- Mutants (rs/rust, PC Linux lane): 30/30 killed: 26 detected by the cases, 4 rejected by the contracts (timeout,
  ws_vt, trim_end_char, dash_twice). Two first drafts were equivalent mutants and were replaced (an `end` reorder in
  `trim_end`; a `>= 194` lead in `utf16_units`, since 192/193 never occur in UTF-8).
- Perf: smoke, loaded (Mac, load average 59; smoke only, counted in REMEAS-n). Median ns over 11 rounds, ratio = Pruv /
  hand, allocations equal in every cell. Every ratio is under 1.5.

| back end | cell | Pruv ns | hand ns | ratio |
|---|---|---|---|---|
| rs/rust | short L | 3491291 | 4369458 | 0.80 |
| rs/rust | long L | 4006250 | 4276583 | 0.94 |
| rs/rust | absent L | 7448041 | 10833917 | 0.69 |
| rs/rust | empty L | 2821666 | 10372958 | 0.27 |
| rs/rust | short M | 2955084 | 3791792 | 0.78 |
| rs/rust | long M | 3330709 | 4270167 | 0.78 |
| rs/rust | absent M | 3686958 | 3614583 | 1.02 |
| rs/rust | empty M | 3713250 | 3181959 | 1.17 |
| rs/llvm | short L | 4750916 | 4774500 | 0.99 |
| rs/llvm | long L | 10093666 | 13593833 | 0.74 |
| rs/llvm | absent L | 12055292 | 8250000 | 1.46 |
| rs/llvm | empty L | 7869208 | 7847000 | 1.00 |
| rs/llvm | short M | 3041541 | 3643875 | 0.83 |
| rs/llvm | long M | 3734959 | 4121250 | 0.91 |
| rs/llvm | absent M | 2909125 | 3411333 | 0.85 |
| rs/llvm | empty M | 3577791 | 4772041 | 0.75 |

## TS behaviour rows (intent / bug / accident)

| row | TS behaviour | class | port |
|---|---|---|---|
| B1 | Diagnostic lines go before the needle check, even when the command is empty | intent (line 16 comment: the shell's own lines may echo the command) | same |
| B2 | `\s*` lead: indented output lines such as `  sh: x` are also dropped | intent (the regex anchors on `^\s*`) | same |
| B3 | Short needles are replaced everywhere, also inside other words (`ls` in `false`) | intent (doc comment: under 12 chars only replace) | same |
| B4 | A multi-line command of 12+ units is never inside one line, so line 21 drops nothing and the echo stays | accident (line 19 tests the whole text, line 21 each line) | same, judged: no KD |
| B5 | `needle.length` counts UTF-16 units, so an emoji counts 2 | accident of JS strings | same (Unit choice) |

KD rows: none. Every case matches the judge on both back ends.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.9-2.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | absent cell=L | 0.861 (0.856-0.865) | at or under hand |
| rs/rust | empty cell=L | 0.843 (0.814-0.868) | at or under hand |
| rs/rust | long cell=L | 0.862 (0.851-0.878) | at or under hand |
| rs/rust | short cell=L | 0.883 (0.874-0.891) | at or under hand |
| rs/rust | absent cell=M | 0.760 (0.756-0.771) | at or under hand |
| rs/rust | empty cell=M | 0.739 (0.713-0.750) | at or under hand |
| rs/rust | long cell=M | 0.757 (0.746-0.771) | at or under hand |
| rs/rust | short cell=M | 0.778 (0.729-0.800) | at or under hand |
| rs/llvm | absent cell=L | 0.950 (0.940-0.956) | at or under hand |
| rs/llvm | empty cell=L | 0.951 (0.943-0.986) | at or under hand |
| rs/llvm | long cell=L | 0.965 (0.956-0.996) | at or under hand |
| rs/llvm | short cell=L | 0.960 (0.953-0.961) | at or under hand |
| rs/llvm | absent cell=M | 0.934 (0.929-0.972) | at or under hand |
| rs/llvm | empty cell=M | 0.906 (0.886-0.933) | at or under hand |
| rs/llvm | long cell=M | 0.941 (0.924-0.956) | at or under hand |
| rs/llvm | short cell=M | 0.911 (0.864-0.920) | at or under hand |
