# Toml facts

Pure parts of Lair `src/backend/migrate/work-checkup-extras.ts` at `dc75b4738` (byte-identical to the previous pin `330f069f`): the Codex `config.toml` line scanner and hook counter, and the pack helpers.

| File | Role |
| --- | --- |
| `root.pruv`, `hand/tomlfacts.rs` | The Pruv port and the hand Rust reference with the same structure |
| `harness.rs` | Case output (`cases <file>`) and alternating-order perf with allocation count and peak heap (`perf <rounds>`) |
| `judge.mjs` | Slices the judged line ranges (20-21, 35-43, 45-84, 86-107, 109-167, 193-199, 283-287, 304-307, 311-317) out of the pinned file and runs the real functions in a VM. No Lair text is committed |
| `cases.py`, `run.py`, `pruv.json` | Case generator (random plus fixed) and mutants, build of both backends, mutant check, project config |

## Run

```sh
python3 bench/l3/tomlfacts/run.py --hand-only
python3 bench/l3/tomlfacts/run.py --backend both
```

The pinned file is read with `git -C $LAIR_REPO show dc75b4738:...` (default `~/Projects/Lair`). A lane without the Lair repo passes `--lair-copy DIR`, a folder holding that file at its original path. `--only cases|mutants|perf`, `--seed`, `--random`, `--rounds`, `--pruvc` select parts of the run.

A case line is the entry name and its arguments: integers in decimal, text as `x` plus UTF-8 hex, lists as comma-joined values (`-` for empty). The judge prints one line per case.

## Entries

| Entry | Lair lines | Old shape -> new shape |
| --- | --- | --- |
| `codex_ext_facts(text) -> ExtFacts` | `codexExtFacts` 110-167 | `toml_facts -> i64` (flags + 8 * count) and `toml_hooks_events` -> three bools and `Hooks { count, events }` |
| `codex_ext_count(text) -> usize` | 110-167 | `toml_hooks_count`; the count alone, no event name is collected |
| `pack_names(found) -> Option<Pack>` | `packNames` 283-287 | `pack_names_count / _more / _list` -> one `Option<Pack { count, more, names }>` |
| `pack_hooks(count: i64, events) -> Option<Pack>` | `packHooks` 304-307 | three entries -> one; `count` stays `i64` (a JS number, `<= 0` gives `None`) |
| `verdict_of(states) -> Verdict` | `verdictOf` 311-317 | `pack_verdict` over four counts, `-> i64` -> the state list, `enum Verdict` |

## Shape (hand and Pruv, function by function: 0 structure differences)

| Piece | Lair | Old shape | Now (both sides) |
| --- | --- | --- | --- |
| multi-line string state | `'' \| ''' \| """` 45 | `i64` 0 / 1 / 2 | `enum Multi { Closed, Single, Double }` |
| table | head text | `i64` 0..7 | `enum Table` |
| `scan_line` | `tomlScan` 51-84 | `bare` by value plus a `Scan` record | `&mut String` / `inout bare: String`, returns `Multi` |
| `close_group` | 90-93 | `i64` counts | `usize` counts |
| `feed_inline` | 96-107 | tuple / `Feed` of `i64` | `Feed { depth: i64, brace: i64, count: usize }`; depth and brace go negative on a stray `]` / `}` |
| `add_event` | the event `Set` and `.sort()` | names plus an `order` index column | one byte-sorted `Vec<String>`: binary search, then insert |
| `facts` | 110-167 | flag bits, `Facts` / `Events` carrier records | three bools, `names` as `&mut Vec<String>` / `inout` |
| `first_eight` | `.sort().slice(0, 8)` | `i64` index window moved by swaps | `usize` index window, truncate and insert |
| verdict | `filter` / `some` | four counts | one walk over `&[ExtState]` |

## Known differences (KD)

- KD-1: Lair `\s` is Unicode; the port uses the ASCII set (the judge's spec variant uses `[ \t-\r]`).
- KD-3: Lair sorts names by UTF-16 code units; the port sorts by UTF-8 bytes (spec variant: `Buffer.compare`). Events are ASCII letters only.
- A lone surrogate cannot reach the port (text arrives as UTF-8); converting it stays host-side.

Hand Rust walks `u8` with `usize` indexes and never widens to `i64` (LMAPHE-S1). Entries over `Vec<String>` follow LMAPIZ-P1.

## Results

- Cases: 18 421 (1 106 fixed), hand, rs/rust and rs/llvm, 0 unexplained differences. Mutants: 19, all killed (5 by the verifier, 14 by the judge).
- Perf smoke (PC Linux, 9 rounds, compiler of main `8a48ef02`; Pruv time / hand time; allocation count and peak heap equal to hand unless said):

| Cell | old shape rs/rust, rs/llvm | now rs/rust | now rs/llvm |
| --- | --- | --- | --- |
| `codex_ext_facts` L (new cell, collects names) | none | 1.140 | 1.353 |
| `codex_ext_count` L (old `toml_hooks_count`) | 1.080, 1.131 | 1.135 | 1.449 |
| `codex_ext_facts` M (old `toml_hooks_events`) | 1.102, 1.167 | 1.055 | 1.174 |
| `verdict_of` tiny (old `pack_verdict`, other input shape) | 1.171, 1.149 | 0.975 | 1.902 (a view Vec per call, LMAPXR-P5) |

GAPS rows: LMAPXR-P1..P5.
