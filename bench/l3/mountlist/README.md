# LMAP-BR / LMAP-ADI: disk mount list parse (Lair @ dc75b4738)

The parse parts of the resources panel disk list (`src/backend/system-resources/disks.ts`): the Linux skip tables, the
two unescapes, the `/proc/self/mounts` loop of `discoverLinux`, the df / diskutil regexes of `discoverMac` and the line
parse of `discoverWindows`. Hand Rust first (`hand/mountlist.rs`), Pruv in the same structure (`root.pruv`, 25 fns and
2 types, same names in the same order), contracts pin the boundaries. Node runs the Lair lines as the judge (LMAP-O
form). LMAP-ADI re-pinned the folder (same Lair text, no output change) and re-ported it in Rust shape.

## Pieces (Lair commit dc75b4738, `src/backend/system-resources/disks.ts`)

Judged ranges (line numbers + sha256 of the lines joined by `\n`, no trailing newline; run.py `RANGES`):

| lines | sha256 |
|---|---|
| 14 | `afa211d7c18306781d1d586cb402f97fcd0f9bbf37af0f3706aab51bc8a4b475` |
| 19-38 | `09208ff639106882974bdc4b1a8ba11f80fff7e1f2229fbccf95b079d8bd6829` |
| 40-44 | `fa37bdd326f649599ec9ee0b6aa3cf925b3c12e405b0f6a8f4bb4bf871811b2f` |
| 46-57 | `fcfe2136897cf17fa21471bcfe54dade90dde0eb618aa253cf24895e97a51223` |
| 59-64 | `64cf65c365047e47b1b230a3f64ef1c4e7e69a2fa2f19d176aa985ee25799ff1` |
| 66-86 | `a5421cf119a5891891d01d08bafeaa9aa69a7781bb353eb33115a3b72f59ee13` |
| 88-89 | `03b1cd50b7ea9ccbce1aa6c299b7b7b64d838f84774c3c79eec335bfe53b51a8` |

Types: `DiskEntry { name: String, path: String }` (the Lair `DiskEntry` without `dev`, which is a host `stat`), private
`Span { start: usize, end: usize }`. Positions and counts are `usize`, bytes `u8`.

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `LINUX_SKIP_MOUNT` | 59-60 | `under(p, pre)` (the `(\/\|$)` tail), `skip_mount(path)`: the ten prefixes, then under `/run` and not under `/run/media` (the lookahead) |
| `LINUX_SKIP_FS` | 61 | `skip_fs_entry(i: usize) -> str` (Set order, `""` past the end), `skip_fs_count() -> usize` (8, a fn: LMAPAL-G2), `skip_fs(fs)` (one direct compare per entry, LMAPBB-G1 / LMAPBJ-A1) |
| `unescapeMount` | 63-64 | `is_octal`, `unescape_mount`: `\ooo` -> code point 0..511 as UTF-8 (one char, as the TS) |
| `unescapeLabel` | 88-89 | `hex_value(u8) -> Option<u8>`, `unescape_label`: `\xhh` (/i) -> U+00hh as UTF-8 |
| `discoverLinux` loop | 66-86 | `base_span -> Span` (node:path basename), `label_index -> Option<usize>` (`labels.get`: the last label whose target basename matches, Map.set order), `space_at`, entry `discover_linux(text, label_names, label_targets) -> Vec<DiskEntry>` |
| `discoverMac` df line | 25-28 | `is_ws`, `term_len`, `line_end`, `digits_end`, `ws_end`, `mac_df_mount(line) -> Option<String>` (the `[2]` group), `mac_wanted(mount)` |
| `discoverMac` diskutil | 29-35, 43 | `info_value(info, key) -> Option<Span>` (the `/^[ \t]*key[ \t]*(.+)$/m` value, trimmed), `fold_at` (/i, ASCII), `mac_keep(mount, info)`, `mac_name(mount, info, system_info)` |
| `discoverWindows` | 53-56 | entry `discover_windows(output) -> Vec<DiskEntry>` |

Host side (not ported, crosses as params): the commands (`df -kPl`, `diskutil info <mount>`, `diskutil info /`,
PowerShell) and their `null`, `readFile('/proc/self/mounts')`, `readdir` / `readlink` of `/dev/disk/by-label` and
`basename(target)` (the host hands `label_names` and `label_targets` as two per-field `Vec<String>` params, LMAPAM-P1;
a failed or empty readlink is `""`, which never matches a device basename), splitting the df output at `\n` and the
per-line loop of `discoverMac`, the `null` results of the discover fns (LG-11: the host keeps the flag), the TTL cache and
`readDisks` and `DiskEntry.dev`. `info ?? ''`: diskutil output and `system_info` are plain `str` because the TS treats a
failed command and `''` the same. `mac_name` in root.pruv keeps `is_char_boundary` guards before `subview` that the hand
does not need (they never fire: the value ends sit next to ASCII bytes or line terminators).

## Run

```
python3 bench/l3/mountlist/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/mountlist/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/mountlist/run.py --only perf --rounds 41   # M / L vs hand, alternating rounds
```

`cases` needs Node 26 and the Lair checkout (`git show dc75b4738:...`), or `--lair-copy DIR` holding
`src/backend/system-resources/disks.ts` at that commit. The judge copy (`work/lair/`): `lair.ts` = the ranges above
(each asserted by number and sha256), after glue for the imports (the real `basename`, stand-ins for `runCommand` /
`systemPowerShellPath` / `POWERSHELL_TIMEOUT_MS` / `readFile` / `readdir` / `readlink` fed by setters) and one export
line; `spec1.ts` = KD-1, `spec.ts` = KD-1 + KD-2 (regex edits on the loaded text, hit counts asserted), `fix.ts` =
spec + KD-3 / KD-4 fixed (only to tag rows). The port is judged by `spec.ts`. Every run also checks the structure (fn
and type names of root.pruv and hand in file order, loops and vector pushes per fn).

