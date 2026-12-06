# LMAP-QA · cfbinpick

Pure path, output-tail, and candidate-selection decisions from Lair commit `15d7f777`.

| Source in `src/desktop/remote-routes/cloudflared-bin.ts` | Lines | Ported decision |
| --- | --- | --- |
| `cloudflareDirOf`, `cloudflareHomeOf`, `toolsDirOf`, `appBinaryPath` | 18, 20, 22, 24–26 | Cloudflare configuration, home, tools and app binary paths |
| `OUTPUT_CAP`, stdout and stderr data handlers | 39, 87–88 | Keep the last 64 KiB of output |
| `systemCandidates` | 106–117 | PATH candidates followed by platform defaults, in first-seen order |
| `findCloudflared` | 123–135 | App candidate first, then the first eligible system candidate |

The host owns spawn, fetch, stat, archive extraction, environment/platform access, cancellation and timers. Version comparison already lives in `bench/l3/tunnelargs`. It supplies an eligibility flag here.

## Step 0 redesign

- Replace Node `path.join` normalization with a fixed join selected by a platform flag. It reuses a single trailing separator. KD-1 and KD-2 define the input range.
- Resolve `PATH ?? Path ?? ''`, platform and Program Files values on the host. The flag selects the separator and PATH delimiter.
- Replace `.split(delimiter).filter(Boolean)` with a byte walk. Each nonempty segment is borrowed into one owned builder per candidate. Compound suffixes go into that same builder.
- Replace `[...new Set(out)]` with an ordered deduplication pass. The local `HashSet<ref str>` (Rust `HashSet<&str>`) borrows from the completed vector, records duplicate flags in one expected-linear pass, and goes out of scope before the vector is edited. Reverse-order drains remove consecutive duplicate runs without cloning strings. With many interleaved duplicate runs, compaction can require repeated tail moves.
- Replace UTF-16 `.slice(-OUTPUT_CAP)` with a UTF-8 byte cap and advance a split cut to the next character boundary.
- Replace the async stat/version loop with an ordered scan of eligibility flags. The host computes regular-file and minimum-version eligibility in candidate order.

| Entry | Result |
| --- | --- |
| `cloudflare_dir_of(data_dir, win32)` | Owned path to `remote/cloudflare` |
| `cloudflare_home_of(data_dir, win32)` | Owned path to `remote/cloudflare/home` |
| `app_binary_path(data_dir, win32)` | Owned path to `tools/cloudflared` or `tools\cloudflared.exe` |
| `system_candidates(path_text, win32, program_files, program_files_x86)` | Bare `Vec<String>`. On Windows, nonempty Program Files bases contribute candidates in argument order. POSIX appends `/opt/homebrew/bin`, `/usr/local/bin`, then `/usr/bin`. Equality is byte-for-byte. |
| `tail_cap(prev, chunk)` | Owned UTF-8 suffix, with `len(prev) <= 65536` and `len(chunk) <= 1048576` in bytes |
| `pick_index(app_ok: i64, oks: [i64])` | Flags use 0/1. Returns 0 for the app, a one-based system index, or -1 when no candidate qualifies. |

## Known differences

| Row | Oracle range and difference | Judge assertion |
| --- | --- | --- |
| KD-1 | The host supplies a normalized, nonempty data directory and normalized PATH and Program Files entries. A single trailing separator is supported. The port preserves dot segments and repeated separators. | POSIX paths containing `..`, `.` and doubled separators differ. The empty data directory is outside the normal range. Both implementations happen to return `tools/cloudflared` for that input. |
| KD-2 | The Windows oracle uses `path.win32.join`, which converts forward slashes. The Windows input range uses only backslash separators, including drive-prefixed paths. | Mixed separators in a data directory and forward slashes in a PATH entry produce different strings. |
| KD-3 | ASCII tails agree. Node uses 65,536 UTF-16 units. The port keeps up to 65,536 UTF-8 bytes and advances a cut within a code point, keeping fewer bytes in that case. | The judge checks a split cut in either input, repeated two-byte text, and supplementary characters. It pins the port output for each differing case. |

