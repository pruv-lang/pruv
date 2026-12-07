# migrules (LMAP-SF)

Pure port of Lair `src/renderer/migrate-rules.ts` at `ba0065e5`,
using the staged source in `.sub/sf`. Pruv base: `94a62b10`.

- Lines 31–59 and 82–117 select tool titles, action text, known codes,
  applied actions and reason flags, candidate sections, and user kinds.
- Lines 192–244 determine the run button, effective and forced engine boxes,
  first-write paths, and ordered group-radio selection.
- Lines 397–403 resolve names from candidates or strip the outer key segments.

The ordered key vector represents a JS Set of unique keys. A re-pick retains
its position, and a later re-add after deletion goes to the end. An empty
group represents both absent and empty groups, which are false in the source.
A toggle key identifies the first matching scan row. An unknown toggle key
leaves the selection alone because the UI invokes toggle with a current
candidate. Stale picked keys still count toward the run button. Target order
and duplicate paths are preserved. The name fallback walks UTF-8 bytes with
`u8` and `usize` in hand Rust (LMAPHE-S1). ASCII colons give the same slice
boundaries as the source split and join.

The host renders translation keys and applied reasons and supplies scan rows,
common targets, and UI state. DOM, preview, code view, scan/apply requests,
and timers remain host concerns. The Node judge runs the pinned TypeScript
with small DOM and translation stubs. Text is encoded as hex UTF-8 only in
the judge/harness protocol.

- LMAPSC-G1 uses an `Unset` enum variant for missing source engines and tools.
- LMAPSC-G2 uses a flat choice result for the run button and engine box fields.
  The two extra-engine flags encode the host's set (R-6e-27 / GAPFIX-7).
- LMAPKG-G1 uses a linear scan for ordered string membership.
- MAIN-RI1 / LMAPSD-P1 use one output vector per toggle, rebuilding in order.
- LMAPKI-C1 / LMAPKK-C1: contracts bound vector lengths. The judge checks
  string contents, group replacement, and ordering.
- GAPFIX-3C / GAPFIX3C-N1 / LMAPRV-P1 leave LLVM toggle, choice, and name
  performance off-gate because the entries validate record vectors per call.
  These cells remain in the two-backend differential runner.

From the repository root, run:

```sh
python3 bench/l3/migrules/run.py cases
python3 bench/l3/migrules/run.py mutants
python3 bench/l3/migrules/run.py perf --rss
```

Use a built `pruvc-rs`, Rust, a C compiler, and Node with
`stripTypeScriptTypes`. `--lair-copy` defaults to `.sub/sf`.
`--backend` and `--cell` select smoke measurements. Toggle and choice use
medium fixtures with up to 400 candidates, 200 picked keys, and 20 targets.
Name lookup uses small fixtures, while section and code cells use small
dispatch tables. GNU `time -v` supplies Linux maximum RSS. Per-allocation
counts are outside this harness.

## Status

- Build and differential cases: 1204 cases on rs/rust and rs/llvm, 0 hand and 0 Pruv mismatches.
- Judge-killed mutants: 42/42 on both back ends.
- Smoke (PC Linux, 9 rounds, `--rss`), time and RSS relative to hand Rust:
  rs/rust toggle 0.91x, choice 1.09x, name_of 1.59x, section_of 0.62x,
  rule_code 0.96x (RSS 1.00-1.01x). rs/llvm section_of 1.00x, rule_code 1.18x;
  off-gate toggle 1.84x, choice 4.86x, name_of 43.6x (RSS 1.00-1.01x).
  Cells over 1.0x are recorded in `work/lgapplan/GAPS.md` as LMAPSF-P1.
- The toggle's output vector is rebuilt per call; the host keeps in-place
  edits of the selection (MAIN-RI1, 1 case).
- `title_of` and the key copies go through one small helper (`copy_text`,
  a `str` binding) because a `String` field place cannot be passed to
  the `string_from` builtin (LMAPSF-G1).
- No audit: no new semantics beyond the existing gap rows.
