# LMAP-TE · SSH route decisions

Source is Lair `src/remote/ssh-route.ts` at commit `6fc47362c`.
The benchmark evaluates pure functions on strings and typed rows.

| Piece | Lair location | Benchmark entry |
| --- | --- | --- |
| Validate user, port text and device ID | `ssh-route.ts:54–57,75–84` | `is_valid_ssh_user`, `parse_port`, `is_valid_device_id` |
| Format and parse routes | `ssh-route.ts:112–133` | `format_ssh_route`, `parse_ssh_route` |
| Read and write link fields | `ssh-route.ts:135–170` | `parse_ssh_link`, `build_ssh_link_pairs`, `link_host_key`, and the route and port entries |
| Quote paths and build connection options and arguments | `ssh-route.ts:191–244` | `quote_option_path`, `tunnel_verdict`, `build_tunnel_args`, `build_command_args` |
| Build, parse and remove managed key lines | `ssh-route.ts:253–347` | `exit_command_for`, `sanitize_device_name`, `build_authorized_key_line`, `split_outside_quotes`, `parse_authorized_key_lines`, `removed_text`, `removed_count` |
| Judge firewall profiles | `ssh-route.ts:439–478` | `firewall_kinds`, `firewall_blocked`, `firewall_verdict` |
| Read OS service state and classify failure text | `ssh-route.ts:480–519` | `parse_systemctl_is_active`, `parse_systemd_units`, `parse_launchctl`, `classify_ssh_failure` |

Host and public-key validators, their byte classes and the known-hosts formatter come from [sshline](../sshline/README.md).
The shared prohibited-port predicate comes from [sshkeyscan](../sshkeyscan/README.md).
Unicode whitespace in the new line walkers uses the whitespace table from [acctname](../acctname/README.md).
New hand-written byte walks use `u8` bytes and `usize` indices. The copied sshline code retains its original private index and key-type representations.

## Known differences and host boundaries

- **KD-1 (LMAPCF-G1).** The benchmark accepts the ASCII subset of SSH account names. Windows-style single spaces between words are supported, with the original leading-hyphen and length constraints. The spec oracle rejects names requiring Unicode letter or number classification.
- **KD-2 (sshline KD-1).** Public-key trim and field splitting use ASCII whitespace. The spec oracle treats non-ASCII JavaScript whitespace in a public-key input as ordinary characters. The new authorized-key line parser and service-state walkers handle the JavaScript whitespace set.
- **KD-3.** The host applies `encodeURIComponent` and supplies decoded link fields. The harness serializes the accepted values with the same UTF-8 percent encoding and the judge checks the full serialized pairs against Lair.
- The host extracts Windows JSON fields, normalizes connectivity and rule flags, and maps the three profile flags to the host representation. The flags represent membership. A caller requiring Lair's first-seen order can project the flags over the input connections in that order. Windows service JSON and admin ACL scripts remain host-owned.
- List, key and removal entries that require a text bound are judged with at most 1 MiB of UTF-8 input. Ports are integral or absent. Unknown JavaScript input types are represented by the host before calling typed entries.

## Entry shapes

| Reproduction accepted by both backends | Benchmark shape | Rejected shapes and gap |
| --- | --- | --- |
| `te1f_route_i64`, `te1d_link_vec_only` | Direct single-route result with `i64` port and vector of route structs with `usize` port | `te1_route`, `te1b_route_u16`, `te1c_route_opt_only`, `te1e_route_i64_flag` with small integers beside owned text fail in rs/llvm (LMAPQM-G1 / LMAPQO-G1) |
| `te3b_args_split` | Verdict enum, separate argv vector, and a `Ports` record with optional tailscale port | `te2_args_record`, `te3_args_flat` reject enum payloads containing `Vec<String>` on both backends (`foreign_owned_type`) |
| `te4c_keys_no_removed` | Key-entry vector and separate removal text and count | `te4_keys`, `te4b_removed_only` reject `{text, removed}` in rs/llvm (LMAPQM-G1 / LMAPQO-G1) |
| `te5c_os_bools` | State enums and unit/profile flag records | `te5_os` rejects a vector of enums inside a record (LMAPRG-G1), and `te5b_os_split` rejects a vector of enums as an entry result (LMAPQY-G2) |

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
The judge verifies the pinned file hash and executes source slices after stripping types. Smoke measures timed calls and peak process RSS for hand Rust and both Pruv backends. A separately linked harness counts allocations and reallocations. The `work/` directory is disposable.
