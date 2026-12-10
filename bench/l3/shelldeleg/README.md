# bench/l3/shelldeleg (LMAP-AJ / LMAP-ACY)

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
| `root.pruv`, `pruv.json` | the Pruv port, the same 92 fns in the same order |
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
| `shellDelegationTarget(src, platform)` | `shell_delegation_target_name(src, windows, keys)` / `shell_delegation_target_kind(...)` | `Option<String>` / i64 (0 none, 1 script, 2 engine) |
| `shellDelegationMark(src, platform)` | `shell_delegation_mark(src, windows, keys)` | `Option<String>` |

`shellDelegationTarget` returns `{name, kind}`; a struct with an owned String field is refused as an entry result
(LMAPAH-G1), so it is one entry per field. Entries require `len(source) <= 2^30` (MAX_TEXT).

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

## Results (LMAP-ACY, 2026-12-11, PC Linux)

- Structure: 92 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases: 13623 (seed 1, 346 of them fixed) on rs/rust and on rs/llvm: **0 unexplained differences**. 77 cases where
  Lair and the spec differ are judged by the spec (T, M: Unicode white space; K, C, D: non-ASCII case and NBSP trim).
- Mutants (rs/rust): 16/16 — 15 detected by cases, 1 rejected by the verifier (`lower_off`, ensures). `-S` in the env
  value-option list is dead in the TS too (env -S is taken before the option skip), so its mutant is equivalent and was
  replaced by `env_u`.
- Perf smoke (9 alternating rounds, median, Pruv / hand; M = 2000 texts, L = 20000; each text is 1..6 of 16 commands
  joined by `; && | \n`, keys `my-delegate.sh`, `run.cmd`; inputs built outside the timed loop). Max RSS is 1.000x
  in every cell.

| lane | rs/rust M time / peak heap | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| key | 0.920 / 1.000 | 0.865 / 1.000 | 0.892 / 1.000 | 0.930 / 1.000 |
| target (Linux) | 1.034 / 1.003 | 1.067 / 1.005 | 1.150 / 5.838 | 1.052 / 6.644 |
| target (Windows) | 1.061 / 1.003 | 1.091 / 1.002 | 1.155 / 5.903 | 1.075 / 4.996 |
| mark | 1.048 / 1.002 | 1.063 / 1.004 | 1.033 / 5.471 | 1.035 / 6.046 |

Allocations: key equal; rs/rust target / mark +0.4..0.5% in Pruv; rs/llvm -1.4%..+0.01%. The rs/llvm peak heap is
the runtime's per-thread cache of freed blocks (`pruv_fc` in `pruvc/runtime.c`, bounded at 64 KB), which the counting
allocator still sees as live; the largest single input peaks within 4 B of the hand. Cells over 1.0x: GAPS
LMAPACY-P1..P12.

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
- No `vec_reserve` (LG-29); Strings use `string_with_capacity` where the hand does.
