# Terminal socket gates

This benchmark ports the pure gates of Lair `src/server/terminal-socket.ts` at commit `5f14b25b`.
The Node judge asserts each selected excerpt at its pinned line number (lines 7-11, 19-41,
53-57, 119-126, 128-142, 161-179, 181-185), then loads the real module with fake `fs`, a fake
socket and fake timers, and observes thrown messages, destroyed sockets, delivered messages
and written frames.

The host owns sockets, timers, the filesystem calls, JSON parsing and the client queue state.

| Entry | Meaning |
| --- | --- |
| `sock_path_ok(len)` | Socket path length gate. |
| `dir_code(plain_dir, mode, owner_ok)` | 0 ok, 1 not a plain directory, 2 mode, 3 owner. |
| `socket_file_code(...)` | 0 ok, 1 symlink, 2 not a socket, 3 mode, 4 owner. |
| `secrets_match(a, b)` | Byte compare, false for empty or unequal length. |
| `frame_end(buffer, from)` | Index of the first newline at or after `from`, or -1. |
| `frame_ok(byte_len)` | Frame is within the 8 MiB cap. |
| `hello_code(...)` | 0 accept, 1..5 rejection reason of the handshake line. |
| `enqueue_ok(...)`, `accept_ok(...)` | Per-client queue and pending-connection caps. |

Run: `python3 bench/l3/termsock/run.py --only cases|mutants|perf` with the pinned Lair copy in
`bench/l3/termsock/_lair` (untracked).
