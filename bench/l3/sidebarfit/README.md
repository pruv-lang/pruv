# LMAP-AFU · Sidebar chip fit

This bench ports `fits` from `src/renderer/pane-sets-sidebar.ts:49–60`
at Lair `fc7754176`. The judge hashes the entire file before extracting
`CHIP_GAP` (4), `ROWS` (1) and the function. The host measures widths and
chooses which ordered sequence to test. Set identity, hidden counts and
the add-button fallback stay with `pick`.

The kernel borrows a slice of finite, nonnegative binary64 widths and
accepts a finite, positive available width. The first wrap rejects the
candidate because the row budget is one. The strict comparison keeps the
half-pixel margin and uses `(occupied + gap) + width`. Successful
placement accumulates `occupied + (gap + width)` as in the source.
Both signed zeros enter the empty-row branch. Fixture decoding preserves
the original binary64 bits.

```sh
python3 bench/l3/sidebarfit/run.py
python3 bench/l3/sidebarfit/run.py --lair-copy /path/to/pinned/lair
```

The default compares the extracted JavaScript and hand Rust on 19 fixed
witnesses and 20,000 seeded candidates. The six oracle mutants cover
the wrap comparison, half-pixel margin, spacing after zero, missing
spacing and both arithmetic association choices. Git mode reads the
pinned blob from `LAIR_REPO` or `~/Projects/lair`. Set `PRUVC_RS` to a
matching release compiler or let the driver build it.

## LMAP-AFU-G1

SPEC R-6t-3 restricts named constants to integer widths and `char`.
The port preserves the named binary64 gap used by the hand function.
Both proof-enabled backends reject it at type checking with
`type/const_type`. The driver checks the same diagnostic on
`repro_f64_const.pruv` and counts all fixtures as excluded in each
blocked compiled lane. Performance measurements require the preserved
shape to compile.
