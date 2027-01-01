# sys

Facts about the own process, its standard input and output, random UUIDs, and tying another process to this one. Add `sys` to the package's dependencies (it depends on `pkgs/wire`) and
build with `--rust-extern` for `pruv_host` (bridge/host). Linux, macOS and Windows; Rust back end only.

| Function | Result |
| --- | --- |
| `self_pid()` | the id of this process |
| `self_ppid()` | the id of the parent; -1 when the system would not say, 0 when there is no visible parent |
| `self_rss()` | resident memory in bytes (working set on Windows); -1 when the system does not give it |
| `env_get(name, inout found)` | the value of a variable; `found` separates unset from empty |
| `env_name_ok(name)` | not empty, no `=`, no NUL |
| `self_uid()` | the real user id; 0 on Windows, as the owner `uid` of `stat` there |
| `self_args(inout ok)` | the command line, the program name first; `ok` is false when an argument is not Unicode |
| `self_exe(inout ok)` | the path of the running executable |
| `stdin_read(inout buf, start)` | one read into `buf[start..]`; 0 only at the end of the input, -1 on failure |
| `stdout_write(data)` | writes all of `data` and flushes, in order with `print`; false on failure |
| `build_os()`, `build_arch()` | what the program was compiled for, in Rust's names |
| `tether(pid, inout err)` | a `Tether`: `pid` is killed when it is dropped or this process ends, however it ends |
| `untether(t)` | removes the tie and leaves the process running |
| `child_ended(pid)` | whether a child has ended and was not waited for; does not wait |
| `exit_now(code)` | ends the process with `code` (0..=255); destructors do not run, `ensures false` |
| `uuid_v4(inout ok)` | a random UUID as 36 characters; `ok` is false when the random source fails |
| `statm_resident_bytes(text, n, page)` | the parser of Linux `/proc/self/statm` behind `self_rss` |

On Windows the parent id is the one recorded when the process was created, so that parent may have exited. Parts of an
environment value that are not Unicode become U+FFFD, and names are case-insensitive on Windows.

`self_args` and `self_exe` copy what the system holds once. `stdin_read` reads into the caller's buffer
and `stdout_write` writes from it, through std's buffered `Stdin` and `Stdout`.

`tether` is for a child that must not outlive its parent. Tie it right after starting it; a parent that dies between
the two calls leaves the child running. What dies differs: on Windows the process joins a kill-on-close Job object,
so processes it starts after the tie die with it; on Linux and macOS only the tied process is killed. Processes it
started before the tie are covered nowhere. Tie a process once: Windows refuses after some tens of ties of the
same process. A `Tether` dropped kills, so a function that can drop one declares
`! proc`; call `untether` to let the process live.

Linux and macOS compare the process's start time right before killing it, so that a process that got the same id
later is normally left alone. A gap remains: the comparison and the kill are two steps, and when this process has
ended macOS compares to the second only. The kill at the end of this process is done by a `/bin/sh` watcher in its
own process group, which also needs `/proc` and `/bin/cat` on Linux and `/bin/ps` and `/bin/date` on macOS (a sandbox
that forbids `ps` makes `tether` fail). A drop that cannot read the start time has the watcher do the kill, and
`tether` and such a drop wait at most ten seconds for it. A process this one may no longer signal is not killed. See
SPEC.md R-6d-13e.

The system calls are in bridge/host and only convert values, with one exception: the watcher of Linux and macOS is
the operating system mechanism that stands in for a Windows Job object, and it lives in that glue. Name checks, the `statm` parser and the UUID text are
Pruv. The declarations of the system calls are trusted, and a program that uses this package keeps the run-time checks
of vector reads and pushes (SPEC.md R-6d-2a).
