# LMAP-P: launch arguments (bench/l3/launch)

Lair source (read only): `/Users/spica4345/Projects/lair` at commit **657ef63e** (657ef63e1320da98ee1498670afb17dae220bfff).

| Lair piece | file:line | Pruv | kind |
|---|---|---|---|
| `classifyLaunch` | src/desktop/single-instance.ts:35 | `classify_launch` (internal) + `classify_launch_test` driver | driver (LMAPP-G1) |
| `dataDirArgument` | src/desktop/single-instance.ts:58 | `pub fn data_dir_argument(argv: Vec<String>) -> Option<String>` | entry (R-6f-8, R-6f-9) |
| `VALUE_FLAGS` | src/desktop/single-instance.ts:68 | local `[str; 2]` table in `is_value_flag` | table |
| `withoutValueFlag` | src/desktop/single-instance.ts:71 | `without_value_flag` (internal) + `without_value_flag_test` | driver (LG-27) |
| `withoutStandaloneFlag` | src/desktop/single-instance.ts:151 | `without_standalone_flag` (internal) + `without_standalone_flag_test` | driver (LG-27) |
| `hasStandaloneFlag` | src/desktop/single-instance.ts:165 | `pub fn has_standalone_flag(args: Vec<String>, flag: str) -> bool` | entry (R-6f-9) |
| `CLI_LINK_FLAG`, `CLI_START_FLAG`, `CLI_DATA_DIR_FLAG` | src/shared/cli-door.ts:31, 20, 21 | string literals at the use sites | table |

Files: `hand/launch.rs` (hand Rust, written first), `root.pruv` + `pruv.json` (the port), `harness.rs`, `judge.mjs`, `run.py`.

## How to run

```
python3 bench/l3/launch/run.py --only cases      # Node judge vs hand + Pruv on rs/rust; rs/llvm prints wait
python3 bench/l3/launch/run.py --only mutants    # 14 string edits of root.pruv
python3 bench/l3/launch/run.py --only perf       # M/L cells vs hand (--sizes, --rounds)
# lanes without the Lair repo: --lair-copy DIR, DIR holding src/shared/cli-door.ts and src/desktop/single-instance.ts at 657ef63e
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/launch/run.py --only cases --lair-copy <dir>'
```

The judge's Lair copy (`work/lair/launch.ts`) holds the exact source lines of the three flag constants, `LaunchPurpose`,
`classifyLaunch`, `dataDirArgument`, `VALUE_FLAGS`, `withoutValueFlag`, `withoutStandaloneFlag` and `hasStandaloneFlag`,
each asserted to occur once at 657ef63e, plus one export line; Node 26 strips the types, so no Electron / node import of
the file is loaded. Words travel as `x` + hex of their UTF-8 bytes.

## Structure (hand vs Pruv)

- Same fns, same order, same loops: `same` / `starts_with` / `starts_with_eq` / `starts_dashdash` / `is_blank` are byte
  loops for `===`, `startsWith`, `` startsWith(`${flag}=`) ``, `startsWith('--')`, `trim() === ''`; `index_of` /
  `find_prefixed` are the `.indexOf` / `.includes` / `.find` loops over argv (i64 indices); `is_value_flag` loops over a
  local two-entry table (`Set.has`).
- Allocation spots: one `String` per kept or returned word (`copy_of`, `after`, `spaced_value`), one `Vec` per
  `without_*` call; the drivers add one joined `String`. Allocation counts per perf round are equal on both sides.
- `copy_of` / `push_word` are user helpers on both sides because a `Vec<String>` element may only be a direct borrowed
  `str` argument to a user fn (LG-14); `after` checks `is_char_boundary` at run time on both sides (hand `&s[n..]` would
  panic, Pruv needs the boundary proven and cannot get it from a word it may not read in a contract).
- Structure diff vs hand = 0 (the only extra fns in the generated Rust are the `__pruv_body` halves of the pub entries).

## Contracts

- Exact pins: `same`, `starts_with`, `starts_with_eq` (prefix and byte 61 at `len(flag)`), `starts_dashdash`, `is_blank`
  (ASCII set 9..13, 32), `copy_of`, `after` (the suffix from `n`, under a boundary), `spaced_value` (both outcomes:
  a `--` word gives "", any other word itself), `index_of` / `find_prefixed` (-1 or an index in range from `from`).
