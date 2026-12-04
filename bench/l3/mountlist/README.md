# LMAP-BR: disk mount list parse (Lair @ 62c32494)

The parse parts of the resources panel disk list (`src/backend/system-resources/disks.ts`): the Linux skip tables, the
two unescapes, the `/proc/self/mounts` loop of `discoverLinux`, the df / diskutil regexes of `discoverMac` and the line
parse of `discoverWindows`. Hand Rust first (`hand/mountlist.rs`), Pruv in the same structure (`root.pruv`, 29 fns,
same names in the same order), contracts pin the boundaries. Node runs the Lair lines as the judge (LMAP-O form).

## Pieces (Lair commit 62c32494, `src/backend/system-resources/disks.ts`)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `LINUX_SKIP_MOUNT` | 59-60 | `under(p, pre)` (the `(\/\|$)` tail), `skip_mount(path)`: the ten prefixes, then under `/run` and not under `/run/media` (the lookahead) |
| `LINUX_SKIP_FS` | 61 | `skip_fs_entry(i) -> str` (Set order, `""` past the end), `skip_fs_count` (8, a fn: LMAPAL-G2), `skip_fs(fs)` (one direct compare per entry, LMAPBB-G1 / LMAPBJ-A1) |
| `unescapeMount` | 63-64 | `is_octal`, `unescape_mount`: `\ooo` -> code point 0..511 as UTF-8 (one char, as the TS) |
| `unescapeLabel` | 88-89 | `hex_value`, `unescape_label`: `\xhh` (/i) -> U+00hh as UTF-8 |
| `discoverLinux` loop | 66-86 | `base_span` (node:path basename as a span), `label_index` (`labels.get`: the last label whose target basename matches, Map.set order), `space_at`, `linux_list`, entries `linux_names(text, label_names, label_targets)` / `linux_paths(text)` (one entry per `DiskEntry` field, LMAPAH-G1) |
| `discoverMac` df line | 25-28 | `is_ws`, `term_len`, `line_end`, `digits_end`, `ws_end`, `mac_df_mount(line)` (the `[2]` group, `""` for no match: a match is never empty), `mac_wanted(mount)` |
| `discoverMac` diskutil | 29-35, 43 | `info_value(info, key)` (the `/^[ \t]*key[ \t]*(.+)$/m` value, trimmed, as a span), `fold_at` (/i, ASCII), `mac_keep(mount, info)`, `mac_name(mount, info, system_info)` |
| `discoverWindows` | 53-56 | `windows_list`, entries `windows_names(output)` / `windows_paths(output)` |

Host side (not ported, crosses as params): the commands (`df -kPl`, `diskutil info <mount>`, `diskutil info /`,
PowerShell) and their `null`, `readFile('/proc/self/mounts')`, `readdir` / `readlink` of `/dev/disk/by-label` and
`basename(target)` (the host hands `label_names` and `label_targets` as two per-field `Vec<String>` params, LMAPAM-P1;
a failed or empty readlink is `""`, which never matches a device basename), splitting the df output at `\n` and the
per-line loop of `discoverMac`, the `null` results of the discover fns (LG-11: the host keeps the flag), the TTL cache and
`readDisks`. `info ?? ''`: diskutil output is a plain `str` because the TS treats a failed command and `''` the same
(LMAPAS-G1 does not apply). `mac_name` uses distinct span names `slo` / `lo` / `blo` per branch (LMAPAR-G2).

## Run

```
python3 bench/l3/mountlist/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/mountlist/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/mountlist/run.py --only perf --rounds 41   # M / L vs hand, alternating rounds
```

`cases` needs Node 26 and the Lair checkout (`git show 62c32494:...`), or `--lair-copy DIR` holding
`src/backend/system-resources/disks.ts` at that commit. The judge copy (`work/lair/`): `lair.ts` = lines 14, 19-38,
40-44, 46-57, 59-64, 66-86, 88-89 as written (each range asserted by its first line and a sha256 prefix), after glue for
the imports (the real `basename`, stand-ins for `runCommand` / `systemPowerShellPath` / `POWERSHELL_TIMEOUT_MS` /
`readFile` / `readdir` / `readlink` fed by setters) and one export line; `spec1.ts` = KD-1, `spec.ts` = KD-1 + KD-2,
`fix.ts` = spec + KD-3 / KD-4 fixed (only to tag rows). The port is judged by `spec.ts`. Every run also checks the
structure (fn names of root.pruv and hand in file order).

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
| Windows: `split(/\r?\n/)` leaves a lone `\r` in the line; `${label} (${X}:)` or `X:`, path `X:\` | intent | | `windows_list` |

## Results (seed 1, 4000 random + boundary cases)

- Judge: 6780 cases (T 1, S 326, F 27, U 473, B 454, X 2030, M 2181, W 1288); kd column 5708 `-`, 559 KD1, 39 KD2,
  215 KD3, 253 KD4, 5 KD3+KD4, 1 KD1+KD2; no `KD?`.
- rs/rust: 6780 cases, 0 unexplained differences. rs/llvm: 6780 cases, 0 unexplained differences.
- Mutants (rs/rust): 22 of 22 killed. Rejected by the prover (6): `/run/media` kept as skipped, `under` without the
  `/` check, the octal range to 8, label first-wins, no df backtrack, empty Protocol kept. Detected by cases (16): a
  table entry text, a `has` entry, hex `\X` not accepted, the seen check off, label index 0 ignored, no basename, loop
  devices kept, the `%`, `disk image` kept, the /i fold without `A`, the info key without tab, `Macintosh HD`, the
  `/Volumes/` prefix, the ` (` and the `\` of Windows names / paths, lower-case drives refused.
- Structure: 29 fns in root.pruv and hand, same names in the same order.

## Perf (Mac only, PC remeasure owed; 41 alternating rounds, median ns per round, ratio = Pruv / hand)

M: `linux_names` on 30 mount lines (no labels), `unescape_mount` on 64 B, `skip_mount` on 1 path (1000 calls per
round each). L: `linux_names` on 10,000 lines with 2,000 labels, `unescape_mount` on 64 KB, `skip_mount` on 10,000 paths
(once per round).

| cell | rs/rust | rs/llvm | allocs (Pruv / hand) |
|---|---|---|---|
| linux_mounts M | 0.907 | 0.936 | 30000 / 30000 |
| linux_mounts L | 1.014 | 0.904 | 6864 / 6864 |
| unescapeMount M | 0.986 | 1.480 (off gate) | 1000 / 1000 |
| unescapeMount L | 1.092 (off gate) | 1.703 (off gate) | 1 / 1 |
| skip_mount M | 0.226 | 0.171 | 0 / 0 |
| skip_mount L | 0.302 | 0.324 | 0 / 0 |

- rs/rust `unescapeMount` L 1.092 with equal allocs: the string builder residual (LMAPBD-P1), off the gate until
  PERF-RS-1 merges (a 21-round run gave 1.053).
- rs/llvm `unescapeMount` M 1.480 / L 1.703: the per-byte loop and per-push cost (LGLLVM7-O1 / LMAPAN-P2; LMAPAY-P1
  rs/llvm side), off the gate until LG-LLVM-8 merges. The rs/rust cells stay on.
- All other cells are on both gates. `linux_mounts` L is quadratic in both (the seen list is a Vec + linear find,
  LMAPBB-G1). The hand `skip_mount` compares slices (`memcmp` calls); Pruv's inlined byte compares are faster.
