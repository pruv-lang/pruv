# SSH tool gates

This benchmark ports the pure parts of Lair `src/desktop/remote-routes/ssh-keys.ts` at commit
`5f14b25b`: tool candidate paths, the app key comment, the known_hosts host pattern and the
known_hosts rewrite, plus the app data paths. The Node judge asserts each excerpt at its pinned
line (28, 49, 85, 110), then drives the real module with fake `fs`, `execFile` and probe output
and observes the candidate list from `findSshTool`, the `-C` comment of `ensureAppKey` and the
pattern and rewritten text of `addKnownHost`.

The host owns the filesystem, process spawning and environment. Node `path.posix` / `path.win32`
`normalize` and `join` (including the CVE-2024-36139 `.\` guard) are ported inside the bench.

| Entry | Meaning |
| --- | --- |
| `join_path(dir, tail, win)` | Node `path.join` of two parts for posix or win32. |
| `app_path(data_dir, which, win)` | App key / pub / known_hosts path under the data dir. |
| `tool_candidates(name, win, system_root, pathext, path_env, delimiter)` | Candidate paths in search order. |
| `key_comment(device_name)` | `-C` comment, capped at 53 bytes. |
| `known_pattern(host, port)` | `host` or `[host]:port` pattern. |
| `known_hosts_after(existing, pattern, line)` | Drops matching and blank lines, appends `line`. |

Known decisions:
- KD-QG-1: a win32 UNC first part makes Node return the joined UNC form; the host calls `path.join` for it. In `tool_candidates` an empty element marks that slot; the judge asserts the predicate equals "real result starts with `\\`".
- KD-QG-2: the tool name must be non-empty (odd names `\`, `/`, `.` are tested).
- KD-QG-3: PATHEXT lower-casing is ASCII only.
- KD-QG-4: `requires` bounds: path_env <= 1e6, pathext <= 256, name <= 1000, existing / pattern / line <= 1048576, dir + tail <= 1048574.

Run: `python3 bench/l3/sshtools/run.py --only cases|mutants|perf` with the pinned Lair copy in
`bench/l3/sshtools/_lair` (untracked). Perf is a smoke on PC Linux with time and memory.
