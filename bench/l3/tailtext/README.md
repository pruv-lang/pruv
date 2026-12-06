# LMAP-CX: tail text helpers (Lair engine-import tail.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**a5814a70**, on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair a5814a70 `src/backend/engine-import/tail.ts` | port | entry |
|---|---|---|
| l110-112 `str` | host half only (the host reads `unknown` and passes a `str`) | - |
| l131-134 `oneLine` | one byte pass | `one_line(text: str, max: i64) -> String` |
| l136-139 `validThread` | byte loop | `valid_thread(thread: str) -> bool` |
| l141-145 `clipBytes` | borrowed prefix, one copy | `clip_bytes(text: str, max: i64) -> String` |

Not ported: `record`, `parseLine`, `isoOf`, `mapLimit`, and the fs / async half.

Files: `hand/tailtext.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/tailtext/run.py                 # structure, cases, mutants, perf
python3 bench/l3/tailtext/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/tailtext/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show a5814a70:<file>`), or `--lair-copy DIR`
holding `src/backend/engine-import/tail.ts`. The four ranges are asserted by line number, first line and sha256 before
`lair.ts` is written. Perf runs on the Mac (the Linux lane is not for perf).

## Design

- JS `\s` is the exact table fn `space_at`: TAB, LF, VT, FF, CR, SP, U+00A0, U+1680, U+2000..=U+200A, U+2028, U+2029,
  U+202F, U+205F, U+3000, U+FEFF, matched on their UTF-8 bytes. Not `char::is_whitespace` (U+0085 differs, U+FEFF
  differs). `.trim()` uses the same set, so no second pass is needed: a gap is emitted only when a later run starts.
- Units: UTF-16 units counted from UTF-8 lead bytes once (`width`, copied unchanged from bench/l3/chunks "Unit choice").
- `requires 0 <= max` on both text entries: every caller passes 120 (qwen, opencode, grok, claude, codex) or
  `Math.max(0, room)` / `IMPORT_LIMITS.reply` (tail.ts l322, l347). A negative `max` (JS counts from the end) is
  unreachable.

## Contracts

- `one_line`: `len(result) <= len(text)`; for printable-ASCII text the result is the whole text when it fits and exactly
  `max` bytes otherwise (so an always-empty result fails). `space_at` has exact ensures for each length.
- `valid_thread`: exact (length 1..=128, first byte alnum, the rest alnum / `_` / `-`).
- `clip_bytes`: the whole text when it fits; else a prefix of at most `max` bytes with no trailing `EF BF BD`; for ASCII
  text exactly `max` bytes.
- Mutants named `one_empty`, `clip_empty`, `clip_fit_empty` (always-empty results) are rejected by `ensures`.

## Intent / bug / accident

| behaviour | class | port |
|---|---|---|
| whitespace runs folded to one space, ends trimmed, cut at `max` UTF-16 units | intent | same |
| `slice(0, max)` cutting inside a surrogate pair keeps a lone high surrogate (encodes as `EF BF BD`) | bug | KD-1 |
| `validThread` rejects all non-ASCII and anything over 128 units | intent | same |
| `clipBytes` drops the broken char at a byte cut | intent | same |
| `clipBytes` also strips *real* U+FFFD at the cut end (the regex cannot tell them from the decode's) | accident, kept | same |

KD-1: when the cut lands inside a 4-byte char, the port stops before it; the TS keeps the lone high surrogate. The judge's
spec column is the TS result with a trailing lone high surrogate dropped (so a space before it stays, as the TS has it
too). 228 of 11,093 cases.

The FFFD strip is kept: the text comes from engine logs, a real U+FFFD at the cut end almost always came from an earlier
lossy decode, and dropping it changes nothing a reader needs; the port matches the TS byte for byte, so no KD row.

## Results (2026-12-05)

- Structure: 8 fns in root.pruv, 8 in hand, same names in the same order.
- Cases (PC Linux lane): 11,093 cases (O 5,249 / V 1,489 / C 4,355), rs/rust 0 and rs/llvm 0 unexplained differences.
- Mutants: 23/23 killed (20 rejected by the verifier on the Linux lane, `gap_once` and `gap_unit` detected by cases;
  the 3 always-empty mutants rejected on the Mac).
- Perf (smoke, loaded; Mac, load average 7-25, 7 rounds, median, Pruv / hand):

| cell | rs/rust | rs/llvm | allocs per round (both) |
|---|---|---|---|
| one200 M / L | 1.010 / 0.993 | 1.061 / 1.037 | 55,000 / 5,500,000 |
| one4k M / L | 0.987 / 0.989 | 1.074 / 1.055 | 60,000 / 6,000,000 |
| clip64 M / L | 1.082 / 0.971 | 1.092 / 1.058 | 10,000 / 1,000,000 |
| clip4k M / L | 0.809 / 0.974 | 1.048 / 1.041 | 10,000 / 1,000,000 |

All cells are under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | clip4k cell=L | 0.996 (0.985-1.028) | noise band (under median) |
| rs/rust | clip64 cell=L | 0.980 (0.915-0.985) | at or under hand |
| rs/rust | one200 cell=L | 0.923 (0.919-0.934) | at or under hand |
| rs/rust | one4k cell=L | 0.925 (0.921-1.111) | noise band (under median) |
| rs/rust | clip4k cell=M | 0.995 (0.984-1.029) | noise band (under median) |
| rs/rust | clip64 cell=M | 0.979 (0.979-0.979) | at or under hand |
| rs/rust | one200 cell=M | 0.931 (0.898-0.941) | at or under hand |
| rs/rust | one4k cell=M | 0.935 (0.909-0.938) | at or under hand |
| rs/llvm | clip4k cell=L | 0.422 (0.386-0.434) | at or under hand |
| rs/llvm | clip64 cell=L | 0.974 (0.908-0.987) | at or under hand |
| rs/llvm | one200 cell=L | 1.130 (1.050-1.137) | over hand in every run |
| rs/llvm | one4k cell=L | 1.155 (1.124-1.185) | over hand in every run |
| rs/llvm | clip4k cell=M | 0.383 (0.376-0.474) | at or under hand |
| rs/llvm | clip64 cell=M | 0.978 (0.916-0.978) | at or under hand |
| rs/llvm | one200 cell=M | 1.125 (1.098-1.132) | over hand in every run |
| rs/llvm | one4k cell=M | 1.131 (1.096-1.442) | over hand in every run |

LG-USIZE: positions usize, bytes u8
