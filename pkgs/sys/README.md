# sys

Facts about the own process, random UUIDs, and tying another process to this one. Add `sys` to the package's dependencies (it depends on `pkgs/wire`) and
build with `--rust-extern` for `pruv_host` (bridge/host). Linux, macOS and Windows; Rust back end only.

| Function | Result |
| --- | --- |
| `self_pid()` | the id of this process |
| `self_ppid()` | the id of the parent; -1 when the system would not say, 0 when there is no visible parent |
| `self_rss()` | resident memory in bytes (working set on Windows); -1 when the system does not give it |
| `env_get(name, inout found)` | the value of a variable; `found` separates unset from empty |
| `env_name_ok(name)` | not empty, no `=`, no NUL |
| `build_os()`, `build_arch()` | what the program was compiled for, in Rust's names |
| `tether(pid, inout err)` | a `Tether`: `pid` is killed when it is dropped or this process ends, however it ends |
| `untether(t)` | removes the tie and leaves the process running |
| `exit_now(code)` | ends the process with `code` (0..=255); destructors do not run, `ensures false` |
| `uuid_v4(inout ok)` | a random UUID as 36 characters; `ok` is false when the random source fails |
| `statm_resident_bytes(text, n, page)` | the parser of Linux `/proc/self/statm` behind `self_rss` |

On Windows the parent id is the one recorded when the process was created, so that parent may have exited. Parts of an
environment value that are not Unicode become U+FFFD, and names are case-insensitive on Windows.

`tether` is for a child that must not outlive its parent. Tie it right after starting it; a parent that dies between
the two calls leaves the child running. On Windows the process joins a kill-on-close Job object. Linux and macOS have
no such call for a running process, so a small `/bin/sh` watcher in its own process group waits on a pipe from this
process and needs `/bin/sh` to exist. Processes the tied process started earlier are not covered. After the tied
process has ended and been waited for, call `untether`, so that a reused id is never killed.

The system calls are in bridge/host and only convert values. Name checks, the `statm` parser and the UUID text are
Pruv. The declarations of the system calls are trusted, and a program that uses this package keeps the run-time checks
of vector reads and pushes (SPEC.md R-6d-2a).