- `dataDirArgument`'s three outcomes are pinned on the pieces (`spaced_value` for Some("") vs the value; None only when
  no word starts with `--data-dir=` and none equals `--data-dir`), but the entry contract can only say `len(argv) == 0 ==> None`: it cannot read
  the words (LG-14). The `=` form winning and the three outcomes are held by the Node judge and the mutants
  `data_spaced_wins`, `data_last_none`, `data_dash_value`, `data_off_by_one`.
- `is_value_flag` can only pin `result ==> len 10 or 11`: `==` of a `str` with a literal in a contract is LG-2.
- `without_*`: `len(result) <= len(args)`; `has_standalone_flag`: false on empty argv (LG-14 again).

## TS behaviour: intent / bug / accident

- Intent: the link branch reads nothing after `--lair-link` but the first word after the next `--`; an empty or
  white-space-only link (or none) gives purpose `normal` with `link: null` and no other field. `--data-dir=` wins over
  the spaced form; spaced form with nothing or a `--` word after it gives "" (so the caller fails loudly). Value flags
  consume the next word in `withoutStandaloneFlag` / `hasStandaloneFlag` even if it starts with `--`; `withoutValueFlag`
  only consumes it if it does not. Purpose order quit > backup > cli-start > normal. `--work-root` spaced form takes the
  next word as is (no `--` check), and is `undefined` when last.
- Accident (not kept): `` `${flag}=` `` is built on every loop turn; the port compares the prefix and byte 61 without
  allocating.
- KD-1 (known difference, spec judge): `link.trim() !== ''` strips the Unicode white space set (U+00A0, U+3000, U+FEFF,
  U+2028, ...); the port uses the ASCII set 9..13 and 32, so a link of only Unicode spaces is a `link` purpose in the
  port and `normal` in the TS. `judge.mjs` prints the ASCII rule as the spec column for `classifyLaunch`. No bugs found.

## Gap rows

| row | what | effect here |
|---|---|---|
| LMAPP-G1 | `pub fn classify_launch(argv: Vec<String>) -> Launch`: `type/entry_signature` "host entry crate::classify_launch cannot have the type crate::Launch in the result: it holds an Option with an owned String, array or Vec payload" | internal fn + `classify_launch_test` driver (purpose code, quit, (present, end) per field + joined text) |
| LG-27 (was the "LG-11 scope note") | bare `Vec<String>` entry result | `without_value_flag` / `without_standalone_flag` internal, driven by `_test` (joined text + ends) |
| LG-14 | no per-word contracts on `Vec<String>`; elements only as direct `str` args | weak entry contracts; `copy_of` / `push_word` helpers; run-time boundary check in `after` |
| LG-6 / LG-2 (shape) | `==` on `str` is a byte loop (`same`); `str == literal` not in contracts | hand loops too, so shape only; `is_value_flag` pin is a length pin |
| L-LG11 / L-LG13 (rs/llvm) | every entry takes a `Vec<String>`: `codegen/unsupported_type` "host entry crate::data_dir_argument has owned collections in its signature, which have no C ABI" | all rs/llvm cells print `wait`; run.py checks this exact stage, code and message |

## Results (2026-12-04, PC Linux lane)

- cases: 18443 (D 1551, H 5099, V 5063, S 5088, L 1642), boundaries + 3000 random, seed 1: rs/rust **0 unexplained
  differences**, KD-1 judged by spec: 9; rs/llvm: 18443 `wait` (exact error above).
- mutants: 14/14 killed: 11 detected by cases (9..1861 cases each), 3 rejected by the verifier (`data_dash_value` and
  `blank_no_tab`: `ensures`; `standalone_no_skip`: `invariant_preserved`).
- perf rs/rust (median ns over 9 rounds, ratio Pruv / hand, allocs equal on every lane). The lane was loaded (load
  average 21 on 20 cores), so ratios are noisy:

| cell | n=10000 | n=200000 |
|---|---|---|
| classify | 0.915 | 0.922 |
| data_dir | 1.154 | 1.139 |
| has_flag | 1.171 | 1.083 |
| without_standalone | 0.950 | 0.980 |
| without_value | 1.095 | 1.053 |

  The entries `data_dir` / `has_flag` also run the generated representation check (one length test per argv word) in
  the pub wrapper, which hand does not have. rs/llvm perf: wait.
