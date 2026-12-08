# LMAP-UG — git settings decisions (Lair `src/backend/git-settings.ts`)

Lair commit `18e452470`. The judged pieces (line numbers at the pin, asserted by `run.py` on every run) of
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

Gaps cited: P11 / LMAPRP-G1 (record `usize` fields rejected on rs/llvm, so `SshOut.keys`, `HostCount.count`, `Pick.folder_at` are
`i64` in Pruv, `usize` in hand). New rows: LMAPUG-P1 (rs/llvm `service` 2.9x: bounds-checked `vec_get` loop over the
`Vec<String>` view), LMAPUG-P2 (rs/llvm `agent_keys_M` peak 1.53x: borrowed-key set table; ns 1.07x two-pass dedupe),
LMAPUG-P3 (cells 1.0-1.5x: `gh_tiny` rs/llvm peak 1.45x, counts peak 1.02x, service rs/rust noise).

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
`pubkey`, `gh` tiny; allocation count and peak heap come from the counting allocator.
