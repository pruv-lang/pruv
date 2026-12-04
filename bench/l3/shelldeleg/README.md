# bench/l3/shelldeleg (LMAP-AJ)

Shell delegation check: Lair looks at a shell command an AI is about to run and tells whether it starts a registered
delegation script or an engine CLI model run (`claude -p`, `codex exec`, `grok -p`, ...), through wrappers (`env`,
`sudo`, `timeout`, `xargs`, ...), interpreters (`sh -c`, `eval`, `cmd /c`, `pwsh -Command`), command substitution,
heredocs / here-strings and Windows launchers. This piece ports Lair `src/backend/shell-delegation-check.ts` at commit
**657ef63e** (the whole file, 427 lines; lines 30..427 are judged), hand Rust first, then Pruv in the same structure.

| file | what |
|---|---|
| `hand/shelldeleg.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 92 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`shelldeleg.ts`) and the spec copy (`spec.ts`, KD-1/KD-2 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, LLVM wait check, mutants, structure check, perf |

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
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/shell-delegation-check.ts at 657ef63e
# PC Linux lane (the copy must sit inside the tree, untracked):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'python3 bench/l3/shelldeleg/run.py --only cases --lair-copy <copy inside the tree>'
```

run.py asserts the file is the 657ef63e one (427 lines, first and last judged line), writes `work/lair/{shelldeleg,spec}.ts`
(asserting every KD site is edited: 18 `\s` outside `[\s\S]`, 1 `trim()`, 3 `toLowerCase()`), generates the cases and
compares every lane with the spec column. Cases: 249 boundary texts (engine options and manage words, wrappers and
their value options, env -S escapes and quoting, interpreters, eval, substitutions to depth 4, heredocs and here-strings,
function definitions, comments, Windows launchers / cmd / pwsh / backtick escapes, Unicode and line separators), 9 pinned
(text, keys) pairs, 3000 random texts (seed 1); each text as target and mark, Linux and Windows, with 9 key lists
(empty, mixed case and extensions, blanks, NBSP, non-ASCII); plus key / shellScripts / configured-key cases.

## Results (2026-12-04, PC Linux lane)

- Structure: 92 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases: 13277 (seed 1) and 25277 (seed 7, 6000 random) on rs/rust and rs/llvm: **0 unexplained differences**.
  Cases where Lair and the spec differ are judged by the spec: 75 / 81 on rs/rust (T, M: Unicode white space; K, C, D:
  non-ASCII case and NBSP trim).
- rs/llvm: the target / mark entries take `(str, bool, Vec<String>)` and return `Option<String>` / i64; the backend
  refuses them (**LMAPAJ-G1**). run.py builds the full root and requires exactly
  `codegen/unsupported_type: host entry crate::shell_delegation_<...> has owned collections in its signature, which have no C ABI`,
  then builds the same root with those three entries private and runs key / shellScripts cases there (0 unexplained);
  the T / M cases print `wait` (13036 / 25036). If the backend starts accepting the full root, run.py fails and says so.
- Mutants (rs/rust): 16/16 — 15 detected by cases, 1 rejected by the verifier (`lower_off`, ensures). `-S` in the env
  value-option list is dead in the TS too (env -S is taken before the option skip), so its mutant is equivalent and was
  replaced by `env_u`.
- Perf (PC Linux lane, load average 8-10 — **not quiet, carried**; 9 rounds, median, Pruv / hand; inputs: 1..6 of 16
  commands joined by `; && | \n`, keys `my-delegate.sh`, `run.cmd`):

| lane | rs/rust M (n=2000) | rs/rust L (n=20000) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| key | 0.946 | 0.929 | 1.045 | 1.124 |
| target (Linux) | 1.095 | 1.126 | wait | wait |
| target (Windows) | 1.148 | 1.117 | wait | wait |
| mark | 1.096 | 1.128 | wait | wait |

Allocations: key equal; target / mark +0.5% in Pruv (per command ±1: one more for a script hit through `sudo` /
`timeout`, one fewer for `sh -c '...'`). Not investigated further; rerun on a quiet lane before reading the 1.1x.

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

- LMAPAJ-G1 (rs/llvm): LLVM takes a `Vec<String>` entry parameter only next to plain bool / integer parameters
  (SPEC R-6f-9); beside the `str` source it is `codegen/unsupported_type`. Row: GAPS.md LG-13 (LLVM half); the same
  refusal as LMAPAK-N1. Target / mark wait on rs/llvm; no workaround.
- Recursion: `scan` → `executed` → `scan`/`scan_joined` carries depth measures (`3*(4-depth)+2`, `+1`, `+0`); the
  word loop in `executed` takes a fuel argument (`len(text)+2`, at most MAX_TEXT) that falls by at least one per step.
- The verifier carries no facts about `Vec<String>` element lengths, so pushes are guarded by `len + piece <= 2^40` and
  copied runs by `is_char_boundary` — always true at run time (LMAPE-G6 style). A str element of `Vec<String>` is only a
  direct argument, so `tail(vec_get(..), 0)` copies it where the TS slices.
- No `vec_reserve` (LG-29); Strings use `string_with_capacity` where the hand does.
