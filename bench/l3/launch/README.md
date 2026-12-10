# LMAP-P: launch arguments (bench/l3/launch)

Lair source (read only): `/Users/spica4345/Projects/lair` at commit **dc75b4738** (re-pinned and re-shaped by LMAP-ADB,
the judged text is unchanged from the first pin 657ef63e).

| Lair piece | file:line | Pruv | kind |
|---|---|---|---|
| `classifyLaunch` | src/desktop/single-instance.ts:35 | `pub fn classify_launch(argv: Vec<String>) -> Launch` | entry |
| `dataDirArgument` | src/desktop/single-instance.ts:58 | `pub fn data_dir_argument(argv: Vec<String>) -> Option<String>` | entry (R-6f-8, R-6f-9) |
| `VALUE_FLAGS` | src/desktop/single-instance.ts:68 | local `[str; 2]` table in `is_value_flag` | table |
| `withoutValueFlag` | src/desktop/single-instance.ts:71 | `pub fn without_value_flag(args: Vec<String>, flag: str) -> Vec<String>` | entry |
| `withoutStandaloneFlag` | src/desktop/single-instance.ts:151 | `pub fn without_standalone_flag(args: Vec<String>, flag: str) -> Vec<String>` | entry |
| `hasStandaloneFlag` | src/desktop/single-instance.ts:165 | `pub fn has_standalone_flag(args: Vec<String>, flag: str) -> bool` | entry (R-6f-9) |
| `CLI_LINK_FLAG`, `CLI_START_FLAG`, `CLI_DATA_DIR_FLAG` | src/shared/cli-door.ts:31, 20, 21 | string literals at the use sites | table |

Files: `hand/launch.rs` (hand Rust, written first), `root.pruv` + `pruv.json` (the port), `harness.rs`, `judge.mjs`, `run.py`.

## How to run

```
python3 bench/l3/launch/run.py --only cases      # Node judge vs hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/launch/run.py --only structure  # fns and types of root.pruv against the hand
python3 bench/l3/launch/run.py --only mutants    # 16 string edits of root.pruv, both back ends
python3 bench/l3/launch/run.py --only perf       # M/L cells vs hand, time and memory (--sizes 10000,1000000, --rounds 9)
# lanes without the Lair repo: --lair-copy DIR, DIR holding src/shared/cli-door.ts and src/desktop/single-instance.ts at dc75b4738
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/launch/run.py --only cases --lair-copy <dir>'
```

`PRUVC_RS` picks the compiler binary (default: the checkout's release build). The judged line ranges (60 lines in 10
ranges) are asserted by line number and sha256; no Lair text is committed. The judge's copy (`work/lair/launch.ts`) is
those ranges plus one export line, and `work/lair/spec.ts` is the same text with its one `.trim()` call replaced by an
ASCII-set strip (the hit count is asserted). Node strips the types, so no Electron / node import of the file is loaded.
Words travel as `x` + hex of their UTF-8 bytes.

## Structure (hand vs Pruv)

- Same 16 fns in the same order and the same 2 types (`run.py --only structure`: 0 differences): `same` /
  `starts_with` / `starts_with_eq` / `starts_dashdash` / `is_blank` are byte (`u8`) loops for `===`, `startsWith`,
  `` startsWith(`${flag}=`) ``, `startsWith('--')`, `trim() === ''`; `index_of` / `find_prefixed` are the `.indexOf` /
  `.includes` / `.find` loops over argv and return `Option<usize>`; positions are `usize`; `is_value_flag` loops over a
  local two-entry table (`Set.has`). The purpose numbering the judge prints lives only in `harness.rs` / `judge.mjs`.
- Language-forced spots: `classify_launch` keeps `has_backup: bool` next to `backup` (a `match` on the owned
  `Option<String>` moves it and `is_some` is contract-only; hand: `backup.is_some()`); `.is_some()` on the two flag
  searches is a `match` in Pruv; `after` has `requires n <= 64` for the `i64(n)` cast.
- Allocation spots: one `String` per kept or returned word (`copy_of`, `after`, `spaced_value`), one `Vec` per
  `without_*` call.
- `copy_of` is a user helper on both sides because a `Vec<String>` element may only be a direct borrowed `str` argument
  to a user fn (LG-14); `after` checks `is_char_boundary` at run time on both sides.
