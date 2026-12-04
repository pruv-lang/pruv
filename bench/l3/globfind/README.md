# bench/l3/globfind — LMAP-BD: project file globs, line splits and replace expansion from Lair

Lair source: `/Users/spica4345/Projects/lair` at commit **7afd7290** (7afd7290735935b55a631e28d4279b24fb3536c3), read
only. Only the pure pieces of `src/backend/project-files.ts` are ported; there is no IO. The hand Rust
(`hand/globfind.rs`) was written first; `root.pruv` ports it with the same 31 functions in the same order.

| Piece (project-files.ts at 7afd7290) | Hand Rust | Pruv (`root.pruv`) |
|---|---|---|
| `LINE_TEXT` (28) | `line_text() -> i64` | `pub fn line_text()` (`pub const` is not exported, LMAPAL-G2) |
| `splitGlobList` (49) | `split_glob_list(&str) -> Vec<String>`, `is_space` | same; one pass, an item is pushed trimmed |
| `globSource` (63) | `glob_source(&str) -> String`, recursive on `{a,b}` alternatives; `escaped`, `push_escaped`, `glob_meta`, `index_of` | same, recursive with `decreases len(glob)` (each alternative is a strict `subview` of `glob`) |
| `globRegexes` (104), source text only | `glob_regex_empty` / `glob_regex_file` / `glob_regex_dir` + `body_lo`, `body_hi`, `glob_regex` | same; `RegExp[]` is split into a flag and two texts (LMAPAH-G1 / LG-11) |
| `splitLines` (134) | `split_lines_lines`, `split_lines_seps` | same; the `{ lines, seps }` record is one entry per field (LMAPAH-G1 / LG-11) |
| `replaceMatcher` (141), `regex == false` | `literal_source(&str) -> String` (the escaped source) | same; the regex compile and its `regexInvalid` throw are not ported |
| `expandReplacement` (164) | `expand_replacement(..)`, `is_digit`, `group`, `name_is` | same; `found` comes as columns (below) |
| `clipLine` (181) | `clip_line_text`, `clip_line_offset` + `unit_len`, `clip_offset`, `unit_slice` | same; one entry per result field |
| `checkName` (188) | `check_name(&str) -> bool` (false = throws `nameInvalid`), `lower` | same |
| `writeParts` (194) | `write_parts_code(&str) -> i64` (0 ok, 1 `pathInvalid`, 2 `nameInvalid`), `write_parts`, `rel_end` | same |

