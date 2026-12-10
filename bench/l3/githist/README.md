# githist: LMAP-AT / LMAP-ACK, the git history parsers of Lair

Source: Lair `src/backend/git-history.ts` at commit `dc75b4738` (658 lines). Only the private pure functions are ported;
the async functions (they run git), `pickParent` and `cfg` are out of scope.

| Lair (line)            | port entries                                                                 |
|------------------------|------------------------------------------------------------------------------|
| `FILES_MAX` (10)       | `files_max() -> usize`                                                       |
| `OUTPUT_LIMIT` (15)    | `output_limit() -> usize`                                                    |
| `OID` (16)             | `is_oid(s)`, a byte matcher (40 or 64 of `[0-9a-f]`), `ensures` states it exactly |
| `FS` / `RS` (17-18)    | `fs() -> u8` / `rs() -> u8` (31 / 30; LMAPAL-G2: constants as fns)           |
| `firstLine` (38)       | `first_line(text)`                                                           |
| `checkedPath` (41-45)  | `checked_path(value) -> bool` (a throw is `false`)                           |
| `checkedOid` (47-50)   | `checked_oid(value) -> bool` (a throw is `false`)                            |
| `parseRefs` (73-86)    | `parse_refs(decoration) -> Vec<HistoryRef { name, kind: RefKind, head }>`    |
| `records` (89-93)      | `records(out) -> Vec<String>`                                                |
| `configKey` (173-179)  | `config_key(key)`                                                            |
| `trackCounts` (355-357)| `track_counts(track) -> Track { ahead: usize, behind: usize }`               |
| `parseNameStatus` (493-512) | `parse_name_status(out, cut) -> Vec<CommitFile { path, old_path: Option<String>, kind: Kind }>` |
| `unquote` (595-609)    | `unquote(value) -> Option<String>` (`None` = the port's `wait`, LMAPAT-G1)  |

`Kind` is `Modified / Added / Deleted / Renamed`, `RefKind` is `Branch / Head / Tag / Remote`. Positions are `usize`,
bytes are `u8`, and a search that finds nothing is `None`.

Files: `hand/githist.rs` (hand Rust, written first), `root.pruv` (the port, same 36 fns and 5 types in the same order),
`judge.mjs` (Node judge), `harness.rs` (runs hand and port), `run.py` (the runner).

## Run

```
PRUVC_RS=<pruvc> python3 bench/l3/githist/run.py                 # structure, cases, mutants, perf
PRUVC_RS=<pruvc> python3 bench/l3/githist/run.py --only cases    # or structure / mutants / perf
... --lair-copy DIR    # DIR holds src/backend/git-history.ts at dc75b4738 (lanes without the Lair repo)
```

Without `--lair-copy` the runner reads the file with `git show` from `$LAIR_REPO` (default `~/Projects/lair`).
It cuts the 11 judged ranges (79 lines) by line number, asserts each range's sha256, and adds a short prelude
(`WireError`, `wire`; the copy does not load imports) plus one export line. The result is `work/lair/lair.ts`.
`spec.ts` is the same copy with the KD rules below as method swaps; each swap's count is asserted, and the runner
asserts that no `.trim()`, `.toLowerCase()` or `toString('utf8')` is left. Node strips the types and runs the copy.

## Judge

`judge.mjs` prints `<ts>\t<spec>` per case. Hand and port must equal the spec column. When the spec says `wait`
(LMAPAT-G1), the hand must equal the Lair column (lossy decode) and the port must print `wait`. The judge also asserts
the result shapes: `{path, kind}` or `{path, oldPath, kind}`, `{name, kind}` or `{name, kind, head: true}`, and
`checkedPath` / `checkedOid` return the same value they were given.

Boundary cases:
- parseNameStatus:
  - an empty status token (`\0a\0`, `\0\0`)
  - a record cut mid-way (`R100\0o`, `R100\0o\0`, `M`)
  - `cut` true and false
  - FILES_MAX at 1999 / 2000 / 2001 files, each whole, without its last NUL, and cut mid-record
- parseRefs:
  - the arrow with `\n`, `\r`, U+2028 and U+2029 (`.` rejects them), and U+0085 (`.` accepts it)
  - `refs/remotes/o/HEAD`, `refs/remotes/HEAD`, `HEAD`, and an empty arrow name
  - NBSP / U+3000 / VT / FF around tokens
- trackCounts: 2^53 - 1, 2^53 and 2^53 + 1, 20 and 30 digit numbers, leading zeros, Arabic and full-width digits.
- unquote:
  - valid octal UTF-8 (`\303\244`, 3 and 4 byte sequences)
  - invalid octal (`\377`, a lone lead, a lone continuation byte, an overlong form, a surrogate, a value above U+10FFFF)
  - `\400` and `\8` (not octal)
  - truncated escapes, `"`, `""`, and a BOM
- firstLine: an emoji at UTF-16 units 298-301, NBSP / U+3000 / U+2028 / U+0085 lines, CRLF.
- checkedPath:
  - 4096 / 4097 units, counted in ASCII, `é` (1 unit, 2 bytes) and emoji (2 units, 4 bytes)
  - drive letters (`C:`, `c:/x`, `1:x`, `é:x`)
  - `.`, `..`, `...`, `//`, `\0` and `\`
- checkedOid: 39 / 40 / 41 / 63 / 64 / 65 hex digits, upper case, a trailing `\n` (the regex has no `m` flag).

There are about 600 random cases per function (seed 1), plus 6 fixed cases: a dropped `origin/HEAD` next to
`origin/main`, `R\0a\0` with `cut` true and false, and `configKey` of `a.`, `.b`, `A.B.C`.

## Behaviour: intent, bug, accident

Intent (the port keeps it):
- `parseNameStatus`:
  - R makes `renamed` with `oldPath`. C makes `added` without `oldPath` (a copy shows as a new file).
  - A rename or copy with no `to` token stops the parse.
  - `cut` drops the last file, because a `-z` output cut at OUTPUT_LIMIT leaves a part record.
  - A trailing empty token is dropped.
- `records`: the piece after the last RS is dropped (an unfinished record), and leading `\n`s are stripped.
- `parseRefs`:
  - splits on `", "` only
  - drops `refs/remotes/*/HEAD`
  - skips unknown tokens (`grafted`, `refs/stash`)
  - `HEAD -> refs/heads/` with an empty name does not match `.+` and is dropped
- `configKey`: the section and the key are lowered, the subsection keeps its case (git config rules).
- `checkedPath`: the 4096 limit counts UTF-16 units. The port counts them by hand (`utf16_len`). The drive-letter test
  is a byte loop.
- `checkedOid`: `typeof value !== 'string'` cannot be reached from typed callers. The port takes `str`, so it is not
  ported.

Accident (Lair behaviour the port keeps, judged as is):
- `parseNameStatus`: an empty status token has `code === undefined`, so it is read as `modified` with the next token as
  its path.
- `parseRefs`: `.` in `/^HEAD -> (refs\/heads\/.+)$/` rejects `\n`, `\r`, U+2028 and U+2029. Such an arrow token then
  matches none of the other forms and is dropped. U+0085 is accepted. The port's `is_terminator_at` does the same.
- `unquote('"')`: `"` both starts and ends the text, so it returns `''`.

KD rows (the port's rule differs; the spec judge holds the rule, 595 cases differ from Lair):
- KD-1 `trim()`: the port trims ASCII 9-13 and 32 only. Unicode white space (NBSP, U+3000, U+2028, U+0085 ...) stays.
  This affects `firstLine` (twice) and `parseRefs`.
- KD-2 `toLowerCase()`: the port lowers ASCII only (`İ`, `É`, `Σ`, `ẞ` and the Kelvin sign keep their case). There are
  4 sites in `configKey`.
- KD-3 `slice(0, 300)` in `firstLine` can cut a surrogate pair and leave a lone high surrogate, which UTF-8 cannot hold.
  The port cuts at the last whole char at or under 300 units. Spec: `cutA` drops that trailing high surrogate. (Bug.)
- KD-4 `Number(digits)` loses precision above 2^53. The port saturates at 2^53. Spec: `Math.min(Number(..), 2 ** 53)`.
  (Accident; git ahead/behind counts never get there.)

### configKey: byte slices equal the UTF-16 slices

`first` and `last` are the first and last positions of `.` (U+002E). In UTF-16 `.` is one unit and is never part of a
surrogate pair. In UTF-8 the byte 0x2E is never inside a multi-byte sequence: lead bytes are >= 0xC2 and continuation
bytes are 0x80-0xBF. So the k-th `.` is the same character in both encodings. `[0, first)`, `[first, last)` and
`[last + 1, end)` hold the same characters whether they are cut by units or by bytes. Lowering ASCII byte by byte never
touches a byte of a multi-byte char. So the port's byte slices give the UTF-8 of Lair's UTF-16 slices.
`ensures len(result) == len(key)` holds because ASCII lowering keeps every byte in place.

## Gaps

- LMAPAT-G1 (new, not in GAPS.md): Pruv has no lossy UTF-8 decode, so `Buffer.from(bytes).toString('utf8')` cannot be
  ported. Probe `return string_from_utf8_lossy(b);` →
  `{"stage": "type", "code": "unknown_fn", "message": "unknown function string_from_utf8_lossy"}`.
  - The port returns `None` when the bytes are not UTF-8 (`utf8_valid`), and the harness prints `wait`.
  - The spec swaps the `toString('utf8')` call for a fatal `TextDecoder` (with `ignoreBOM`) that returns `WAIT`. 278 cases are `wait`.
  - The hand uses `String::from_utf8_lossy`, which equals Node's lossy text on all 278 cases.
  - Valid-UTF-8 outputs are judged as usual.
- LMAPAL-G2: the constants are fns.
- LMAPPLAN176-G1: no `ref` enum params, so `new_ref` takes `RefKind` by value (hand too).
- Language-forced spellings (not structure differences): `match` where the hand writes `unwrap_or` / `if let` /
  `let else` / `is_some()`; `i64(..)` at `subview`, `is_char_boundary`, `eq_range`, `alloc`, `vec_truncate`
  (LMAPAAG-G1); `copy_span`'s boundary check never fires.

## Results (PC Linux, main bdbe6125 + the LMAP-ACK re-port, 2026-12-11)

- Structure: 0 differences from the hand (36 fns, 5 types).
- Cases: 5281 (K 1, N 698, R 646, C 616, G 626, T 622, U 640, F 626, P 641, O 165), 6 of them fixed cases added by this
  re-port.
  - rs/rust and rs/llvm both have **0 unexplained differences**.
  - KD cases: 595 (R 56, G 390, T 7, F 142). LMAPAT-G1 `wait`: 278.
- Mutants: 15 of 15 killed (3 rejected by the verifier, 12 detected by cases).
  - Rejected: `ws_no_vt` (ensures), `arrow_cr` (ensures), `octal_top` (elem_range).
  - Detected: `arrow_2029`, `remote_head`, `cut_off`, `copy_renamed`, `status_code`, `pair_units`, `path_bytes`,
    `count_cap`, `records_nl`, `mid_lower`, `arrow_not_head`, `track_swap`.
- Perf smoke: median of 9 alternating rounds, ratio Pruv / hand.

| cell | size | rs/rust time | rs/llvm time | rs/llvm peak heap | allocs (Pruv / hand) |
|------|------|--------------|--------------|-------------------|----------------------|
| NM parse_name_status | 2,000 files, 85 KB | 0.94 | 1.36 | 1.61 | 2271/2271, llvm 2272/2271 |
| NL parse_name_status | 200,000 files, 9.1 MB | 0.97 | 1.37 | 1.53 | 224872/224872, llvm 224873/224872 |
| CM records | 100 KB | 1.29 | 1.02 | 1.00 | 450/450 |
| CL records | 4 MB | 1.18 | 1.03 | 1.00 | 17427/17427 |

rs/rust peak heap is equal in every cell. Every cell over 1.0x has a row (LMAPACK-P1..P8).

**rs/llvm parse_name_status memory and time.** The entry returns `Vec<CommitFile>`. The llvm element carries a tagged
`Option<String>` (64 B, the Rust struct is 56 B), so the generated Rust binding converts the result into a second Vec:
one more allocation and both buffers alive at the peak. The source shape is the hand's; the cost is in the binding.
The rs/rust `records` ratios (1.29 / 1.18, 0.99 / 0.94 before the re-port) were not profiled.
