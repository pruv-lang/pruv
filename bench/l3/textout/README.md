# bench/l3/textout — LMAP-E: text out (first server and cli pieces)

Two Lair pieces that build or read command text, ported from the Lair source at commit **657ef63e**
(`/Users/spica4345/Projects/lair`, read only). Hand Rust came first (`hand/unit.rs`, `hand/cli.rs`); the Pruv ports
(`unit.pruv`, `cli.pruv`) keep its structure. Node only judges the output.

| Lair source (657ef63e) | Port | What it does |
|---|---|---|
| `src/server/service-unit.ts:20-36` (`rejectControl`, `quoted`, `serializeExecStart`) | `serialize_exec_start` (+ `has_control`, `push_escaped`) | the systemd `ExecStart=` value: each word in `"..."`, `\` `"` escaped, `%` → `%%`, `$` → `$$`, words joined by one space; a word with U+0000..U+001F or U+007F is an error |
| `src/cli/lair.ts` `parseArgs` (`VALUE_OPTIONS` .. `parseArgs`) | `parse_args` (+ `option_of`, `command_of`, `takes_value`, `command_takes`, `equals_at`) | `lair <command> [options] [args]` into `Outcome::{Help, Version, Run(Parsed), Usage(UsageError)}` |

Shape (as hand Rust writes it): one `String` sized up front (`with_capacity`) and filled with `push`/`push_str`;
errors are enums (`UnitError::{Control, TooLong}`, `UsageError::{...}` with token indices, not message text);
options are `Opt` / `Command` enums with an insertion-order `Vec<Opt>` instead of TS's `Map<string, string>`; parsed
values are `Val { tok, lo, hi }` = `argv[tok][lo..hi]`.

Two modules, not one: each back end gap blocks a different piece on rs/llvm (LMAPE-G3, G5 below), and one module would
make both wait for either.

## Run

```
python3 bench/l3/textout/run.py --only cases     # 31452 generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/textout/run.py --only mutants   # 11 string mutants of unit.pruv / cli.pruv (rs/rust)
python3 bench/l3/textout/run.py --only perf --rounds 21 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 657ef63e:...`), or `--lair-copy DIR` holding
`src/server/service-unit.ts`, `src/cli/lair.ts`, `src/shared/cli-door.ts` at that commit. The judge cuts the two
functions out of the TS text as written (the files import Node modules and app code) and stubs only the i18n `t`,
which returns the message key and parameters. A piece the back end cannot build prints `wait` for its cells. Outputs
go to `work/` (ignored).

## Results (2026-12-03)

- rs/rust: 31452 cases, 0 unexplained differences, no known difference reached. rs/llvm: both pieces wait (G3, G5).
- 2026-12-04 (LG-LLVM-3): G5 closed by LG-29; rs/llvm 31452 cases, 3122 waiting (unit.pruv, G3), 0 unexplained
  differences.
- 2026-12-04 (LG-LLVM-5): G3 closed; rs/llvm 31452 cases, 0 waiting, 0 unexplained differences. The runner links
  both LLVM modules with one runtime object and one set of Rust host allocator helpers (LGLLVM2-C1, see run.py).
- Mutants 11/11 killed: 5 rejected by the prover (contracts pin `is_control`, `is_special`, the join length and
  `command_takes`), 6 detected by cases (2 of them change contract and body together so only the cases can see them).
- Perf, rs/rust, Mac (load 7.4 on 10 cores, not quiet; a quiet-lane run is carried), median of 21, ratio Pruv / hand,
  allocations per round equal on every row:

| Cell | n | Pruv ns | hand ns | ratio | allocs Pruv / hand |
|---|---|---|---|---|---|
| exec_start (one ExecStart of n words) | 10,000 | 731,416 | 803,792 | 0.910 | 10004 / 10004 |
| parse_args (n argv sets) | 10,000 | 1,762,292 | 1,748,584 | 1.008 | 75002 / 75002 |
| exec_start | 1,000,000 | 80,409,708 | 87,024,791 | 0.924 | 1000004 / 1000004 |
| parse_args | 1,000,000 | 186,595,000 | 181,718,875 | 1.027 | 7500002 / 7500002 |

