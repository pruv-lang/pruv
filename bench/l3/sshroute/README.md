# LMAP-TE · SSH route decisions

Source is Lair `src/remote/ssh-route.ts` at commit `dc75b4738`. The judge loads three line ranges, each asserted by
sha256: `SshPlatform` .. `removeAuthorizedKeyLines`, `parseWindowsSshdService` and `SshNetworkKind` .. `classifySshFailure`.

| Piece | Lair location | Benchmark entry |
| --- | --- | --- |
| Validate address, user, host, port text, device ID, public key | `ssh-route.ts:40–100` | `is_tailscale_address`, `is_valid_ssh_user`, `is_valid_ssh_host`, `parse_port`, `is_valid_device_id`, `parse_ssh_public_key` |
| Format and parse routes | `ssh-route.ts:112–133` | `format_ssh_route`, `parse_ssh_route` |
| Read and write link fields | `ssh-route.ts:135–168` | `parse_ssh_link`, `build_ssh_link_pairs` |
| Quote paths and build arguments | `ssh-route.ts:191–251` | `quote_option_path`, `build_tunnel_args`, `build_command_args`, `build_known_hosts_line`, `forbidden_remote_port` |
| Build, parse and remove managed key lines | `ssh-route.ts:253–347` | `exit_command_for`, `sanitize_device_name`, `build_authorized_key_line`, `split_outside_quotes`, `parse_authorized_key_lines`, `remove_authorized_key_lines` |
| Judge firewall profiles | `ssh-route.ts:406–478` | `judge_firewall` |
| Read OS service state and classify failure text | `ssh-route.ts:480–519` | `parse_systemctl_is_active`, `parse_systemd_units`, `parse_launchctl`, `classify_ssh_failure` |

`hand/sshroute.rs` was written first; `root.pruv` follows it function by function and type by type
(`run.py --only structure`: 0 differences).

## Known differences and host boundaries

- **KD-1 (LMAPCF-G1).** The benchmark accepts the ASCII subset of SSH account names. Windows-style single spaces between words are supported, with the original leading-hyphen and length constraints. The spec oracle rejects names requiring Unicode letter or number classification.
- **KD-2 (sshline KD-1).** Public-key trim and field splitting use ASCII whitespace. The spec oracle treats non-ASCII JavaScript whitespace in a public-key input as ordinary characters. The new authorized-key line parser and service-state walkers handle the JavaScript whitespace set.
- **KD-3.** The host applies `encodeURIComponent` and supplies decoded link fields. The harness serializes the accepted values with the same UTF-8 percent encoding and the judge checks the full serialized pairs against Lair.
- The host extracts Windows JSON fields and normalizes connectivity and rule flags. `judge_firewall` returns the
  blocked kinds as a list in Lair's first-seen order; `parse_systemd_units` returns units in Lair's order.
  `parseWindowsSshdService` (JSON reading) has no port function, so `OsState::Missing` is never produced. Windows
  service JSON and admin ACL scripts remain host-owned.
- List, key and removal entries that require a text bound are judged with at most 1 MiB of UTF-8 input. Ports are integral or absent. Unknown JavaScript input types are represented by the host before calling typed entries.

## Language-forced differences from the hand Rust

| Hand Rust | `root.pruv` | Gap |
| --- | --- | --- |
| `Result<Vec<String>, ArgsError>` | `struct SshArgs { error: Option<ArgsError>, args: Vec<String> }` | LMAPPLAN210-G1 |
| `Removed.removed: usize` | `Removed.removed: i64` | LMAPUS-L1 (rs/llvm) |

Ports are `usize` in both (narrow integers are refused). Inside function bodies the port guards each byte slice with
`is_char_boundary`, where the hand slices directly.

## Results (LMAP-ADO, 2026-12-11)

Structure diff against the hand Rust: 0 (70 fns, 21 types, apart from the table above). Cases (Mac): 1710 (59 fixed,
1651 generated), 0 unexplained differences on rs/rust and rs/llvm, 111 known differences. Mutants (Mac): 18 of 18.

Perf smoke (PC Linux, 9 alternating rounds), time Pruv / hand: rs/rust 0.802x-1.043x, rs/llvm 0.820x-1.243x
(highest: `split_outside_quotes-M`). Max RSS 1.000x in every cell. Peak heap is equal except rs/llvm
`parse_systemd_units-M` (34 vs 8 B: the entry collects the enum list again).

## Run

From this directory, use Node with `node:module.stripTypeScriptTypes`, Python 3, rustc, clang, and a recent release compiler.

```sh
python3 run.py --only structure
python3 run.py --only cases --lair-copy _wk/lair
python3 run.py --only mutants --lair-copy _wk/lair
python3 run.py --only perf --lair-copy _wk/lair
```

Omit `--only` to run all steps. With no `--lair-copy`, `LAIR_REPO` supplies the pinned source via `git show`.
Set `PRUVC_RS` or pass `--compiler` to select a compiler. LLVM linking uses `tests/llvm_lto.py`.
The judge verifies the pinned range hashes and executes source slices after stripping types. Smoke measures timed calls and peak process RSS for hand Rust and both Pruv backends. A separately linked harness counts allocations and reallocations. The `work/` directory is disposable.
