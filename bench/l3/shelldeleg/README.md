# bench/l3/shelldeleg (LMAP-AJ / LMAP-ACY / LMAP-ACZ)

Shell delegation check: Lair looks at a shell command an AI is about to run and tells whether it starts a registered
delegation script or an engine CLI model run (`claude -p`, `codex exec`, `grok -p`, ...), through wrappers (`env`,
`sudo`, `timeout`, `xargs`, ...), interpreters (`sh -c`, `eval`, `cmd /c`, `pwsh -Command`), command substitution,
heredocs / here-strings and Windows launchers. This piece ports Lair `src/backend/shell-delegation-check.ts` at commit
**dc75b4738** (the whole file, 427 lines; lines 30..427 are judged: `ShellDelegationHit`, `shellScriptKey`,
`configureShellScripts`, `shellScripts`, `shellDelegationTarget`, `shellDelegationMark` and their helpers), hand Rust
first, then Pruv in the same structure.

| file | what |
|---|---|
| `hand/shelldeleg.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 89 fns and 8 types in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`shelldeleg.ts`) and the spec copy (`spec.ts`, KD-1/KD-2 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, mutants, structure check, perf |

## Entries and contract

The TS keeps the registered scripts in a module `Map` that `configureShellScripts` fills. The port has no module
state: the caller keeps the key list and passes it to every check (`keys: Vec<String>`, LG-28: a `Vec<String>` param,
not a slice).

| TS | Pruv entry | result |
|---|---|---|
| `shellScriptKey(name)` | `shell_script_key(name)` | String |
| `configureShellScripts(names)` | `configure_shell_scripts(names)` | the keys (lowercase, extension cut, first one of a key wins) |
| `shellScripts()` | `shell_scripts(names)` | the kept names (trimmed, as written) |
| `shellDelegationTarget(src, platform)` | `shell_delegation_target(src, windows, keys)` | `Option<Hit>` (`Hit { name, kind: HitKind }`, `ShellDelegationHit`) |
| `shellDelegationMark(src, platform)` | `shell_delegation_mark(src, windows, keys)` | `Option<String>` |

Entries require `len(source) <= 2^30` (MAX_TEXT). `windows` is the TS `platform === 'win32'`. The key list binds as
`&Vec<String>` on rs/rust and `&[String]` on rs/llvm (K14G2-S1). Kinds, engines and wrappers are enums
(`HitKind`, `Engine`, `Wrapper`), "no result" is `Option`, positions and counts are `usize`, bytes `u8`; the judge's
kind numbers exist only in `harness.rs`.

Where Pruv is spelled differently from the hand because the language asks for it:

- `shell_delegation_mark` writes `Some(h) => return Some(move h.name)` (FOLLOW-33, after GAPFIX-33); the hand
  writes `.map(|h| h.name)`.
- LMAPPLAN176-G1: `Engine` is passed by value (the hand does the same).
- No `if let` / let-else: `match` statements.
- A `str` indexed by a literal gives `i64`, so such a byte is read through a `usize` variable.
- `Vec<String>` elements: see "Gaps and guards" (LMAPE-G6).

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/shell-delegation-check.ts at the pin
```

run.py cuts the judged lines by number and asserts their sha256, writes `work/lair/{shelldeleg,spec}.ts` (the spec
edits are keyed by JS syntax; hit counts asserted: 18 `\s` outside `[\s\S]`, 1 `trim()`, 3 `toLowerCase()`), generates the cases and
compares every lane with the spec column. Cases: 249 boundary texts (engine options and manage words, wrappers and
their value options, env -S escapes and quoting, interpreters, eval, substitutions to depth 4, heredocs and here-strings,
function definitions, comments, Windows launchers / cmd / pwsh / backtick escapes, Unicode and line separators), 9 pinned
(text, keys) pairs, 3000 random texts (seed 1); each text as target and mark, Linux and Windows, with 9 key lists
(empty, mixed case and extensions, blanks, NBSP, non-ASCII); plus key / shellScripts / configured-key cases.
Fixed cases (`FIXED_TEXTS` x `FIXED_KEYS`): empty and blank texts, `sh -c` nested to depth 3 (seen) and 4 (not seen),
unclosed `$(` / backtick / quote, quoted and unquoted heredocs with a substitution, here-strings, both function forms,
`env -S`, Windows `&` / `cmd /c` / `pwsh -Command` / backtick escape; with an empty, a one-element and a blanks-only
key list.

## Results (LMAP-ACZ, 2026-12-11, PC Linux)