Both lanes time the `_test` drivers, so the argv `Vec<String>` build is inside the timing on both sides.

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `has_control` | `&str -> bool` | one byte loop | none |
| `push_escaped` | hand `&mut String`; Pruv takes and returns the `String` (moves, G4) | one byte loop, run copies | `push_str` only |
| `serialize_exec_start` | `&[String]` / `&Vec<String>` in, `Result<String, UnitError>` | size loop, then build loop | one `String::with_capacity(sum of len+3)` |
| `option_of`, `command_of`, `takes_value`, `command_takes`, `equals_at` | `&str` / enums in, enum / bool / index out | `equals_at`: one byte scan | none |
| `parse_args` | `&[String]` in, `Outcome` out; values as token indices | token loop; `seen` scan (hand `contains`, Pruv `seen_has` loop) | `seen` cap 9, `pos` cap `argv.len()` (Pruv `vec_new` + `vec_reserve`, same one allocation) |
| `exec_start_test`, `parse_args_test`, `argv_of` | drivers: `&str` + `&[i64]` ends in; `String` / `&mut [i64]` out | one loop each | `argv` cap `ends.len()`, one `String` per word |

Spellings forced by gaps, same structure: `name` is `i64` (-1 none) in Pruv and `Option<usize>` in hand; Pruv reads
`argv[i]` bytes through `first_byte` / `second_byte` / `option_of_at` helpers because a `Vec<String>` element view can
only be a direct `str` argument; Pruv `push_escaped` has an always-true char-boundary guard (G6).

## Intent / bug / accident

- ExecStart. Intent: every word becomes one systemd word that systemd reads back as the same text (no `$VAR` or `%`
  expansion), and control characters are refused. Accidents kept as TS does them: C1 controls (U+0080..U+009F) and
  U+2028 pass (the regex covers only U+0000..U+001F and U+007F); the empty list gives `""` (an empty `ExecStart=`); an
  empty word gives `""`. The first word with a control character fails, in word order.
- Args. Intent: `--` ends options; `-` and anything not starting with `-` is positional; value options take
  `--name=value` or the next token unless it starts with `--`; flags refuse `=value`; one use per option; help and
  version win over every later rule; each command takes its own options and positional count. Accidents kept: a single
  dash option (`-j`) is reported as unknown with its whole text; `--=x` is reported as `--`; a value token `-x` (one
  dash) is accepted; `--data-dir=` is refused only after the command checks (`dataDirEmpty`), but `--engine=` gives an
  empty engine; an option the command does not take reuses the `unknownOption` message (the port keeps it as its own
  `NotForCommand(Opt)` variant; the canonical line maps it to the same message, so it is not a difference).
- Bugs: none found in these two functions.

## Known differences

- KD-1 TooLong: TS has no length limit of its own; V8 throws `RangeError` near 2^29 UTF-16 units. The port fails with
  `UnitError::TooLong` once the quoted words pass 536,870,888 bytes (a fixed bound the prover needs for `push_str`).
  Not reached by the cases (half a gigabyte of words); spec judge: `TooLong` is the answer.

## Gap rows (not worked around)

| Row | Gap | Effect here |
|---|---|---|
| LMAPE-G1 | a host entry cannot take `Vec<String>` | drivers take one joined `str` plus `[i64]` end offsets and build the `Vec<String>` inside |
| LMAPE-G2 | a host entry cannot return `Result<String, E>` or an enum holding a `Vec` | drivers return `String` / write `inout [i64]` |
| LMAPE-G3 | rs/llvm did not lower `Result<String, UnitError>` (owned Ok payload with a non-i64 error) | closed by LG-LLVM-5 (2026-12-04): `unit.pruv` LLVM cells run |
| LMAPE-G4 | no `inout String` parameter | `push_escaped` takes and returns the `String` |
| LMAPE-G5 | `vec_reserve::<Opt>` (enum element) was Rust-only on LLVM | closed by LG-29 (2026-12-04): `cli.pruv` LLVM cells run |
| LMAPE-G6 | the prover reads `str` as raw bytes, so a cut at an ASCII byte is not known to be a char boundary | always-true `is_char_boundary` guards in `push_escaped` / `argv_of` |

Also: contracts cannot read `Vec<String>` elements, so `serialize_exec_start` pins counts and lengths (empty list → Ok
""; n words → at least 3n-1 bytes; at most 2·MAX), not the per-word control rule; integer-to-text was Rust-only on LLVM
(P17-1; LG-25 lowers it since 2026-12-04), so the drivers return numbers. LMAPA-G4 (no cross-object inlining on LLVM) cannot be measured here until G3
closes.

Carried: `parseExecStart`, `serializeEnvironment` (same `quoted` without `$`), the CLI's session id / `--limit`
number checks, rs/llvm cells, perf on a quiet lane.
