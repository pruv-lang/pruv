# LMAP-BV: ssh keyscan / known_hosts / pair checks / xprop window state (Lair @ e148099a)

The pure parts of Lair's SSH connect route and the X11 window-state read:
- `parseKeyscanOutput` (the first `ssh-ed25519` line of `ssh-keyscan` output, through `parseSshPublicKey`);
- `knownHostsHas`: the known_hosts pattern and the line match (the host keeps `readFile`);
- `UUID` and the three `planOf` checks (the pair link prefix, the forbidden remote port, the pair code);
- the `xprop` parse of `x11-window-state.ts` (pid check, state line, `not found.`, fullscreen atom).

Hand Rust came first (`hand/sshkeyscan.rs`). Pruv follows with the same 42 fns in the same order (`root.pruv`), with contracts that pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit e148099a)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/remote/ssh-route.ts` 7, 15, 25, 27-31, 48-52, 86-96 | `parseSshPublicKey` and what it needs | `is_digit` .. `push_text`: copied unchanged from `bench/l3/sshline` (hand and root.pruv) |
| `ssh-connect.ts` 105-113 | `parseKeyscanOutput` | `part_end`, `space_end`, `same`, `keyscan_key`, `parse_keyscan_output`; `keyscan_test` prints `type\|base64\|line` (sshline's shape) |
| `ssh-connect.ts` 125-129 | `knownHostsHas` after `readFile` | `known_hosts_pattern(host, port)`, `host_listed`, `known_line_match`, `known_text_has` |
| `ssh-connect.ts` 145 | `UUID` (`/i`, no `u`) | `is_hex`, `uuid_ok` |
| `ssh-connect.ts` 151 | `/^lair:\/\/pair\?/i` | `lower`, `fold_prefix`, `pair_link_ok` |
| `ssh-route.ts` 12, `ssh-connect.ts` 157 | `SSH_FORBIDDEN_REMOTE_PORT`, the port test | `ssh_forbidden_remote_port` (47881), `forbidden_remote_port(port, has_tailscale, tailscale)` |
| `ssh-connect.ts` 159 | `/^[0-9A-Z]{10}$/` | `pair_code_ok` |
| `x11-window-state.ts` 17-22 | the `xprop` stdout read | `find_lit`, `pid_at`, `digit_end`, `pid_same`, `state_at`, `line_end`, `state_not_found`, `xprop_verdict` (0 read / 1 mismatch / 2 failed), `has_fullscreen`, `atoms_lo`, `atoms_hi`, `xprop_fullscreen`, `xprop_atoms` |

The host keeps `readFile`, `URLSearchParams`, `parseSshLink` and `normalizePairCode` (LMAPBE-G1), the `execFile` calls and the error objects.

Port notes:
- Text is UTF-8 `str`, walked as bytes. Every test in these lines is on ASCII bytes, so a byte walk splits where the UTF-16 walk splits. The `subview` cuts in `parse_keyscan_output`, `known_text_has` and `xprop_atoms` sit next to ASCII bytes, so they are always character boundaries; the `is_char_boundary` guards there are for the verifier and never fail.
- The first line whose second part is `ssh-ed25519` decides, even when its key then fails `parseSshPublicKey` (a later good line is not read). The cases pin it.
- `/i` with no `u` folds ASCII letters only, so the ASCII fold is exact (`lair://paİr?`, `ı` pinned).
- A pattern `""` (empty host, port 22) matches an empty comma segment (`,h`, `h,,x`), as in Lair. Pinned.
- `find_lit` requires `len(lit) <= 64` (its literals are 14-24 bytes).

## Run

```
python3 bench/l3/sshkeyscan/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/sshkeyscan/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/sshkeyscan/run.py --only perf --rounds 21   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show e148099a:<file>`), or `--lair-copy DIR` holding the three files at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 49 lines in 14 ranges of 3 files. Each range is asserted against the file at e148099a by line number, first line and hash. Glue fns give the lines their free names: `knownHas(text, route, key)` (l125-129), `patternOf(route)` (l125), `pairLink(text)` (l151), `forbidden(info)` (l157), `codeOk(code)` (l159), `xprop(stdout, process)` (l17-22, `process` is a parameter and `resolve` keeps the result). `spec.ts` is `lair.ts` with KD-1.

Case kinds: K (keyscan output), H (host, port, type, base64, known_hosts text → pattern | has), U (UUID), P (pair link), C (pair code), F (port, has tailscale, tailscale port → forbidden | 47881), X (stdout, pid → verdict | fullscreen | atoms).

Perf cells:
- keyscan: `keyscan_test` on output whose ed25519 line is last (comment, ecdsa and rsa lines before it). M is 2 lines ×4096. L is 10,000 lines ×4.
- known: `known_text_has` with the match on the last line. M is 10 lines ×4096. L is 10,000 lines ×4.
- xprop: `xprop_verdict` + `xprop_fullscreen` + `xprop_atoms` per output (read with and without fullscreen, not found, mismatch). M is 1 output ×4096. L is 10,000 outputs ×1.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `trim()` and `\s` (ssh-route l88, l90; ssh-connect l107, l109, l127; x11 l20-22) take Unicode spaces (U+00A0, U+3000, U+2028, U+FEFF, ...). The port takes ASCII `\t\n\v\f\r` and space. | spec.ts (ASCII trim and `[\t\n\v\f\r ]`) |