Contracts pin the boundaries (57 `ensures`, 13 `requires` on the `pub` entries), for example: `split_glob_list` gives at most
`len(text)` items and none for white space only; `glob_source` grows at most 8x and copies plain lower-case letters
as they are; `glob_regex_empty` is true for `""` and false for a plain unrooted pattern without a trailing `/`;
`split_lines_*` give one entry when there is no `\n`; `literal_source` grows at most 2x; `expand_replacement`
copies a replacement without `$`; `clip_line_offset` is 0 when `end <= 300` or the line is short; `check_name` is
false for `""`, `.`, `..` and any NUL or `\`; `write_parts_code` is 1 for `""` and for an all-`/` path.

## Boundary decoding

- Texts are walked as UTF-8 bytes where the TS tests only ASCII units (`globSource` walks `glob[i]` per UTF-16 unit,
  `splitGlobList` per code point; every test is an ASCII unit and every cut sits next to an ASCII byte, so the pieces
  are the same strings). `.length` limits (`checkName` 255, `writeParts` 4096) and clipLine positions count UTF-16
  units (`unit_len`, `unit_slice`).
- `expandReplacement`'s `found` is passed as columns: `matched`, the byte `index` of the match in `line` (the
  judge passes the UTF-16 index to the TS and the harness the byte index to both lanes), `groups` + `group_has`
  (`found[k]` or `undefined`; no `Option<String>` param, LMAPAS-G1), `has_named` (`found.groups !== undefined`)
  and `names` + `named` for the named groups (no string-keyed map, LG-16; no Vec of records, LMAPAM-P1). The named
  lookup is a linear scan (the null-prototype object has own keys only).
- `clipLine`'s `start` / `end` are `i64` (`-2^53 <= start <= 2^53`); NaN and fractions are not ported (no f64 at
  the entry, so LG-20 / LG-26 / LMAPAR-G1 are not hit).
- Head room `requires` (unreachable in Lair, where a string is at most 2^29 units): `glob_source` and
  `literal_source` take up to 2^30 bytes, `glob_regex_*` 2^29, `expand_replacement` a line and a replacement up to
  2^20 bytes, `clip_line_*` 2^39 bytes, `split_lines_*` and `write_parts` below 2^40.

## Intent / bug / accident

| TS behaviour | Kind | Port |
|---|---|---|
| `splitGlobList`: a `}` without an open `{` does not go below depth 0; `,` inside `{}` does not split | intent | same |
| `splitGlobList`: `trim()` with the JS white space set | intent | ASCII set only: **KD-1** (NBSP, U+1680, U+2000-200A, U+2028/9, U+202F, U+205F, U+3000, BOM are trimmed by JS, kept by the port) |
| `globSource` `[`: the close `]` is searched from `i + 2`, so `[]]` is a class holding `]`; no close gives `\[` | intent | same |
| `globSource` `[!..]` / `[^..]` negate; the body escapes only `\`, `]`, `^` | intent | same |
| `globSource` `**` at the end after `/`: `out.slice(0, -1)` drops the last pushed character. After `a/` that is the `/`; after a `**/` (`**/**`) it is the `?` of `(?:.*/)?`, giving `(?:.*/)(?:/.*)?` | accident (the slice assumes a `/` was pushed), kept | same (`string_truncate`) |
| `globSource` an unclosed `{` gives `\{` and goes on; the alternatives recurse | intent | same, recursive |
| `globRegexes`: `^\.?\/` cuts one `./` or `/`, trailing `/`s are cut; an empty body gives `[]`; an unrooted body gets `**/` unless it starts with it | intent | same |
| `replaceMatcher` literal: escapes `.*+?^${}()|[]\` (not `-` or `/`, which need no escape outside a class) | intent | same |
| `expandReplacement`: `$10` with one group is group 1 + `0`; `$0`, `$00`, an unknown `$n` stay as written; `$<..>` stays as written when `found.groups` is undefined; an unmatched group gives `''` | intent (JS `GetSubstitution`) | same |
| `clipLine`: `slice` can cut a surrogate pair at either end (the lone half shows as U+FFFD) | accident | the cut pair is left out: **KD-3** |
| `clipLine`: NaN / fractional `start` | accident, not ported | `i64` |
| `checkName`: `toLowerCase() === '.git'` | intent | A-Z fold only; no other code point lower-cases to `.`, `g`, `i` or `t` alone |
| `writeParts`: a leading `/` or `//` gives an empty part, which `checkName` refuses | intent (absolute paths and empty names are refused) | same |

KD rows (judged by `spec.ts`, which is `lair.ts` with the port's rule): KD-1 177 cases, KD-3 156 cases. Any other
difference is unexplained.

## Structure

`run.py` checks that `root.pruv` and the hand have the same fn names in the same order: 31 and 31, diff 0.
The loops, branches and pushes are the same in both. Where they differ:

- `group`: the hand returns `&str` (`groups[m - 1]` or `""`); Pruv returns no borrowed text and `string_push_str`
  takes no `Vec<String>` element (`type/foreign_owned_type`, LG-14), so Pruv's `group(take out, text: str, has)`
  appends the pick itself. It also leaves out a text that would pass the 2^40 head room (the element length can not
  be in a caller contract, LG-14); the hand has no such line, unreachable.
- `name_is` (both sides): the `$<name>` key test. A `Vec<String>` element is read only as a direct `str` argument
  (LG-14): `string_eq(vec_get(..), subview(..))` is `type/view_context`, `eq_range` on an element is
  `type/foreign_owned_type`. Copying the name into a scratch `String` instead cost 2 more allocations per call and
  1.03-1.06 on rs/rust expand L, so the test is a fn on both sides (0 extra allocations, 0.94-0.97).
- `expand_replacement` returns early when the output passes 2^39 bytes (LG-14 again: group lengths are not in the
  contracts); the hand has no such line, unreachable.
- `glob_source`: the recursive result is bound as `let alt: str = string_into_str(glob_source(..))` before the push
  (a call result `String` is not a catalog `str` argument); the hand pushes `&glob_source(..)`.

## Results (2026-12-04)

Cases (Mac): 6966 cases (seed 1: pins + 6000 random), Node judge on the TS at 7afd7290.
- rs/rust: 0 unexplained differences; KD-1 177, KD-3 156.
- rs/llvm: 0 unexplained differences; KD-1 177, KD-3 156.
- The hand alone against the judge: the same counts.

Mutants (Mac): 34 string edits of `root.pruv`, 34 killed: 19 detected by the cases, 15 rejected by the verifier.

Perf, PC Linux x86_64 lane (`linuxrun.sh`), ratio = Pruv / hand median, two runs of the final code (21 and 31
rounds); allocations equal in every cell:

| Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| split | 1.127 / 1.129 | 1.120 / 1.095 | 0.886 / 0.818 | 0.925 / 0.949 |
| source | 1.064 / 1.050 | 1.147 / 1.089 | 0.944 / 0.929 | 0.939 / 0.971 |
| lines | 1.105 / 1.123 | 1.143 / 1.074 | 0.890 / 0.892 | 0.925 / 0.951 |
| clip | 1.004 / 1.010 | 1.014 / 1.026 | 0.986 / 0.975 | 0.992 / 0.985 |
| expand | 0.895 / 0.944 | 0.961 / 0.968 | 3.889 / 3.778 (off gate) | 1.459 / 1.474 (off gate) |

- rs/rust split and lines are over 1.05: **LMAPAY-P1**. Each `v = vec_push::<String>(move v, ..)` goes through the
  by-value helper (the Vec header moves out and back, plus the 2^40 guard), while the hand pushes in place. The
  generated bodies are otherwise the hand line for line, and rs/llvm (in-place push) is 0.82-0.95. Before the
  `name_is` change the same split / lines bodies measured 0.88-0.97 on rs/rust, because the hand's own time moves
  (split 739-1006 ns) with the binary layout. A run with `-Cllvm-args=-align-loops=64` (`--rustc-arg`) gave split
  0.98 / 1.02, lines 1.23 / 1.16. VEC-PUSH-1 (branch -7903, not merged here) lowers this push to an in-place push.
- rs/rust source is 1.05-1.15 (1.21 / 1.28 with aligned loops): **LMAPBD-P1** (new, the String side of LMAPAY-P1).
  Every `out = string_push_str(move out, ..)` / `string_push_char` on a local is emitted as
  `{ let mut s = out; s.push_str(..); s }` or a by-value helper. The hand pushes in place. rs/llvm is 0.93-0.97.
- rs/llvm expand: **LMAPAU-P1** (rs/llvm rewraps `Vec<String>` params per call), off the gate. M has one token, so
  the per-call cost shows as 3.8x. L went from 1.01-1.07 (scratch copy) to 1.46-1.47 with `name_is`, because each
  key test passes a `Vec<String>` element to a user fn. That cost is recorded for lane L. rs/rust expand improved
  and its allocations are now equal.

## Gaps cited

- LMAPAU-P1: rs/llvm expand, off the gate (above).
- LMAPAY-P1: rs/rust split / lines (above).
- LMAPBD-P1 (new): rs/rust String push on a local by value (source, above).
- LG-14: `Vec<String>` elements only as a direct `str` argument (`group`, `name_is`, the 2^39 guard).
- LMAPAH-G1 / LG-11: record and `RegExp[]` results split per field.
- LMAPAL-G2: `LINE_TEXT` as `line_text()`.
- LMAPAS-G1, LMAPAM-P1, LG-16: `found` as columns.
- Not hit:
  - LMAPAT-P1: no `Option<String>` record.
  - LMAPBB-G1.
  - LG-19: no NFC.
  - LG-20, LG-26 and LMAPAR-G1/G2: no f64, and no static text `let` in branches.

## How to run

```
python3 bench/l3/globfind/run.py                  # structure, cases, mutants, perf
python3 bench/l3/globfind/run.py --only cases     # judge + both backends
python3 bench/l3/globfind/run.py --only mutants
python3 bench/l3/globfind/run.py --only perf --cells M,L --rounds 21
python3 bench/l3/globfind/run.py --lair-copy DIR  # a dir holding src/backend/project-files.ts at 7afd7290
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/globfind/run.py --only perf --rounds 21'
```

Needs `node` (with `stripTypeScriptTypes`), `rustc`, the built `pruvc-rs` and, for
rs/llvm, the LLVM tools that `bench/l3/supervisor/common.py` finds. The cell sizes: M is 20 globs, 64 KB of text and
1 `$` token; L is 2,000 globs, 4 MB and 10,000 tokens.
