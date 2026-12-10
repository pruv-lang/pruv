# LMAP-BV (re-ported LMAP-ADH): ssh keyscan / known_hosts / pair checks / xprop window state (Lair @ dc75b4738)

The pure parts of Lair's SSH connect route and the X11 window-state read:
- `parseKeyscanOutput` (the first `ssh-ed25519` line of `ssh-keyscan` output, through `parseSshPublicKey`);
- `knownHostsHas`: the known_hosts pattern and the line match (the host keeps `readFile`);
- `UUID` and the three `planOf` checks (the pair link prefix, the forbidden remote port, the pair code);
- the `xprop` parse of `x11-window-state.ts` (pid check, state line, `not found.`, fullscreen atom).

Hand Rust came first (`hand/sshkeyscan.rs`). Pruv follows with the same 40 fns and 3 types in the same order (`root.pruv`), with contracts that pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit dc75b4738)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/remote/ssh-route.ts` 7, 15, 25, 27-31, 48-52, 86-96 | `parseSshPublicKey` and what it needs | `is_digit` .. `parse_ssh_public_key` with `enum SshKeyType` and `struct SshPublicKey`: copied from `bench/l3/sshline` (hand and root.pruv) |
| `ssh-connect.ts` 105-113 | `parseKeyscanOutput` | `part_end`, `space_end`, `same`, `keyscan_key`, `parse_keyscan_output` -> `Option<SshPublicKey>` (the harness prints `type\|base64\|line`) |
| `ssh-connect.ts` 125-129 | `knownHostsHas` after `readFile` | `known_hosts_pattern(host, port)`, `host_listed`, `known_line_match`, `known_text_has` |
| `ssh-connect.ts` 145 | `UUID` (`/i`, no `u`) | `is_hex`, `uuid_ok` |
| `ssh-connect.ts` 151 | `/^lair:\/\/pair\?/i` | `lower`, `fold_prefix`, `pair_link_ok` |
| `ssh-route.ts` 12, `ssh-connect.ts` 157 | `SSH_FORBIDDEN_REMOTE_PORT`, the port test | `ssh_forbidden_remote_port` (47881), `forbidden_remote_port(port, tailscale: Option<i64>)` |
| `ssh-connect.ts` 159 | `/^[0-9A-Z]{10}$/` | `pair_code_ok` |
| `x11-window-state.ts` 17-22 | the `xprop` stdout read | `find_lit`, `pid_at`, `digit_end`, `pid_same`, `state_at`, `line_end`, `state_not_found`, `xprop_verdict` -> `enum XpropVerdict { Read, Mismatch, Failed }`, `has_fullscreen`, `atoms_lo`, `atoms_hi`, `xprop_fullscreen`, `xprop_atoms` |

The host keeps `readFile`, `URLSearchParams`, `parseSshLink` and `normalizePairCode` (LMAPBE-G1), the `execFile` calls and the error objects.

Port notes:
- Positions and lengths are `usize`, bytes are `u8`, "not found" is `Option` (`find_lit`, `pid_at`, `state_at`). Only ports and the pid stay `i64` (JS numbers). An absent state line gives an empty atoms span.
- Language-forced spellings: String builders take and return the String (`take s: String`) where hand mutates a `mut` binding; the port number is written with `string_push_int`; `same` uses `eq_range` where hand compares slices; `xprop_atoms` returns `PruvText` on rs/llvm.
- Text is UTF-8 `str`, walked as bytes. Every test in these lines is on ASCII bytes, so a byte walk splits where the UTF-16 walk splits. The `subview` cuts in `parse_keyscan_output`, `known_text_has` and `xprop_atoms` sit next to ASCII bytes, so they are always character boundaries; the `is_char_boundary` guards there are for the verifier and never fail.
- The first line whose second part is `ssh-ed25519` decides, even when its key then fails `parseSshPublicKey` (a later good line is not read). The cases pin it.
- `/i` with no `u` folds ASCII letters only, so the ASCII fold is exact (`lair://paİr?`, `ı` pinned).
- A pattern `""` (empty host, port 22) matches an empty comma segment (`,h`, `h,,x`), as in Lair. Pinned.
- `find_lit` requires `len(lit) <= 64` (its literals are 14-24 bytes).

## Run

```
python3 bench/l3/sshkeyscan/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/sshkeyscan/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/sshkeyscan/run.py --only structure          # root.pruv vs hand: fns and types
python3 bench/l3/sshkeyscan/run.py --only perf               # M and L cells vs hand, time and memory
```

`cases` needs Node 26 and the Lair checkout (`git show dc75b4738:<file>`), or `--lair-copy DIR` holding the three files at that commit. Outputs go to `work/`, which is ignored. A full run also checks the structure: fns and types (names and members, in order), plus per-fn counts of loops, reservations and pushes.

