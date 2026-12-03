# bench/l3/paths — LMAP-C: Lair path walks (pure path/string logic)

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (read with `git show 657ef63e:<file>`).
Hand Rust first (`hand/paths.rs`), then the Pruv port (`root.pruv`) with the same structure. Node runs the Lair files as
the output judge only.

## Pieces

| Lair file (657ef63e) | Ported | Not ported |
|---|---|---|
| src/backend/workspace-scan.ts `listable` (+ `nameParts`) | `listable(name, windows)` | the directory walk (IO) |
| src/backend/project-relocate/map.ts `createPathMap` (+ `withinPath` from path-compare.ts) | `map_path(from, to, path)` on posix, with node:path posix `resolve`/`normalize`/`join` | win32 form (carried), darwin NFC step (gap LMAPC-G3), `mapIfInside` (trivial undefined pass-through) |
| src/terminal/process-id.ts | text parts: `linux_start_id(stat)`, `ps_start_id(out)`, `linux_boot_id(text)`, `darwin_boot_id(out)` | file/ps/sysctl reads (IO), the f64 `Math.floor(limitMs)` guard of `readProcessStartIdWithin` (gap LMAPC-G4), the other-OS `String(pid)` |

Shared helper for later file pieces: `is_sep(windows, b)` (`'/'` everywhere, `'\'` too on Windows) and `seg_end`.

Strings are UTF-8 `str` read as bytes (hand Rust `&str` / `as_bytes()`). Every split point the TS uses is an ASCII byte
(`/`, `\`, `)`, space, `=`), so byte offsets cut the same pieces as the TS UTF-16 offsets; no `[u16]` is needed. JS
whitespace (`trim`, regex `\s`) is matched as its UTF-8 byte forms (`ws_at` / `ws_before`).

## Structure (hand Rust → Pruv)

| hand/paths.rs | root.pruv | note |
|---|---|---|
| `is_sep`, `seg_end`, `skipped_dir`, `listable` | same fns, same loops | `eq_range` with literals for the slice `==` |
| `norm_spans(&mut Vec<usize> lo, hi)` push/truncate | `norm_spans(inout lo: [i64], inout hi: [i64])` `arr_push`/`truncate` | forall invariants: spans ordered and inside `p` |
| `push_spans(mut out: String, …)` | `push_spans(take base: String, …)` + `let mut out = move base` | `is_char_boundary` guard before `subview` (always true: cuts are at ASCII bytes) |
| `resolve_abs`, `normalize`, `join`, `map_path` | same fns, same branch order | `string_to_str` borrows; length `requires` (below) |
| `ws_at`, `ws_before`, `trim_range`, `skip_ws` | same, `trim_range` returns `(i64, i64)` | width carried in `w` (one `ws_at` call per step) in both |
| `linux_start_id`, `ps_start_id` → `Option<String>` | internal fns + `_test` drivers returning `"S"+v` / `"N"` | LMAPC-G1 |
| `linux_boot_id`, `darwin_boot_id` → `String` | same | |

Differences in shape: Pruv entries carry length bounds (`len(x) <= 1000000`, internal `<= 4000000`) so the `String`
appends are proved under the 2^40 limit; the hand Rust has none. The `_test` drivers and the `tag` helper exist only in
Pruv (LMAPC-G1).

Contracts that pin values: `is_sep` (exact result), `listable` (empty name ⇒ true, leading `.` ⇒ false),
`norm_spans` / `push_spans` / `resolve_abs` / `normalize` (span order, `len(result) <= len(p) + 1/2`), `map_path`
(a path that is not absolute comes back unchanged in length), `trim_range` (range inside `s`, leading space dropped),
`linux_boot_id` / `darwin_boot_id` (never empty — the L2 rule that an empty string is not an id; output shorter than 5
bytes ⇒ the 9-byte `미확보`). The `Option<String>` pins (stat shorter than 21 bytes ⇒ None) cannot be written (LMAPC-G2).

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

## Results (PC Linux lane, `run.py --lair-copy lair-src`, seed 1)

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
python3 bench/l3/paths/run.py                     # cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/paths/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --sizes
python3 bench/l3/paths/run.py --lair-copy DIR     # DIR holds the four Lair files at 657ef63e (lanes without the repo)
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to `bench/l3/paths/work/`.