## Results (2026-12-04, Mac)

- Source: 49 lines in 14 ranges of 3 files match e148099a, each asserted.
- Cases: 5519 in total: H 1715, X 799, K 633, F 611, U 587, P 587, C 587. They are boundary pins plus 4000 random cases (seed 1).
  - rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
  - KD judged by spec: 199 (KD-1: H 174, X 14, K 11).
- Mutants (rs/rust): 16 of 16 killed (see `run.py` MUTANTS).
  - Rejected by `ensures`: scan_third, known_b64, port.
  - Detected by the cases: scan_comment (2), scan_type (25), pattern_close (1561), host_comma (229), fold (52), uuid_hex (7), code_z (15), pid_digit (108), pid_zero (4), not_found (14), fs_last (24), fs_comma (24), atoms_trim (5).
- Structure: 42 fns in root.pruv and 42 in hand, with the same names in the same order. Diff 0.

### Perf (Mac only, PC re-measure owed; median; ratio = Pruv / hand)

Two runs, 11 and 21 rounds. Allocations are equal in every cell.

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| keyscan, 11 rounds | 0.856 | 0.759 | 0.793 | 0.761 |
| keyscan, 21 rounds | 0.803 | 0.756 | 0.784 | 0.754 |
| known, 11 rounds | 0.834 | 0.799 | 0.863 | 0.808 |
| known, 21 rounds | 0.859 | 0.803 | 0.851 | 0.797 |
| xprop, 11 rounds | 0.951 | 0.935 | **1.054** | 1.039 |
| xprop, 21 rounds | 0.964 | 0.975 | **1.056** | 1.022 |

Hand and Pruv are timed in alternation, round by round, on the Mac. The numbers are not a gate result: Mac only, PC re-measure owed (the PC Linux lane is off).

- rs/llvm xprop M is over 1.05 in both runs: each output allocates the atoms `String` (`string_from`). LG-LLVM-8 (per-alloc cost on rs/llvm). Kept off the gate.

## Gaps

- LG-LLVM-8: rs/llvm xprop M (perf above).
- LMAPBE-G1: `URLSearchParams`, `parseSshLink`, `normalizePairCode` stay on the host.
- STR-LIT-1: the literals (`ssh-ed25519`, `_NET_WM_*`, `not found.`) are compared with `same`, byte by byte.
- LMAPAL-G2: `SSH_FORBIDDEN_REMOTE_PORT` as a fn.
- LMAPAS-G1 / LMAPAH-G1 / LMAPAR-G2: as in `bench/l3/sshline` (the copied `parseSshPublicKey` fns).
- The host keeps `readFile` and `execFile` (not pure).

## Contracts

- `part_end` / `space_end`: `from <= result <= hi`, and `result == hi` or `t[result]` is (not) a space. `same`: true only when `hi - lo == len(w)`.
- `keyscan_key` / `parse_keyscan_output`: the three `parse_ssh_public_key` ensures (type code 0..2, base64 4..8000 bytes, line 12..8020 bytes); `parse_keyscan_output` and `keyscan_test` give `None` for output under 15 bytes.
- `known_hosts_pattern`: the host itself on port 22, at least `len(host) + 3` bytes on any other port.
- `host_listed`: a match is no longer than the segment. `known_line_match` / `known_text_has`: a match needs at least `len(pattern) + len(type) + len(base64)` bytes.
- `uuid_ok`: 36 bytes, `-` at 8, 13, 18, 23, and a hex first byte.
- `pair_link_ok`: at least 12 bytes. `pair_code_ok`: exactly 10 bytes, each 0-9 or A-Z.
- `ssh_forbidden_remote_port` is 47881. `forbidden_remote_port`: exact both ways.
- `pid_at`: -1 or a digit at 24 or later. `pid_same`: false for a negative pid or a leading `0` in a run longer than one digit. `xprop_verdict`: 0..2; a negative pid gives 1; under 25 bytes gives 1.
- `has_fullscreen` / `xprop_fullscreen`: true only with at least 24 bytes. `xprop_atoms`: no longer than stdout.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | keyscan cell=L | 0.750 (0.745-0.753) | at or under hand |
| rs/rust | known cell=L | 0.951 (0.931-0.955) | at or under hand |
| rs/rust | xprop cell=L | 0.958 (0.928-0.996) | at or under hand |
| rs/rust | keyscan cell=M | 0.819 (0.799-0.844) | at or under hand |
| rs/rust | known cell=M | 0.964 (0.961-0.975) | at or under hand |
| rs/rust | xprop cell=M | 0.958 (0.951-0.982) | at or under hand |
| rs/llvm | keyscan cell=L | 0.828 (0.826-0.837) | at or under hand |
| rs/llvm | known cell=L | 0.687 (0.680-0.687) | at or under hand |
| rs/llvm | xprop cell=L | 0.836 (0.819-0.901) | at or under hand |
| rs/llvm | keyscan cell=M | 0.833 (0.808-0.844) | at or under hand |
| rs/llvm | known cell=M | 0.748 (0.739-0.749) | at or under hand |
| rs/llvm | xprop cell=M | 0.878 (0.865-0.886) | at or under hand |
