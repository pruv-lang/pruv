# sshprompt (LMAP-NO)

Pure parts of Lair `src/desktop/remote-routes/ssh-first-login.ts` (250 lines, Lair commit d0be5789; identical to 417befa1).
IO, node-pty, awaits and the ACL script text stay on the host.

## Pieces
- `prompt_ends` — `PROMPT = /password:\s*$|Password for/i` (l46) as a byte loop with ASCII fold.
- `pty_tail`, `pty_prompt`, `pty_action`, `pty_marker` — the per-chunk `onData` step (l101-126): password strip, last 2048 / 256 UTF-16 units,
  marker seen, first / second password ask.
- `pty_failure` — the `failure` map (l142); the host passes the `classifySshFailure` code.
- `encoded_command` — `windowsRemoteCommand` (l74-77): `-EncodedCommand` + base64 of UTF-16LE.
- `password_ok`, `key_line_ok`, `key_write` — input checks (l173, l217) and the key write text (l224).
- `poll_verdict` — connect poll order (l190-196); `install_outcome` — installKey ladder (l233-239).

## Run
`python3 bench/l3/sshprompt/run.py --lair-copy bench/l3/sshprompt/lair-copy [--perf --rounds 3]`
(Node judge over generated + random cases, hand Rust, Pruv rs/rust and rs/llvm, 7 mutants). `lair-copy/` holds the pinned TS file.
