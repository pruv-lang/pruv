# LMAP-UG / LMAP-ADU — git settings decisions (Lair `src/backend/git-settings.ts`)

Lair commit `18e452470`. The judged pieces (line numbers at the pin; `run.py` asserts the sha256 of every range on each run) of
`src/backend/git-settings.ts`: `LOCAL_TIME_MS` .. `REMOTE_PROJECTS` 15-20, `remoteCache` 29, `config` .. `readHttps` 32-73,
`readSsh` 94-108, `readGit` .. `ghHostState` 110-201 (`readAuthor`, `remoteHost`, `serviceOf`, `readRemoteHosts`), `KEY_FILE_MAX` 326,
`isGhHelper` 330, `transportOf` .. `classifyCheck` 360-395 (`pickRemote`), `PAGE` 447-451, `linuxGitCommand` .. `installPlan` 465-496,
`sameList` 585, `agentKeys` .. `readPublicKey` 645-679; plus `ENV_TOKEN` (`src/backend/github.ts` 252). The judge runs these lines
unchanged behind a stub preamble (`gitRun`, `findGit`, `execFile`, `sshAddPath`, `findProgram`, `xcodeSelectInstall`, `readFile`,
`lstat`, `realpath`, `stat`, `homedir` answer from the case's world).

## Entries (`hand/gitsetpick.rs`, `root.pruv`, same 20 functions in the same order)

`config_value`, `helper_kind`, `https_helpers`, `ssh_state`, `git_version`, `author_local`, `remote_host`, `service_of`,
`remote_counts`, `gh_host_state`, `is_gh_helper`, `transport_of`, `pick_remote`, `classify_check`, `linux_git_command`,
`install_plan`, `same_list`, `agent_keys`, `pub_name_ok`, `public_key_line`.

Shape (LMAP-ADU): record counts and positions are `usize`, bytes are `u8`, helpers return `&str` views (`str` views in Pruv)
instead of offset pairs, and the two folder entries take `Vec<FolderOut>` (`out`, `ok`) records (`&[FolderOut]` in hand,
`&Vec<FolderOut>` in the Pruv binding on both back ends). Where a view must be kept across lines (`pick_remote`'s first
non-`origin` match, `public_key_line`'s one non-blank line) both sides keep the line's `usize` start and end, because Pruv has
no reassignable `str` local. `structure()` compares every fn (with parameter names) and every type (with member names).

Redesign (Step 0, the full list is in the work NOTES):

* Regexes (`helperKind`, `remoteHost` URL / scp forms, `pickRemote` line, `classifyCheck`, `ENV_TOKEN`, `/^git version\s+/i`) →
  byte matchers that keep the regex's backtracking order (lazy helper name with `.exe` tried first, the `[v6]` host branch first,
  greedy `.url ` in the remote line, `.` stopping at `\r` U+2028 U+2029). `/i` without `u` folds ASCII only, so the byte compares are exact.
* Process / file IO stays with the host: it passes exit codes (`-1` = threw or timed out), stdout text, `found` / `ok` flags,
  `is_file` / `size`, the `os-release` text and `brew` / `winget` presence.
* `readHttps` helper list + reset → the last helper after the last empty line and its `store` flag (`HttpsOut`), no record-Vec edit.
* `readRemoteHosts` / `pickRemote`: the host passes folder outputs in folder order (the Lair workers and the 4-at-a-time batches
  give the same order and the same first hit); the port takes the first 50. The per-folder `Set` → "folder it was last counted in"
  in a borrowed `HashMap<&str, usize>`; counts come out in first-seen order as `Vec<HostCount>`.
* `GhAuth` union → `AuthKind` + `has_entry` / `entry_ok` + `Vec<AccountIn>`; `undefined` → `GhState::Absent`.
* `agentKeys` `Set` → first-seen `Vec<String>` (a borrowed `HashSet<&str>` second pass); `readPublicKey` → `pub_name_ok` +
  `public_key_line`.
* JS `trim` / `\s` = JS white space (U+0009-000D, 0020, 00A0, 1680, 2000-200A, 2028, 2029, 202F, 205F, 3000, FEFF) as UTF-8 byte patterns.

Hand Rust walks bytes as `u8` / `usize`; no regex crate, no per-element `forall` on entries, no sort, no in-place record-Vec edits.

## Not ported (host)

Spawning git / ssh-add, `findGit`, `findProgram`, `xcodeSelectInstall`, file reads / `lstat` / `realpath` / `stat`, `remoteCache`,
`loadGhAuth`, the Promise workers / batching, `GitSettings` assembly, `readGlobalAuthor` / `writeAuthor` and other writers.

## Known differences

| id | kind | Lair | here |
| --- | --- | --- | --- |
| KD-1 | case | `toLowerCase` is Unicode: U+212A (Kelvin) lowercases to `k`, so `osxkeychain` / `keyring` spelled with it match | ASCII compare; not generated |
| KD-2 | case | `remoteHost` lowercases non-ASCII upper-case host letters | ASCII lowercase only; non-ASCII upper-case hosts not generated |
| KD-3 | host | `auth.hosts[host]` on a prototype key (`constructor`, `__proto__`) | the host passes `has_entry`; such hosts are not generated |
| KD-4 | bound | unbounded strings / arrays / counts | Pruv pushes stop at 1e9 bytes / 2^40-1 items, `keys` stops at 2^40; not reachable, not judged |

Gaps cited: LMAPAL-G2 (consts are fns: `remote_projects`, `key_file_max`), LMAPADU-S1 (Pruv-only bounded `push_s`).
The slice endpoints carry UTF-8 boundary facts through contracts and loop invariants.

## Results (LMAP-ADU, PC Linux, 2026-12-11)

15222 cases (15117 generated + 105 fixed) on hand, rs/rust and rs/llvm: 0 unexplained differences. Mutants 68/68 killed (67
detected by cases, `same_prefix` rejected by the proof). Structure: 55 fns, 22 types, 0 differences besides LMAPADU-S1 /
LMAPAL-G2.

Perf smoke (9 alternating rounds, Pruv / hand; time, allocations, peak heap, max RSS). Max RSS is 1.00x in every cell. Every
cell not listed is at or under 1.0x:

| cell | over 1.0x | row |
| --- | --- | --- |
| rs/rust `service_M` / `service_L` | time 1.04x / 1.004x | LMAPADU-P1, P2 |
| rs/rust `agent_keys_M` | time 1.09x | LMAPADU-P3 |
| rs/llvm `counts_M` / `counts_L` | peak heap 1.02x / 1.001x | LMAPADU-P4, P5 |
| rs/llvm `service_M` / `service_L` | time 2.97x / 2.99x, one allocation per run (hand 0) | LMAPADU-P6, P7 |
| rs/llvm `agent_keys_M` | peak heap 1.53x, time 1.24x | LMAPADU-P8 |
| rs/llvm `gh_tiny` | peak heap 2.66x, allocations 1.25x, time 1.32x | LMAPADU-P9 |

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/git-settings.ts`, `DIR/src/backend/github.ts` at the pin; never committed).

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed N]
```

Case kinds: `V` configValue, `W` helperKind, `T` readHttps, `S` readSsh, `R` readGit, `U` readAuthor (project part), `H` remoteHost +
serviceOf, `C` readRemoteHosts, `A` ghHostState, `X` isGhHelper / transportOf / sameList, `P` pickRemote, `K` classifyCheck,
`L` linuxGitCommand, `I` installPlan (all platforms, tools, brew / winget, os-release), `Y` agentKeys, `B` readPublicKey.

Smoke cells: `https` M / L (2000 / 20000 helper lines), `counts` M / L (50 folders × 40 / 400 remote lines), `service` M / L
(2000 / 20000 gh hosts), `pick` M (50 × 40, hit in the last folder), `classify` M, `agent_keys` M (2000 lines), `linux`, `install`,
`pubkey`, `gh` tiny; allocation count and peak heap come from the counting allocator, max RSS from the runner process.
