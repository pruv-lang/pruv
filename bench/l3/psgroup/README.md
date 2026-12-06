# LMAP-PZ · psgroup

Lair commit `15d7f777`, `src/backend/codex-account-watcher.ts`.

| Piece | Source lines | Scope |
| --- | --- | --- |
| `otherGroupMembersAlive` | 114–131, scan at 117–127 | Read the first two fields of each eligible row and return the first decisive result. |
| `runDetachedPs` | 133–163, exit decision at 155–160 | Treat a missing child PID or nonzero exit status as unknown. The host handles spawn, timeout, errors and UTF-8 decoding. |

## Step 0

- Replace `stdout.split('\\n')`, `trim()` and `split(/\\s+/)` with one forward byte walk. LF separates rows. Space, tab, vertical tab, form feed and CR separate fields within a row. The case-insensitive ASCII `pid` prefix skips the row, including `PIDX`.
- Replace string `Number()` calls with a decimal loop using a `usize` accumulator and at most 15 digits. A leading sign is optional. `-0` is zero.
- Map promise rejection and the catch path to code 2. Use `ps_exit_state` for the close-event decision.
- Keep dates, timers, spawn and stream handling in the host.

## Entries

- `members_state(stdout: str, owned_pgid: i64, self_pid: i64, observe_pid: i64) -> i64` returns 0 (no), 1 (yes), or 2 (unknown). The Pruv input cap is 16,777,216 UTF-8 bytes. Skip empty, header and one-field rows. For a row with at least two fields, an invalid PID or PGID returns 2 immediately. A matching PGID with a PID distinct from both excluded PIDs returns 1 immediately. Later rows and extra fields cannot alter that result.
- `ps_exit_state(has_pid: bool, exit_code: i64) -> i64` returns 0 for a present PID and exit code zero, and 2 otherwise. The host encodes a null exit status as −1.

## Known differences

| ID | Node behavior | Port and judge |
| --- | --- | --- |
| KD-1 | `Number` accepts `1e3`, `0x10`, `0b1`, `0o7`, `.5`, `5.`, `1.5`, `+.5` and finite spellings longer than 15 digits. | The decimal grammar rejects these spellings. The judge asserts Node finiteness and compares both field placements against port result 2 for every spelling. It asserts non-finiteness for `12abc`, `1_0`, `--1` and `Infinity`. Node evaluates `Number('')` to 0. Empty fields never reach the numeric conversion, and the judge covers blank and one-field rows. |
| KD-2 | `trim()` and `/\\s+/` recognize Unicode whitespace, including NBSP, U+2028, U+2029, BOM and U+3000. | The parser uses ASCII whitespace. Dedicated cases assert outcomes for Unicode between fields and at both ends. |
| KD-3 | The host UTF-8 decoder replaces malformed bytes before the scan. | The port takes valid UTF-8. The judge demonstrates replacement of a malformed byte with U+FFFD and compares the decoded input with the port. |

## Run

`--lair-copy` points to a tree containing the pinned source at its original relative path. The judge checks the excerpt line by line and runs it in Node with a mock process and stream. Use Node with `stripTypeScriptTypes`. The case run covers 15,100 inputs, including a table of 200,000 data rows and the exact Pruv length cap. Seven single-site mutants target header handling, both PID exclusions, invalid-number handling, field count, decision order and negative exits.

```sh
python3 bench/l3/psgroup/run.py --lair-copy <dir> --hand-only
python3 bench/l3/psgroup/run.py --lair-copy <dir> --backend both --pruvc <compiler>
python3 bench/l3/psgroup/run.py --only perf --backend both --rounds 5 --pruvc <compiler>
```

Use `--only cases|mutants|perf` to select a stage or `--backend rust|llvm|both` to select a backend. LLVM linking uses `tests/llvm_lto.py`.

## Smoke

`members_state L` uses 200,000 data rows (about 3 MB), and `members_state M` uses 2,000. The only eligible member is last in both tables. `ps_exit_state tiny` exercises the scalar exit decision. Each cell runs in three pairs of separate hand and Pruv child processes with alternating order, matching checksums, median timings, and the maximum of the child peak RSS readings for each implementation. All three cells are off-gate smoke measurements. The tiny cross-object call is covered by LMAPJE-P1.

- LMAPHS-G1 concerns the substring search gap. Both ports walk bytes directly.
- LMAPKO-G1 concerns `usize` string indices in contracts. Direct positions use `usize`, and the quantified range uses `i64` bounds for its contract index.
- LMAPJM-P1 concerns the performance of an `i64` counter byte walk. It is relevant when interpreting the two scan cells. Their runtime positions and decimal counters use `usize`.
- LMAPIW-P1 concerns owned string materialization at a public entry. Both entries return scalar codes, so the owned-result cost is outside these cells.

Smoke, PC Linux, 5 rounds, median of 3 alternating hand/Pruv child-process pairs (ratio = Pruv / hand).

| Cell | Backend | Hand ns | Pruv ns | Time ratio | Hand RSS KiB | Pruv RSS KiB | RSS ratio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| members_state L | rust | 6032096 | 6201373 | 1.028x | 8888 | 8888 | 1.000x |
| members_state M | rust | 59037 | 76025 | 1.288x | 8892 | 8892 | 1.000x |
| ps_exit_state tiny | rust | 2.09 | 1.64 | 0.784x | 8892 | 8892 | 1.000x |
| members_state L | llvm | 5139669 | 9190532 | 1.788x | 8992 | 8992 | 1.000x |
| members_state M | llvm | 72499 | 96541 | 1.332x | 8992 | 8992 | 1.000x |
| ps_exit_state tiny | llvm | 2.50 | 3.15 | 1.264x | 8992 | 8992 | 1.000x |

Cause for the 1.788x cell: the same source is 1.028x on rs/rust, so the cost is rs/llvm per-byte loop code (LMAPDV-P1 / LMAPAN-P2 family; byte walk over `str` with helper calls `space` / `skip_space`). Rows LMAPPZ-P1..P5 in GAPS.md; owed to REMEAS-n.