## TS behaviour rows

| row | kind | what | port |
|---|---|---|---|
| skip prefixes with `(\/\|$)`; `/run` skipped except `/run/media` and under it (`/run/media2` is skipped) | intent | desktop removable disks mount under `/run/media/<user>` | `under`, `skip_mount` |
| `$` without `m`: `/sys\n` (a mount written `\012`) is not skipped | accident | kept | `len(p) == len(pre)` only |
| `/^\/dev\/(loop\|ram\|zram)/` is a prefix test: `/dev/ramdisk`, `/dev/loopback` are skipped too | accident | kept | prefix compares |
| `line.split(' ')`: no rawMount or an empty one (two spaces) skips the line; a missing fs is not in the Set | intent | | `space_at` |
| a repeated device keeps its first kept mount; the seen check is after the mount skip | intent | bind mounts / btrfs subvolumes | `seen` views |
| `labels.set(basename(target), ...)`: a later label for the same target wins; a failed / `''` readlink is dropped | accident / intent | | `label_index` from the end |
| KD-3: `unescapeMount` makes one UTF-16 unit per `\ooo` (0..511): a UTF-8 name escaped byte by byte (`\352\270\200`) becomes Latin-1 mojibake | bug | kept as the TS (the shown name equals today's panel); `fix.ts` tags the rows (215 KD3 + 5 KD3+KD4) | code point per escape |
| KD-4: `unescapeLabel` makes U+00hh per `\xhh`: the same mojibake for UTF-8 labels | bug | kept as the TS; 253 KD4 rows | same |
| KD-1: `trim()` (Windows line, Protocol / Volume Name values) is the JS white space set | accident | the port trims ASCII 9..13 and 32; judged by `spec1.ts` (559 KD1 + 1 KD1+KD2 rows) | `is_ws` |
| KD-2: `\s` / `\S` in the df regex are Unicode | accident | ASCII; judged by `spec.ts` (39 KD2 rows) | `is_ws` |
| df `\s+(.+)$`: when only white space follows the `%`, `\s+` gives its last char back (mount `' '`) | accident | kept; `mac_wanted` drops it | `w - k < 2` |
| df / Windows `.` stops at `\r`, U+2028, U+2029: such a line does not match | accident | kept | `line_end` |
| diskutil `/m`: `^` after any line terminator, `[ \t]*` only, first matching line wins, `Protocol:` with only spaces gives `''` | intent | | `info_value` |
| keep the data volume; others need a Protocol not containing `disk image` / `virtual` (/i, ASCII fold; substring) | intent | | `mac_keep`, `fold_at` |
| name: data volume -> `diskutil info /` Volume Name or `Macintosh HD`; others -> Volume Name or `basename(mount)` | intent | | `mac_name` |
| Windows: `split(/\r?\n/)` leaves a lone `\r` in the line; `${label} (${X}:)` or `X:`, path `X:\` | intent | | `discover_windows` |

## Results (seed 1, 4000 random + boundary cases + 25 fixed)

- Judge: 6805 cases = 6780 generated + 25 fixed (T 1, S 326, F 27, U 475, B 459, X 2037, M 2187, W 1293). Generated kd
  column unchanged by the re-shape: 5708 `-`, 559 KD1, 39 KD2, 215 KD3, 253 KD4, 5 KD3+KD4, 1 KD1+KD2; no `KD?`.
- rs/rust: 0 unexplained differences. rs/llvm: 0 unexplained differences.
- Mutants (rs/rust): 24 of 24 killed. Rejected by the prover (7): `/run/media` kept as skipped, `under` without the `/`
  check, the octal range to 8, no df backtrack, empty Protocol kept, hex `g` accepted, `Some("")` for a df line with no
  mount. Detected by cases (17).
- Structure: 25 fns and 2 types, 0 differences.

## Perf (smoke, home PC WSL, 41 alternating rounds, main 804bec24 compiler; ratio = Pruv / hand)

M: `discover_linux` on 30 mount lines (no labels), `unescape_mount` on 64 B, `skip_mount` on 1 path (1000 calls per
round each). L: `discover_linux` on 10,000 lines with 2,000 labels, `unescape_mount` on 64 KB, `skip_mount` on 10,000
paths (once per round). The linux lane now returns names and paths in one call (before LMAP-ADI it timed names only).

| cell | rs/rust time | rs/llvm time | rs/llvm peak heap | allocs (rs/llvm Pruv / hand) |
|---|---|---|---|---|
| linux M | 0.870 | 1.001 | 1.076 | 47001 / 47000 |
| linux L | 0.963 | 0.989 | 1.075 | 11393 / 11392 |
| unescapeMount M | 0.937 | 1.495 (second run 1.499; 1.307 before LMAP-ADI) | 1.000 | 1000 / 1000 |
| unescapeMount L | 0.957 | 1.148 | 1.000 | 1 / 1 |
| skip_mount M | 0.259 | 0.363 | - | 0 / 0 |
| skip_mount L | 0.580 | 0.623 | - | 0 / 0 |

rs/rust: allocations and peak heap equal to hand in every cell; max RSS within 4 KB on both back ends. Cells over 1.0x
have rows in the main tree's GAPS list (LMAPADI-P1..P4): the `Vec<DiskEntry>` conversion on rs/llvm (LMAPADB-P family)
and the per-byte / per-push cost of `unescape_mount` on rs/llvm (LGLLVM7-O1 / LMAPAN-P2).
