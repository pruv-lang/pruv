# LMAP-SQ

The port covers the pure Tailscale wait and SSH form decisions at Lair commit
`6e0d8b40`. The compiler baseline is Pruv main `87c188af`.

| Lair source under `src/renderer/` | Lines | Entry |
| --- | --- | --- |
| `remote-tailscale-steps.ts` | 91–93 | `is_ts_human` |
| `remote-tailscale-steps.ts` | 96–98 | `is_ts_net` |
| `remote-tailscale-steps.ts` | 104 | `wait_key` |
| `remote-tailscale-steps.ts` | 118–125 | `kind_of_phase` |
| `remote-tailscale-steps.ts` | 128–131 | `settled_by` |
| `remote-tailscale-steps.ts` | 219–227 | `reopen_of` |
| `remote-ssh-connect.ts` | 17–37 | `ssh_err` |
| `remote-ssh-connect.ts` | 70 | `unreachable` |
| `remote-ssh-connect.ts` | 76–81 | `ssh_link_ok` |
| `remote-ssh-connect.ts` | 90 | `ssh_wanted` |
| `remote-ssh-connect.ts` | 93 | `ssh_dirty` |
| `remote-ssh-connect.ts` | 347–357 | `ssh_line` |

The host supplies the parsed hostname (or an empty hostname when parsing fails),
wait and form snapshots, and the SSH capability flag for `ssh_wanted`. The host
also applies the capability guard before calling `ssh_link_ok`. It handles DOM,
localization, route parsing, IPC, timers, and persistent state. A failed SSH line
carries its `SshErr` reason for the host to localize. A missing wait produces an
empty key. A present wait formats `job:owner:kind:x-or-w:o-or-c` with the exact TS
labels and one-letter flags. The oracle covers integers in the JavaScript safe
integer range.

Hand Rust walks bytes as `u8` with `usize` positions (LMAPHE-S1). Both
implementations recognize ECMAScript trim whitespace and compare only the ASCII
host suffix and link prefix case-insensitively. Query scanning recognizes
`URLSearchParams.has('s')`: it accepts a bare `s`, an empty value, or an encoded
`%73` key, and matches keys case-sensitively. The SSH route decoder stays in the
host. These decisions need no helpers from `sshline`.

## Run

Run from this directory with Python 3, Node with `node:module` TypeScript
stripping, Z3, rustc, a release `pruvc` and clang for the LLVM lane.

```sh
python3 run.py cases
python3 run.py mutants
python3 run.py perf
```

The default fetches the two pins with local `git show` using `LAIR_REPO` (or
`/Users/spica4345/Projects/lair`). Add `--lair-copy DIR` to any command when
`DIR/src/renderer/` already contains the pinned files. The judge checks each full
file's SHA-256 before cutting consecutive source lines. The VM strips export
markers and TS types and supplies host inputs and i18n keys. The runner builds
separate hand, rs/rust, and rs/llvm harnesses, then compares hex-encoded string or
tagged scalar packets with the Node output. Mutants run on rs/rust. The LLVM
harness uses the repository ThinLTO linking helper.

`PRUVC_RS`, `RUSTC`, and `CLANG` select the tools. Without `PRUVC_RS`, the runner
checks `.scratch/target/release/pruvc` and the repository release target.
`cases --backend hand|rust|llvm` can select a lane. `--seed` and `--random`
control the generated cases. `perf --rounds N` reports median nanoseconds per
call and median per-process maximum RSS for each smoke cell. See
[NOTES.draft.md](NOTES.draft.md) for the measured results.