The judge (`judge.mjs`) runs 49 lines in 14 ranges of 3 files. Each range is asserted against the file at dc75b4738 by line number and sha256. No Lair text is kept in this folder. Glue fns give the lines their free names: `knownHas(text, route, key)` (l125-129), `patternOf(route)` (l125), `pairLink(text)` (l151), `forbidden(info)` (l157), `codeOk(code)` (l159), `xprop(stdout, process)` (l17-22, `process` is a parameter and `resolve` keeps the result). `spec.ts` is `lair.ts` with KD-1.

Case kinds: K (keyscan output), H (host, port, type, base64, known_hosts text → pattern | has), U (UUID), P (pair link), C (pair code), F (port, has tailscale, tailscale port → forbidden | 47881), X (stdout, pid → verdict | fullscreen | atoms).

Perf cells:
- keyscan: `parse_keyscan_output` on output whose ed25519 line is last (comment, ecdsa and rsa lines before it). M is 2 lines ×4096. L is 10,000 lines ×4.
- known: `known_text_has` with the match on the last line. M is 10 lines ×4096. L is 10,000 lines ×4.
- xprop: `xprop_verdict` + `xprop_fullscreen` + `xprop_atoms` per output (read with and without fullscreen, not found, mismatch). M is 1 output ×4096. L is 10,000 outputs ×1.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `trim()` and `\s` (ssh-route l88, l90; ssh-connect l107, l109, l127; x11 l20-22) take Unicode spaces (U+00A0, U+3000, U+2028, U+FEFF, ...). The port takes ASCII `\t\n\v\f\r` and space. | spec.ts (ASCII trim and `[\t\n\v\f\r ]`) |

## Results (2026-12-11, LMAP-ADH)

- Source: 49 lines in 14 ranges of 3 files match dc75b4738, each asserted by number and sha256.
- Cases (Mac): 5560 (41 fixed; 4000 random, seed 1); rs/rust and rs/llvm 0 unexplained differences;
  KD-1 199 judged by spec.
- Mutants (PC Linux, rs/rust): 18/18 killed, 5 by `ensures` (scan_third, known_b64, port, verdict_swap, ts_none_zero),
  13 by the cases.
- Structure: 0 differences (40 fns, 3 types).
- Perf smoke (PC Linux, median of 11 alternating rounds, time ratio Pruv / hand):

| lane | M rs/rust | L rs/rust | M rs/llvm | L rs/llvm |
|---|---|---|---|---|
| keyscan | 0.956 | 0.986 | 1.005 | 0.935 |
| known | 0.982 | 0.850 | 0.843 | 0.795 |
| xprop | 0.953 | 0.935 | 0.955 | 0.990 |

Allocations and peak heap are equal on every cell, and max RSS is never above hand.

## Gaps

- LMAPBE-G1: `URLSearchParams`, `parseSshLink`, `normalizePairCode` stay on the host.
- STR-LIT-1: the literals (`ssh-ed25519`, `_NET_WM_*`, `not found.`) are compared byte by byte (`same`).
- LMAPAL-G2: `SSH_FORBIDDEN_REMOTE_PORT` as a fn.
- LMAPAS-G1 / LMAPAH-G1 / LMAPAR-G2: as in `bench/l3/sshline` (the copied `parseSshPublicKey` fns).
- LG-LLVM-8: the earlier Mac run had rs/llvm xprop M over hand (one `String` per output).
- Smoke cells above hand are listed in work/lgapplan/GAPS.md.
- The host keeps `readFile` and `execFile` (not pure).

## Contracts

- `part_end` / `space_end`: `from <= result <= hi`, and `result == hi` or `t[result]` is (not) a space. `same`: true only when `hi - lo == len(w)`.
- `keyscan_key` / `parse_keyscan_output`: the `parse_ssh_public_key` length ensures (base64 4..8000 bytes, line 12..8020 bytes); `parse_keyscan_output` gives `None` for output under 15 bytes.
- `known_hosts_pattern`: the host itself on port 22, at least `len(host) + 3` bytes on any other port.
- `host_listed`: a match is no longer than the segment. `known_line_match` / `known_text_has`: a match needs at least `len(pattern) + len(type) + len(base64)` bytes.
- `uuid_ok`: 36 bytes, `-` at 8, 13, 18, 23, and a hex first byte.
- `pair_link_ok`: at least 12 bytes. `pair_code_ok`: exactly 10 bytes, each 0-9 or A-Z.
- `ssh_forbidden_remote_port` is 47881. `forbidden_remote_port`: exact both ways.
- `find_lit`: some is at or after `from` with the literal inside the text. `pid_at`: some is a digit at 24 or later. `state_at`: some is at 22 or later. `pid_same`: false for a negative pid or a leading `0` in a run longer than one digit. `xprop_verdict`: a negative pid, or output under 25 bytes, gives `Mismatch`.
- `has_fullscreen` / `xprop_fullscreen`: true only with at least 24 bytes. `xprop_atoms`: no longer than stdout.

## Perf history (PC Linux, REMEAS-2, K=5, the earlier shape)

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
