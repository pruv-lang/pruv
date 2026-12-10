# bench/l3/paths — LMAP-C / LMAP-ZR: Lair path walks (pure path/string logic)

Lair source: commit **dc75b4738** (read with `git -C $LAIR_REPO show dc75b4738:<file>`; run.py checks each file's
sha256). LMAP-ZR moved the pin from 657ef63e (the four files are byte-identical, so no output changed) and re-ported
the whole folder in Rust shape.
Hand Rust first (`hand/paths.rs`), then the Pruv port (`root.pruv`) with the same structure. Node runs the Lair files as
the output judge only.

## Pieces

| Lair file (dc75b4738) | Ported | Not ported |
|---|---|---|
| src/backend/workspace-scan.ts `listable` (+ `nameParts`, `SKIPPED_DIRECTORIES`) | `listable(name, windows)` | the directory walk (IO) |
| src/backend/project-relocate/map.ts `createPathMap` (+ `withinPath` from path-compare.ts) | `map_path(from, to, path)` on posix, with node:path posix `resolve`/`normalize`/`join` | win32 form (carried), darwin NFC step (gap LMAPC-G3), `mapIfInside` (trivial undefined pass-through) |
| src/terminal/process-id.ts `readProcessStartId` / `readBootId` / `UNKNOWN_ID` | text parts: `linux_start_id(stat)`, `ps_start_id(out)`, `linux_boot_id(text)`, `darwin_boot_id(out)` | file/ps/sysctl reads (IO), the f64 `Math.floor(limitMs)` guard of `readProcessStartIdWithin` (gap LMAPC-G4), the other-OS `String(pid)` |

The separator, posix and map sections are the text of `bench/l3/relocrows` (`is_sep`, `seg_end`, `Span`, `norm_spans`,
`push_spans`, `resolve_abs`, `normalize`, `join`, `map_path`); only the `listable` section sits between the first two.

Strings are UTF-8 `str` read as bytes (hand Rust `&str` / `as_bytes()`). Every split point the TS uses is an ASCII byte
(`/`, `\`, `)`, space, `=`), so byte offsets cut the same pieces as the TS UTF-16 offsets; no `[u16]` is needed. JS
whitespace (`trim`, regex `\s`) is matched as its UTF-8 byte forms (`ws_width` / `ws_before`).

## Structure (hand Rust → Pruv)

`run.py --only structure` compares every fn and type of the two files, in order, with parameter and field names: 20 / 20,
0 differences (`push_spans`' first parameter is `mut out` in Rust, `take base` in Pruv).

| hand/paths.rs | root.pruv | language-forced difference |
|---|---|---|
| `is_sep`, `seg_end` | same | |
| `skipped_dir`, `listable` | same | `eq_range` with literals for the slice `==` |
| `Span`, `norm_spans -> Vec<Span>`, `push_spans` | same | `vec_truncate` takes i64; `is_char_boundary` guard before `subview` (LMAPZM-P1) |
| `resolve_abs`, `normalize`, `join`, `map_path` | same | `string_to_str` borrows; `map_path`'s `start` is i64 |
| `ws_width -> Option<usize>`, `ws_before -> Option<usize>`, `trim_range -> Span`, `skip_ws` | same | |
| `linux_start_id`, `ps_start_id` → `Option<String>` | same (host entries, std `Option<String>` on both back ends) | |
| `linux_boot_id`, `darwin_boot_id` → `String`, `const UNKNOWN_ID` | same fns | `string_from("미확보")` in place of the const (LMAPPLAN136-G2) |

Pruv entries carry length bounds (`len(x) <= 1000000`, internal `<= 4000000`) so the `String` appends are proved under
the 2^40 limit; the hand Rust has none.

Contracts that pin values: `is_sep` (exact result), `listable` (empty name ⇒ true, leading `.` ⇒ false),
`norm_spans` / `push_spans` / `resolve_abs` / `normalize` (span order, `len(result) <= len(p) + 1/2`), `map_path`
(a path that is not absolute comes back unchanged in length), `ws_width` / `ws_before` (width 1..3, inside the text),
`trim_range` (range inside `s`, leading space dropped), `linux_start_id` (stat shorter than 21 bytes ⇒ None; this was
LMAPC-G2 and can be written now), `ps_start_id` (empty ⇒ None), `linux_boot_id` / `darwin_boot_id` (never empty;
output shorter than 5 bytes ⇒ the 9-byte `미확보`).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `listable`: empty segments dropped; the last non-empty segment is only checked for a leading `.` | intent | same |
| `listable` on win32 splits on `\` and `/` | intent | `is_sep(true, …)` |
| `map`: path outside `from` (or not absolute, or empty) stays as it is | intent | same |
| `map`: relative / empty `from` resolves against `process.cwd()` | accident (IO) | **KD-1** keep the path |
| `map`: `escapes()` treats a part starting `..\` as leaving the folder on posix too (a folder named `..\x`) | accident | kept as written |
| `map`: NFC retry on darwin | intent (darwin only) | not ported (LMAPC-G3); posix has no NFC step |
| `map`: `join` normalizes `to` too (`to` = `../..`, `.`, trailing `/`) | intent | same (node:path posix rules) |
| stat field 19 after `) `: an empty field (two spaces) is returned as `''`, not null | accident | kept (`S` + empty) |
| stat: the char right after `)` is skipped even when it is not a space | accident | kept (one byte; only field ≥ 1 is read, so the result is the same) |
| boot id / ps: trim uses the full JS whitespace set | intent | same set in UTF-8 |
| `sec\s*=\s*(\d+)`: leftmost match, `usec = 9` matches as `sec = 9` | accident | kept |

## Known differences

| id | case | TS | port (spec judge) |
|---|---|---|---|
| KD-1 | `from` not absolute (empty, `.`, relative) | resolves against the judge's cwd, can move paths under it | keeps the path (no cwd read; IO) |

## Results, LMAP-ZR (tree e7bd3605 + LMAP-ZR, seed 1)

- Cases: 15331 = the 14152 of LMAP-C (same generator, same totals) + 1179 fixed cases (every U+0000-U+001F, `"`, `\`,
  U+2028, U+2029, U+FEFF, U+3000, U+0085 before and after each text input, and the empty text). L 3690, M 6773, S 1591,
  P 892, B 788, D 1597. **0 unexplained differences** on rs/rust and rs/llvm (Mac and PC Linux); KD-1 on 3 cases.