- Structure: 89 fns and 8 types in root.pruv and hand, same names and members in the same order (diff 0).
- Cases: 13623 (seed 1, 346 of them fixed) on rs/rust and on rs/llvm: **0 unexplained differences**. 77 cases where
  Lair and the spec differ are judged by the spec (T, M: Unicode white space; K, C, D: non-ASCII case and NBSP trim).
- Mutants (rs/rust): 19/19 — 17 detected by cases, 2 rejected by the verifier (`lower_off`: ensures, `nest-end`:
  range obligation). `-S` in the env value-option list is dead in the TS too (env -S is taken before the option skip),
  so its mutant is equivalent and was replaced by `env_u`.

FOLLOW-33 (2026-12-11, Mac; the match-binder workaround removed): structure diff 0, the same 13623 cases on rs/rust
and rs/llvm with 0 unexplained differences, mutants 19/19. Perf smoke before and after on the same machine is the same
within noise (mark M / L: rs/rust 1.059 / 1.050 → 1.053 / 1.053, rs/llvm 1.129 / 1.131 → 1.125 / 1.107); allocations,
peak heap and max RSS are unchanged.

## Perf

Smoke only (9 alternating rounds, median, Pruv / hand; M = 2000 texts, L = 20000; each text is 1..6 of 16 commands
joined by `; && | \n`, keys `my-delegate.sh`, `run.cmd`; inputs built outside the timed loop). Max RSS is 1.000x in
every cell.

| lane (time / peak heap) | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| key | 0.960 / 1.000 | 0.965 / 1.000 | 0.903 / 1.000 | 0.878 / 1.000 |
| target (Linux) | 1.079 / 1.003 | 1.089 / 1.005 | 1.124 / 5.726 | 1.101 / 6.527 |
| target (Windows) | 1.093 / 1.003 | 1.127 / 1.002 | 1.270 / 5.777 | 1.231 / 4.996 |
| mark | 1.086 / 1.002 | 1.069 / 1.004 | 1.159 / 5.366 | 1.100 / 5.952 |

Allocations: key equal; rs/rust target / mark +0.4..0.5% in Pruv; rs/llvm -1.4%..+0.01%. The rs/llvm peak heap is
the runtime's per-thread cache of freed blocks (`pruv_fc` in `pruvc/runtime.c`, bounded at 64 KB), which the counting
allocator still sees as live. Cells over 1.0x: GAPS LMAPACZ-P1..P12.

## Rules

Intent (ported as is): a registered script is matched by key (extension cut, lowercase) on the last path part of the
command word; an engine matches only for a model run (a prompt option or the run subcommand, not help / version /
manage words, value options skipped); wrappers, `env -S` strings (env's own split rules), interpreters with `-c`,
`eval`, `$(...)` / backticks / `"$(...)"` are looked into to depth 3; heredoc and here-string bodies are dropped except
substitutions in unquoted heredocs; a word holding `$` or a substitution is unsure (it never names a command), and
an unclosed quote or substitution gives no hit. Mark first drops
shell function definitions (up to 1000), and gives up when a definition cannot be parsed.

Accident (kept): `-S` sits in the env value-option list but is never reached. An unsure word is the one-byte text `\0`
in both (TS uses `'\0'`).

Bug: none found.

| KD | Lair | port | judged by |
|---|---|---|---|
| KD-1 | `\s` and `trim()` are Unicode white space (NBSP, U+3000, U+2028, ...) | ASCII 9..13 and 32 | spec.ts (`T()`, `\s` → `[\t\n\v\f\r ]`, `[\s\S]` kept) |
| KD-2 | `toLowerCase()` is Unicode (`Ä` → `ä`, `İ` → `i̇`) | ASCII A..Z | spec.ts (`L()`) |

## Gaps and guards

- Recursion: `scan` → `executed` → `scan`/`scan_joined` carries depth measures (`3*(4-depth)+2`, `+1`, `+0`); the
  word loop in `executed` takes a fuel argument (`len(text)+2`, at most MAX_TEXT) that falls by at least one per step.
- The verifier carries no facts about `Vec<String>` element lengths, so pushes are guarded by `len + piece <= 2^40` and
  copied runs by `is_char_boundary` — always true at run time (LMAPE-G6 style). A str element of `Vec<String>` is only a
  direct argument, so `tail(vec_get(..), 0)` copies it where the TS slices.
  Spans stored in a Vec (`Lexed.nest`) are checked again before the cut (`start <= end <= len`).
- No `vec_reserve` (LG-29); Strings use `string_with_capacity` where the hand does.