- Harness glue: argv is passed as `&argv` on both back ends (rs/rust takes `&Vec<String>`, rs/llvm `&[String]`).

## Contracts

- Exact pins: `same`, `starts_with`, `starts_with_eq` (prefix and byte 61 at `len(flag)`), `starts_dashdash`, `is_blank`
  (ASCII set 9..13, 32), `copy_of`, `after` (the suffix from `n`, under a boundary), `spaced_value` (both outcomes:
  a `--` word gives "", any other word itself), `index_of` / `find_prefixed` (`None`, or an index in range, at or after `from`).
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
| LG-14 | no per-word contracts on `Vec<String>`; elements only as direct `str` args | weak entry contracts; `copy_of` helper; run-time boundary check in `after` |
| LG-6 / LG-2 (shape) | `==` on `str` is a byte loop (`same`); `str == literal` not in contracts | hand loops too, so shape only; `is_value_flag` pin is a length pin |
| LMAPAAS-L1 | `is_some` is contract-only | `has_backup` flag, `match` for presence tests |
| K14G2-S1 / LMAPZA-P4..P6 | `Vec<String>` parameters on rs/llvm are passed as `&[String]` and converted | perf rows LMAPADB-* |
| LMAPJE-P1 | rs/llvm moves a `Launch` result through one `text_in` per present `Option<String>` field | perf rows LMAPADB-* |

Lifted since the first port (PLAN-203 r1): `Launch` as an entry result (was LMAPP-G1), `Vec<String>` entry results
(was LG-27), `Vec<String>` entry parameters on rs/llvm (was L-LG11 / L-LG13). The four `_test` drivers are gone.

## Results (LMAP-ADB, 2026-12-11)

- cases: 18465 (D 1555, H 5101, V 5065, S 5092, L 1652; 22 of them fixed), seed 1: rs/rust and rs/llvm **0
  unexplained differences**, KD-1 judged by spec: 10.
- mutants (16, each on both back ends): 12 detected by cases, 3 rejected by the verifier (`data_dash_value` and
  `blank_no_tab`: `ensures`; `standalone_no_skip`: `invariant_preserved`), 1 equivalent (`link_sep_from`: the word at
  `marker` is the link flag, never `--`).
- perf smoke (PC Linux, 9 alternating rounds, ratio Pruv / hand, M = 10000 and L = 1000000 argv lists; "before" = the
  old shape with the `_test` drivers, measured with this runner):

| rs/rust cell | time M before → after | time L before → after | allocs M after (pruv / hand) |
|---|---|---|---|
| classify | 0.946 → 1.060 | 1.124 → 1.042 | 9989 / 9989 (before 17977 / 17977) |
| data_dir | 1.016 → 1.040 | 1.016 → 1.040 | 3211 / 3211 (before 3211 / 3211) |
| has_flag | 0.938 → 0.898 | 0.907 → 0.946 | 0 / 0 (before 0 / 0) |
| without_standalone | 1.143 → 0.964 | 1.129 → 0.983 | 53304 / 53304 (before 81514 / 81514) |
| without_value | 1.003 → 0.951 | 1.077 → 0.964 | 48020 / 48020 (before 74035 / 74035) |

| rs/llvm cell | time M before → after | time L before → after | allocs M after (pruv / hand) |
|---|---|---|---|
| classify | 0.828 → 1.078 | 0.872 → 1.053 | 9990 / 9989 (before 17978 / 17977) |
| data_dir | 1.055 → 1.105 | 0.903 → 1.091 | 3212 / 3211 (before 3212 / 3211) |
| has_flag | 0.961 → 1.054 | 1.196 → 1.009 | 1 / 0 (before 1 / 0) |
| without_standalone | 1.011 → 1.168 | 1.054 → 1.146 | 53305 / 53304 (before 81515 / 81514) |
| without_value | 1.077 → 1.206 | 1.041 → 1.203 | 48021 / 48020 (before 74036 / 74035) |

  Removing the drivers cut the Pruv time of `classify` and `without_*` by about 40% or more at L on rs/rust. Peak heap
  equals hand on every cell except one 3-byte allocation per run in rs/llvm `has_flag`; max RSS is within 160 KB.
  Cells over 1.0x have rows LMAPADB-P1..P15 in `work/lgapplan/GAPS.md`.