## Running

Use a Lair source tree at `15d7f777` for `--lair-copy`. The judge verifies every excerpt line and runs the pinned TypeScript in Node VM contexts with platform-specific path functions, fake environment and streams, and deterministic stat/version stand-ins.

```sh
python3 bench/l3/cfbinpick/run.py --lair-copy <dir> --hand-only --only cases
python3 bench/l3/cfbinpick/run.py --lair-copy <dir> --backend both --pruvc <compiler>
python3 bench/l3/cfbinpick/run.py --only perf --backend both --rounds 5 --pruvc <compiler>
```

`--only cases|mutants|perf` selects a stage. The default runs all three. `--backend` accepts `rust|llvm|both`. LLVM linkage uses the common `llvm_lto.host_objects` helper. The judge covers 24,767 cases, including all flag patterns through 12 system candidates and both 1 MiB chunk cases. Seven single-site mutants cover the defaults order, deduplication, empty segments, tail cap, executable name, Windows delimiter and last-match selection. Each mutant must be killed by proof or by the differential judge.

## Smoke

Smoke, PC Linux, 5 rounds, median of 3 alternating hand/Pruv child-process pairs (ratio = Pruv / hand).

| Cell | Backend | Hand ns | Pruv ns | Time ratio | Hand RSS KiB | Pruv RSS KiB | RSS ratio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| system_candidates M | rust | 80349 | 72536 | 0.903x | 9372 | 9372 | 1.000x |
| tail_cap L | rust | 1229 | 1239 | 1.008x | 9372 | 9372 | 1.000x |
| app_binary_path tiny | rust | 41.9 | 31.9 | 0.762x | 9372 | 9376 | 1.0004x |
| system_candidates M | llvm | 105103 | 66230 | 0.630x | 9416 | 9416 | 1.000x |
| tail_cap L | llvm | 1211 | 1154 | 0.953x | 9416 | 9416 | 1.000x |
| app_binary_path tiny | llvm | 21.8 | 25.8 | 1.182x | 9416 | 9416 | 1.000x |

Over 1.0x: tail_cap L rs/rust 1.008x, app_binary_path tiny rs/llvm 1.182x (tiny cross-object String-returning entry, LMAPIW-P1 / LMAPJE-P1 family), app_binary_path tiny rs/rust RSS +4 KiB. GAPS rows LMAPQA-P1..P3; owed to REMEAS-n.

| Cell | Workload and related gaps | Gate |
| --- | --- | --- |
| `system_candidates M` | 1,024 PATH entries with 64 distinct roots. LMAPKJ-P1 records the 1.4–1.6x borrowed-key set shape on rs/llvm. LMAPIZ-P1 motivates keeping the public inputs flat and the `Vec<String>` as an owned result (LMAPGI-G1). LMAPJW-P1/P2 cover by-value String builders. | Off-gate on both backends |
| `tail_cap L` | 64 KiB previous text and a 1 MiB chunk. Both ports allocate the kept suffix once and observe KD-3. | Off-gate on both backends |
| `app_binary_path tiny` | Short Windows and POSIX data directories, with and without trailing separators. LMAPIW-P1 and LMAPJE-P1 cover tiny text/bool calls. | Off-gate on both backends |

LMAPHE-S1 keeps Rust byte walks on `u8` with `usize` offsets. Pruv uses `usize` for text positions and i64 bounds for contracts and vector element reads (LMAPKO-G1). R-6g9-22 permits the local borrowed-key set, so the nested-comparison fallback in LMAPDT-G2 is unnecessary for this design.

Each cell runs three hand/Pruv pairs in separate children with alternating order. The runner checks the checksums, takes the median of the per-process timings, and records the maximum of each lane's peak RSS in KiB.