- Mutants (rs/rust, Mac): 14/14 killed (2 rejected by `ensures`, 12 detected).
- Structure: 20 / 20 fns and types, 0 differences.
- Perf smoke (PC Linux, median of 9, Pruv/hand; GAPS LMAPZR-P1..P11):

| cell | rs/rust time | rs/llvm time | allocs rust / llvm / hand | peak heap B rust / llvm / hand |
|---|---|---|---|---|
| listable M (1e4) | 1.089 | 1.027 | 0 / 0 / 0 | 0 / 0 / 0 |
| listable L (3e5) | 0.985 | 1.020 | 0 / 0 / 0 | 0 / 0 / 0 |
| map M | 1.135 | 0.967 | 205981 / 191072 / 185981 | 816 / 818 / 695 |
| map L | 1.088 | 1.041 | 6164717 / 5716407 / 5564717 | 856 / 1511 / 715 |
| procid M | 1.059 | 1.077 | 20000 / 20000 / 20000 | 10 / 10 / 10 |
| procid L | 1.021 | 1.106 | 600000 / 600000 / 600000 | 10 / 10 / 10 |

map's extra allocations are the `string_to_str` copies on rs/rust; the rs/llvm peak is that copy in `join` plus blocks
the runtime parks in its per-thread free cache.

## Results, LMAP-C (old shape, 657ef63e; PC Linux lane)

- Cases: 14152 (L 3064, M 6536, S 1512, P 813, B 709, D 1518), **0 unexplained differences** on rs/rust and rs/llvm;
  KD-1 judged by spec on 3 cases.
- Mutants (rs/rust): 11/11 killed (1 rejected by `ensures`, 10 detected).
- Perf (median of 9, ratio Pruv/hand, allocs per round Pruv/hand). The lane was not quiet (the Mac run of the same cell
  gave map L 1.04 / 1.16), so these are carried as rough numbers:

| cell | rs/rust | rs/llvm | allocs rust / llvm / hand |
|---|---|---|---|
| listable M (1e4) | 1.013 | 1.344 | 0 / 0 / 0 |
| listable L (3e5) | 1.103 | 1.120 | 0 / 0 / 0 |
| map M | 1.253 | 0.844 | 260188 / 267183 / 231374 |
| map L | 1.857 | 1.417 | 7786893 / 7964894 / 6923393 |
| procid M | 1.461 | 1.625 | 40000 / 50000 / 20000 |
| procid L | 1.263 | 1.811 | 1200000 / 1500000 / 600000 |

procid allocates twice per call because the `_test` driver copies the value into `"S"+v` (LMAPC-G1), not the port
itself. map's ~12-15% extra allocations come from the span arrays (`alloc(0, 0)` + `arr_push`) against `Vec::new()`.
listable on rs/llvm pays for `is_sep` / `seg_end` not being inlined across objects (LMAPA G4).

## How to run

```
python3 bench/l3/paths/run.py                     # structure, cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/paths/run.py --only cases        # or mutants / perf / structure; --seed, --random, --rounds, --sizes
python3 bench/l3/paths/run.py --lair-copy DIR     # DIR/src/... holds the four Lair files at dc75b4738
```

`LAIR_REPO` names the Lair checkout (default `/Users/spica4345/Projects/lair`).
Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/paths/work/`.
