# LMAP-CN: release notes seen (Lair @ f5eacd9d)

The stored "release notes seen" setting: the version pattern, the settings read (`readReleaseNotesSetting`) and the
snapshot view (`releaseNotesView`). Hand Rust first (`hand/relnotesseen.rs`), Pruv in the same structure (`root.pruv`),
contracts pin the boundaries. Node runs the Lair file as the judge.

## Pieces (Lair commit f5eacd9d)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/release-notes-state.ts` `RELEASE_VERSION_PATTERN` | 8 | `release_version_ok(s: str) -> bool`: one forward byte loop (three runs of 1..5 ASCII digits joined by `.`, then the end) |
| same file, `readReleaseNotesSetting` | 13-19 | `seen_kept` (shared predicate), entries `release_notes_read_kind` (0 `{}`, 1 seen only, 2 off only, 3 both) and `release_notes_read_seen` (the kept seen, '' when none) |
| same file, `releaseNotesView` | 22-24 | `release_notes_view_seen(seen: Option<String>) -> Option<String>` (read `&Option<String>`, R-6f-15), `release_notes_view_seen_pair(has, seen)` (the same as a pair, as in the hand Rust), `release_notes_view_show(set, show)` |

Host side (not ported): `isRecord` (line 10) and the `unknown` reads only feed the flags `is_record`, `seen_is_string`,
`seen` ('' when not a string) and `show_is_false`; the host builds the result objects from the kind code and the field
entries. Callers for context: `src/backend/store.ts:67` (settings read), `src/backend/service.ts:143` and
`src/backend/remote-meta-settings.ts:12` (snapshot), `src/backend/inputs/settings.ts:16` (input check uses the pattern).
The judge runs the whole file (24 lines), asserted equal to the file at f5eacd9d; Node erases its `import type` line.

## Run

```
python3 bench/l3/relnotesseen/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/relnotesseen/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/relnotesseen/run.py --only perf --rounds 5   # smoke: M (100 strings) and L (100,000 strings) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show f5eacd9d:...`), or `--lair-copy DIR` holding
`src/backend/release-notes-state.ts` at that commit. `PRUVC_RS` selects an existing compiler. Outputs go to `work/`
(ignored). Every run also checks the structure (fn names of root.pruv and hand in file order).

Case forms: `P` the pattern on one string; `R` a stored value (non-records: undefined, null, array, string, number,
boolean; records with each `seen` form: absent, number, boolean, null, array, object, undefined, or a string, and each
`showAfterUpdate` form: absent, false, true, 0, 'false', null, undefined; an extra key); `V` / `W` the view (value
undefined or a record with or without `seen` / `showAfterUpdate`), `V` through the `Option<String>` entry, `W` through
the pair entry. Strings cover 1..5 and 6+ digits per part, empty parts, extra and missing dots, signs, spaces, a trailing
new line (`$` without `m` does not match before it), non-ASCII digits (`٣`, `７`; `\d` is ASCII without `u`), emoji.

## Known differences

None. The pattern has no `u` flag, so `\d` is ASCII only and any non-ASCII byte fails on both sides; JS `$` without `m`
is the end of input, as the port's `k == n`. No bug or accident rows.

## Results (2026-12-05, PC Linux lane; the Mac gave the same case counts)

- Source: 24 lines (the whole file) match f5eacd9d.
- Cases: 4059 (P 1498, R 1495, V 533, W 533; boundary pins + 3000 random, seed 1).
  rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**. Both back ends build the same
  root.pruv and run the `V` cells through the `Option<String>` entry (rs/llvm since LG-OPT-STR-L; 2026-12-05 Mac rerun:
  4059 cases, 0 unexplained differences on both, no cells off).
- Mutants (rs/rust): 14 of 14 killed, none survived: 10 rejected by `ensures`, 4 by `invariant_preserved`.
- Structure: 7 fns in root.pruv, 7 in hand, same names in the same order. Diff 0.

### Perf (smoke, loaded; 5 rounds, median, hand and Pruv alternated; ratio = Pruv / hand; 0 allocs both)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `release_version_ok` | 1.025 | 1.052 | 0.932 | 0.966 |
| `release_notes_read_kind` | 1.078 | 1.102 | 0.994 | 0.927 |

Every cell is under 1.5x: smoke only, counted in REMEAS-n.

## Contracts

- `release_version_ok`: true implies 5 <= len <= 17, every byte a digit or `.`, first and last byte digits; every
  `d.d.d` of five bytes is true (so an always-false body fails).
- `seen_kept`: false unless record and string; true for '' and for any five-byte `d.d.d`; true implies '' or 5..17 bytes.
- `release_notes_read_kind`: 0..3; 0 for a non-record; bit 2 exactly `show_is_false` on a record; bit 1 off for a
  non-string seen, on for '' and five-byte `d.d.d`.
- `release_notes_read_seen`: '' or a byte copy of `seen`; length 5 for a five-byte `d.d.d`; '' for a non-record or
  non-string; never 1..4 or 18+ bytes.
- `release_notes_view_seen`: some exactly when the input is some. `_pair`: some exactly when `has`, then a byte copy.
- `release_notes_view_show`: `result == !(set && !show)`.

## Gaps

- LMAPAH-G1: the object result of `readReleaseNotesSetting` (a struct with an owned `String` field) is not an entry
  result yet (LG-REC-OUT-F not on main); port: the kind code + the seen field entry.
- `release_version_ok` cannot be named in another fn's contract (`call_in_contract`: str params are not expandable), so
  `seen_kept` / `read_kind` / `read_seen` pin the five-byte `d.d.d` case and the length bounds inline.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | ok 100s | 1.101 (1.057-1.111) | over hand in every run |
| rs/rust | kind 100s | 1.175 (1.142-1.182) | over hand in every run |
| rs/rust | ok 100000s | 1.025 (1.005-1.040) | over hand in every run |
| rs/rust | kind 100000s | 1.113 (1.084-1.172) | over hand in every run |
| rs/llvm | ok 100s | 0.946 (0.917-0.960) | at or under hand |
| rs/llvm | kind 100s | 0.970 (0.933-0.993) | at or under hand |
| rs/llvm | ok 100000s | 0.880 (0.874-0.917) | at or under hand |
| rs/llvm | kind 100000s | 0.946 (0.925-0.967) | at or under hand |
