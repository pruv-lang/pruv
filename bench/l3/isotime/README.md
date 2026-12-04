# LG-TIME-F: ISO time text, limit evidence and budget minutes (Lair @ 17101ad5)

Three Lair functions that use only `Date.parse` and integer time math: whether a limit window's evidence is still
alive (`evidenceAlive`), whether a reset is near (`resetIsNear`), and the minutes shown for a budget
(`budgetShownMinutes`). `Date.parse` is the shared isotime lib (`bench/l3/lib/isotime.pruv`, SPEC R-6k-1:
`iso_from_ms` / `ms_from_iso`, round trip proved at the field level). Hand Rust first (`hand/isotime.rs`), Pruv in the
same structure (`root.pruv`). Node runs the Lair lines as the judge.

## Pieces (Lair commit 17101ad5)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| (judge entries) `new Date(ms).toISOString()` / `Date.parse(text)` | - | `iso_text` / `iso_parse` over `iso_from_ms` / `ms_from_iso` |
| `src/logic/limit-now.ts` `evidenceAlive` | 11-15 | `evidence_alive(checked_at: str, minutes: Option<i64>, now)` |
| same file, `RESET_NEAR_MS`, `resetIsNear` | 97-104 | `reset_near_ms`, `reset_is_near(resets_at: Option<String>, now)` (Rust `&Option<String>`) |
| `src/logic/budget-display.ts` `budgetShownMinutes` | 19-23 | `budget_shown_minutes(active_ms, active_since: Option<String>, now)` |

The judge runs 18 lines in 3 pieces, each asserted once against the files at 17101ad5, plus one appended line
exporting `RESET_NEAR_MS` and `parseIso = s => Date.parse(s)`. The window and budget objects are built in
`judge.mjs` from the case fields. Compiled with `--lib bench/l3/lib` (`--lib` and `--manifest` do not combine).

## Run

```
python3 bench/l3/isotime/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/isotime/run.py --only mutants           # root.pruv and lib mutants on rs/rust
python3 bench/l3/isotime/run.py --only perf --rounds 9   # iso / parse at M 10,000 and L 1,000,000 calls vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 17101ad5:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. Run with `TZ=UTC` set by run.py. Outputs go to `work/` (ignored). Every run also checks the
structure (pub fn names of root.pruv and hand in file order).

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | V8 `Date.parse` also takes non-ISO text: no seconds (`T10:00Z`), 1, 2 or 4+ fraction digits, lowercase `t` / `z`, `+1400`, a space for `T`, a year alone or year-month, expanded `±YYYYYY` years, leading space, no zone (local time), RFC 2822 and free forms (`Jan 1 2020`, `1/2/2020`). The port takes only the two forms Lair writes (`YYYY-MM-DD` and `YYYY-MM-DDTHH:MM:SS[.mmm](Z\|±HH:MM)`, years 0000-9999) and gives None (NaN) for the rest. Lair's texts come from `toISOString`, so the narrower rule is the port's intent. V8 also reads out-of-range ISO-shaped text (`0001-01-32`) again as a legacy date and returns a number; the spec regex range-checks month, day, hour and zone, so such text is None on both sides. | spec.ts (every `Date.parse` is `isoParse`, a regex over the two forms then `Date.parse`) |
| KD-2 | input domain | `window.minutes` is any JS number; the port takes an integer (`Option<i64>`). Fractional minutes are not written by Lair. | case generator (integers only) |
| KD-3 | input domain | `budget_shown_minutes` requires \|activeMs\| <= 2^48 and \|now\| <= 8.64e15. Then the JS sum is a safe integer and `Math.floor(sum / 60000)` equals the floored i64 division (the f64 quotient is within half an ulp, < 2^-16, while a non-integer quotient is at least 1/60000 from the next integer). No f64 is used, so the cell runs on both gates. | `requires` |

No bug rows.

## Results (2026-12-05)

- Source: 18 lines in 3 pieces match 17101ad5 once each.
- Cases (Mac): 149,770 (C 1, I 101,811, Q 23,954, A 8,004, N 8,000, B 8,000; edge pins + 100,000 random instants,
  seed 1). rs/rust and rs/llvm: **0 unexplained differences**. KD-1 judged by spec: 687 (Q 95, A 369, B 223).
  The bad texts include out-of-range ISO-shaped dates that V8 reads again as legacy dates (KD-1).
- Mutants (rs/rust): 20 of 20 killed (8 root, 12 lib): 16 detected by cases, 3 rejected by `ensures` (`near_ms`,
  `leap100`, `digit_hi`), 1 by `assert` (`mar_shift`).
- Structure: 6 pub fns in root.pruv, 6 in hand, same names in the same order.

### Perf (PC Linux lane, 9 rounds, median ns per call, hand and Pruv alternating; ratio = Pruv / hand)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| iso (`iso_text`, 1 alloc per call on both) | 3.428 | 3.397 | 2.202 | 2.161 |
| parse (`iso_parse`, 3/4 `Z`, 1/4 `+09:00`) | 0.785 | 0.812 | 0.728 | 0.709 |

iso cause: the seven fields go through `string_push_int_pad`. rs/rust emits it as `write!(s, "{:0w$}", x)` (core
fmt with a runtime width, about 10 ns a call; foreign_codegen.rs P17), rs/llvm as `@pruv_i64_text` into a 20-byte
buffer (a digit count loop) and then a general append; hand pushes two or three digit bytes straight into the Vec.
The rest of the function is the same integer math. Follow-up row LGTIME-P1 (an int-pad emission for small fixed
widths); not a lane F file in this bundle. parse is below hand.

## Contracts

- lib: `days_from_civil` ensures `days_are`; `iso_from_ms` ensures len 24; `ms_from_iso` ensures only the field and
  result ranges; that it gives the instant of the text is differential-tested against Node (cases I, Q), not
  proved. Round trip `ms_from_iso(iso_from_ms(x)) == Some(x)` is checked by the R-6k-1 spec tests.
- `iso_text`: len 24 on the ISO range. `reset_near_ms`: `result == 172800000`.
- `evidence_alive`, `reset_is_near`: `now` in the JS time range; `|minutes| > 2e11` decided without the product.
- `budget_shown_minutes`: KD-3 bounds; floor on a negative sum written as `0 - (0 - sum + 59999) / 60000`.
