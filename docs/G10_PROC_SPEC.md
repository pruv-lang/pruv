# G10: the `proc` effect and the owned `Process` handle

Status: **Implemented.**

This document defines the process slice that `docs/G10_SPEC.md` §9 deferred. A Pruv program can start a
child from a program and an argument list, write and close its stdin, read its stdout and stderr, and end
ownership with `proc_wait` or `proc_kill`.

Python `pruvc` gets each feature first and `pruvc-rs` ports it in the same batch. The Rust source backend
uses `std::process`. The LLVM backend reaches the same Rust runtime through the G6 Rust shim, exactly as
`File` does. There is no C process runtime in this slice.

The rules and gates in §3–§8 are acceptance conditions, not measurements.

## 1. Goals

- Run a program with an ordered argument list, never through a shell.
- Choose the working directory.
- Write strings or bytes to stdin and close it explicitly.
- Read stdout and stderr in chunks or read everything that is left.
- Get the exit status, or kill the child.
- A `Process` can move, but on every normal control-flow path its last owner must consume it with
  `proc_wait` or `proc_kill`.
- Spawn and pipe I/O failures are values.
- Both compilers and both backends agree on meaning, diagnostics and generated output.

The existing ownership checker is reused. Only `Process` gets the new must-consume rule. The `File`
auto-close policy does not change.

Repository facts this design relies on:

- The effect list is `io`, `alloc`, `fs` (`pruvc/vparser.py`, `C/parser.rs`).
- `[str]`, `Vec<str>` and `Vec<String>` are not supported (`pruvc/check.py` array/collection payload rules),
  so an argument list needs its own type.
- An owned catalog type cannot sit inside `Result` (`pruvc/check.py`), so `Result<Process>` is not allowed.
- `file_open_read` returns a `File`, not a `Result`; failure is `file_ok == false`.
- The ownership checker tracks live/dead/maybe, moves, branch joins and loop restoration, but today it does
  not require a live owner to be consumed at scope end or return.
- `par` blocks reject `io`, `fs`, `proc`, `net` and `async`; `par for` workers may reach `fs` and `proc`
  (`C/check/par_for.rs`).
- LLVM keeps `File` as an opaque pointer; consuming adapters unbox, updates return a new box; scope cleanup
  calls the drop adapter on non-null owned slots. Native `--emit exe|obj` refuses shim programs with
  `codegen/foreign_target`.

Path abbreviations: `C/` = `pruvc-rs/crates/pruv-core/src/`, `P/` = `pruvc-rs/crates/pruv-proof/src/`,
`D/` = `pruvc-rs/crates/pruvc/src/`.

## 2. User surface

### 2.1 The `proc` effect

`proc` is the fourth effect name.

```pruv
fn run(program: str) -> Result<i64> ! proc, alloc
```

`proc` does not include `io` or `fs`. Reading a child's stdout is `proc`; Pruv's own `print` stays `io`.

Spawn and state-changing operations need `proc, alloc` (output collection and buffers allocate). The
argument builder and `proc_bytes` need `alloc` only. Observers have no effect.

### 2.2 Types

**`Process`** — owned catalog type, internal key `process`, generated Rust name `pruv_Process`.

- Allowed as a local, a `take` parameter, a read-only borrowed parameter, and the result of an internal
  function.
- No copies, no aliases, no storage inside owned containers (struct, enum, array, Option, Result,
  collections).
- Cannot be a parameter or result of a host entry.
- Moves use `move p`.
- Auto-drop cannot discharge it. A handle from a failed spawn must also be consumed by `wait` or `kill`.
- A `Process` owns the child, its stdin, both output collectors and the public read buffers.

**`ProcessArgs`** — small owned catalog type for argument lists, internal key `process_args`, generated
Rust name `pruv_ProcessArgs { args: Vec<String> }`. It exists only because `[str]` is not supported; this
slice does not generalize collections.

- Ordered list of UTF-8 strings.
- Affine with auto-drop, like `String`. Not must-consume.
- Same placement limits as `Process`.
- `proc_spawn` borrows it and copies what it needs.
- An empty string is kept as one argument. No argument is split on spaces or parsed for quotes.

### 2.3 Catalog operations

Notation (descriptive only, not syntax): `P` = `Process`, `A` = `ProcessArgs`, stream `s`: `1` = stdout,
`2` = stderr, `M` = the existing array length bound `2^40`, `ok(p)` = `proc_ok(p)`, `err(p)` =
`proc_error(p)`, `open(p)` = `proc_stdin_open(p)`, `size(p,s)` = `proc_size(p,s)`, `eof(p,s)` =
`proc_eof(p,s)`.

Parameter observers in contracts mean the value **at call entry**.

#### Argument list

| Operation | Effect | Contract / meaning |
|---|---|---|
| `proc_args_new() -> ProcessArgs` | `alloc` | ensures `proc_args_len(result) == 0` |
| `proc_args_push(take a: ProcessArgs, arg: str) -> ProcessArgs` | `alloc` | requires `proc_args_len(a) < M`; ensures `proc_args_len(result) == proc_args_len(a) + 1`; appends `arg` unchanged |
| `proc_args_len(a: ProcessArgs) -> i64` | none | ensures `0 <= result && result <= M`; allowed in code and contracts |

An argument containing NUL can be stored; `proc_spawn` reports it as input error 1. The builder has no
failure state.

#### Spawn and stdin

| Operation | Effect | Contract / meaning |
|---|---|---|
| `proc_spawn(program: str, args: ProcessArgs, cwd: str) -> Process` | `proc, alloc` | no requires. Success: `ok(result) && open(result)`. Failure: `!ok(result) && !open(result)` with error 1 or 2. Both public buffers empty, both EOFs false |
| `proc_spawn_env(program: str, args: ProcessArgs, cwd: str, env_names: ProcessArgs, env_values: ProcessArgs) -> Process` | `proc, alloc` | same contract as `proc_spawn` (no requires; success `ok && open`, failure `!ok && !open` with error 1 or 2, buffers empty, EOFs false). All parameters borrowed. The child inherits the parent environment, then `(names[i], values[i])` are set in order; see §8b |
| `proc_spawn_quiet(program: str, args: ProcessArgs, cwd: str) -> Process` | `proc, alloc` | same contract as `proc_spawn`; the child's stderr is the null device (`Stdio::null()`), stream 2 is empty and at end of file at the first read (SPEC R-6l-3) |
| `proc_write_str(take p: Process, text: str) -> Process` | `proc, alloc` | requires `ok(p) && open(p)`; writes all UTF-8 bytes; on success the observed state is preserved |
| `proc_write_bytes(take p: Process, data: [u8]) -> Process` | `proc, alloc` | same requires; writes all bytes; on success the observed state is preserved |
| `proc_close_stdin(take p: Process) -> Process` | `proc, alloc` | requires `ok(p) && open(p)`; ensures `!open(result)`; on success buffers and EOFs are preserved |

`cwd == ""` inherits the parent's working directory; otherwise it is the child's working directory. The
parent's own working directory never changes. A bare program name uses the platform search rules; an
explicit path is used as is. Relative program paths combined with a separate cwd differ across platforms,
so programs that need consistency pass an absolute program path.

#### Output and termination

| Operation | Effect | Contract / meaning |
|---|---|---|
| `proc_read(take p: Process, stream: i64, max: i64) -> Process` | `proc, alloc` | requires `ok(p)`, `stream == 1 \|\| stream == 2`, `0 < max && max <= M`; puts the next chunk of that stream in its public buffer |
| `proc_read_all(take p: Process) -> Process` | `proc, alloc` | requires `ok(p) && !open(p)`; reads the rest of both streams to EOF |
| `proc_bytes(p: Process, stream: i64) -> [u8]` | `alloc` | requires a valid stream; independent copy of the public buffer. ensures `len(result) == size(p,stream)` and every element equals the matching `proc_byte` |
| `proc_wait(take p: Process) -> Result<i64>` | `proc, alloc` | no requires. Closes stdin, keeps draining output, waits for the child, consumes the handle |
| `proc_kill(take p: Process) -> Result<i64>` | `proc, alloc` | no requires. Requests termination of the direct child if still running, reaps it, consumes the handle |

`proc_read` success contract:

1. `ok(result)`.
2. `0 <= size(result,stream) && size(result,stream) <= max`.
3. `eof(result,stream) == (size(result,stream) == 0)`.
4. The other stream's buffer and EOF, and the stdin-open state, are preserved.
5. Reading a stream already at EOF gives an empty buffer and EOF true.
6. The chunk with the last bytes may have EOF false; the next, empty read gives EOF true.
7. It blocks until bytes, EOF or an error arrive. "No bytes yet" is never reported as EOF.

`proc_read_all` success contract:

1. `ok(result) && !open(result)`.
2. Both EOFs are true.
3. Each public buffer holds the bytes of that stream **not yet delivered by earlier reads**. Earlier
   buffers are not prepended.
4. No global order between the two streams is defined.

`proc_bytes` returns raw bytes. Child output and partial UTF-8 chunks are never presented as `String`.
UTF-8 validation and line assembly belong to user code.

#### Observers

| Operation | Effect | Contract / meaning |
|---|---|---|
| `proc_ok(p: Process) -> bool` | none | `proc_error(p) == 0` |
| `proc_error(p: Process) -> i64` | none | `0 <= result && result <= 6`; the first published failure code |
| `proc_stdin_open(p: Process) -> bool` | none | stdin writes are allowed; true implies `proc_ok(p)` |
| `proc_eof(p: Process, stream: i64) -> bool` | none | requires a valid stream; EOF seen by the last explicit read |
| `proc_size(p: Process, stream: i64) -> i64` | none | requires a valid stream; ensures `0 <= result && result <= M` |
| `proc_byte(p: Process, stream: i64, i: i64) -> i64` | none | requires a valid stream and `0 <= i && i < proc_size(p,stream)`; ensures `0 <= result && result <= 255` |

Observers are allowed in code and contracts. **Observers never query the OS or the internal queues.** The
same Pruv value always gives the same observer results, even while the child runs. Internal output becomes
public only at the next explicit effect operation.

### 2.4 Failures and exit codes

These codes live only in `proc_error` and in `Err` of the terminal `Result<i64>`. They are not compiler
diagnostic codes.

| Value | Meaning |
|---|---|
| `0` | no published failure |
| `1` | bad input: empty program, NUL in program/argument/cwd, unsupported Windows batch file |
| `2` | spawn, or initial pipe / collector setup, failed |
| `3` | stdout or stderr read failed |
| `4` | stdin write or close failed |
| `5` | reaping the child's exit status failed |
| `6` | the kill request failed |

Rules:

1. A failed spawn returns an empty failed `Process` (the `file_ok` pattern). `Result<Process>` stays
   disallowed.
2. The first published error is kept. Later cleanup errors do not overwrite it.
3. When an update fails: stdin is closed, both public buffers are emptied, both EOFs become false. The
   child is still owned.
4. So after a failure, ordinary read/write cannot meet their requires. `wait` and `kill` are always
   allowed.
5. A write can fail after a partial write. `Err` does not mean "nothing was written". No automatic retry.
6. If a read fails midway, that call's partial data is not published. Earlier `[u8]` copies are unaffected.
7. `wait` and `kill` clean up even when an entry error exists, and return that error as `Err`.
8. `Ok(code)` from `wait`/`kill` is the exit code or platform status. **`Ok(7)` is exit code 7, not a
   failure.**
9. On Unix a signal exit is the negative signal number. On Windows the exit code is the unsigned 32-bit
   value widened to i64. The exact number after a successful kill is not part of the portable contract.
10. Killing a child that already exited succeeds if its status is reaped. The exit/kill race is not error 6.
11. If the kill request fails, the handle is not abandoned; reaping is still attempted and may block.
12. An error result does not guarantee that the OS terminated or reaped the child. Must-consume is the
    program's resource duty, not a proof that failing OS calls succeed.
13. OOM, the Pruv process being killed, and contract-violation aborts are distinct from I/O errors and keep
    the existing allocation and panic policy.

### 2.5 Deadlock and blocking

A program that reads only stdout must not hang because the child's stderr pipe filled up. The child may
also write output while the parent is writing stdin. Therefore:

- In the async runtime on unix (a target with `O_NONBLOCK`), independent internal draining of stdout and stderr
  starts at the first proc operation on the handle
  (`proc_read`, `proc_read_all`, `proc_write`, `proc_wait`; a kill discards the output), not at spawn (R-6l-5e: a handle
  that goes to an event loop instead is read by the loop on the caller thread). A child whose parent does no proc
  operation for a while can be held at the pipe size until the first one; from then on both pipes drain. A program
  that uses only proc operations (the plain runtime), and other targets, start both readers at spawn as before.
- Both pipes are drained whichever stream the caller reads.
- Internal collectors never touch the public observer fields.
- Internal queues are memory-backed and unbounded in this slice. No memory bound is promised for unbounded
  output.
- `wait` and `kill` keep draining, discarding output that will no longer be delivered.
- Protocol deadlocks (the child waiting for input) and children that never exit are not solved.
- A grandchild holding an output pipe can delay EOF and collector join. Process trees and timeouts are
  non-goals.

The internal reader threads are an implementation means. They do not add user-facing async, and
`par` or `par for` workers cannot share a Process.

### 2.6 Examples

These compile, verify and run once A1–A3 land.

```pruv
pub fn version(program: str, cwd: str) -> Result<i64> ! proc, alloc
{
  let mut args: ProcessArgs = proc_args_new();
  args = proc_args_push(move args, "--version");

  let mut p: Process = proc_spawn(program, args, cwd);
  if !proc_ok(p) {
    return proc_wait(move p);
  }

  p = proc_close_stdin(move p);
  if !proc_ok(p) {
    return proc_kill(move p);
  }

  p = proc_read_all(move p);
  if !proc_ok(p) {
    return proc_kill(move p);
  }

  let stdout: [u8] = proc_bytes(p, 1);
  let stderr: [u8] = proc_bytes(p, 2);
  return proc_wait(move p);
}
```

Line streaming reads `proc_read(move p, 1, 4096)` chunks in order and completes a line at LF (`10`),
keeping leftover bytes across chunks and flushing the last unterminated line at EOF. CRLF handling is the
caller's choice. Because Pruv loops need `decreases`, verified streaming takes a finite budget of reads or
bytes:

```pruv
fn read_window(take input: Process, rounds: i64) -> Process ! proc, alloc
  requires proc_ok(input)
  requires 0 <= rounds && rounds <= 1000000
{
  let mut p: Process = move input;
  let mut remaining: i64 = rounds;

  while remaining > 0 && proc_ok(p) && !proc_eof(p, 1)
    invariant 0 <= remaining && remaining <= rounds
    decreases remaining
  {
    p = proc_read(move p, 1, 4096);
    if proc_ok(p) {
      let chunk: [u8] = proc_bytes(p, 1);
      // hand chunk to a line assembler
    }
    remaining = remaining - 1;
  }

  return move p;
}
```

The helper hands the ownership duty back to the caller, who kills on budget exhaustion or waits after
EOF. `decreases` does not prove that external I/O returns, and a loop budget is not a wall-clock timeout.

## 3. Static rules

### 3.1 Effect and names

1. Add `proc` to both parsers and the AST effect description.
2. Catalog effect sets feed the existing `used_effects` check.
3. The unknown-effect hint becomes `io, alloc, fs, proc`.
4. `Process` and `ProcessArgs` normalize to their internal keys like `File`. A user declaration with the
   same name keeps priority, as today.
5. Generated Rust uses `pruv_Process` and `pruv_ProcessArgs`, never a user type name.

### 3.2 Reused ownership rules

- Use after move, double consume, owned alias: `type/foreign_move`.
- Consuming or returning a borrowed handle: `type/foreign_borrow`.
- A loop consumes an outer owner and does not restore it: `type/foreign_loop_move`.
- Storage inside struct, enum, array, Option, Result or a collection: `type/foreign_owned_type`.
- A handle in a host entry signature: `type/entry_signature` for a `pub fn`, `type/foreign_export` for `fn main`
  (the existing checks for other owned handles).
- A trusted Rust declaration that creates or consumes a Process around the catalog: `type/foreign_signature`.

No new public host ABI. Internal functions may return `Process`.

### 3.3 Must-consume for `Process` only

Add Process binding identification and the checks below to Python `_Ownership` and Rust `Ownership`. Do
not write a second ownership analyzer.

1. **Block end:** a `Process` leaving scope while `live` or `maybe` is `type/proc_unconsumed`.
2. **return:** consume the return expression first, then every owned `Process` leaving the function must be
   dead. `return move p` transfers the duty.
3. **Fallthrough:** live `take Process` parameters and locals are checked the same way.
4. **Overwrite:** after evaluating and consuming the RHS, a destination still holding a live/maybe Process
   is rejected. `p = proc_read(move p, 1, 4096)` is allowed; overwriting a live `p` with a new spawn is not.
5. **Temporaries:** an unnamed Process result also carries the duty. `proc_wait(proc_spawn(...))` is
   allowed (taken at once). `proc_ok(proc_spawn(...))` (borrowed then dropped) is rejected, and so is an
   update result that is never used.
6. **Branches:** consumed in one branch only gives maybe at the join, which is rejected at scope end and
   overwrite, not just on use. Consumed in both branches is allowed.
7. **Loops:** the existing outer-owner restoration rule stays. A Process created inside a loop body must be
   consumed or moved out before that iteration's scope ends.
8. **Helpers:** a `take Process` helper must terminate it, pass it to another take helper, or return it. A
   helper that takes and forgets is rejected.
9. **Failed handles:** a failed spawn is not exempt, so the checker never needs to know whether the OS
   call succeeded.
10. **Modes:** `--no-verify`, `--trust-callers` and `--foreign-checks off` cannot turn this rule off.

The rule guarantees exactly-once termination or transfer on normal control flow. It does not prove eventual
cleanup across infinite blocking or forced aborts. The language has no user `break`/`continue`, and this
slice does not add them.

### 3.4 `par` and contracts

- `par` blocks reject `proc`: a branch that reaches it through a function is `effect/parallel_effect`.
- A `par for` worker may reach `proc` through ordinary Pruv functions ([SPEC R-6i-1](../SPEC.md)).
  A Process can be neither worker scratch nor an argument shared by workers.
- Existing owned-argument and catalog-leaf limits are not relaxed.
- Define a separate `PROC_OBSERVERS` list. Calling spawn/read/write/wait/kill or the allocating
  `proc_bytes` in a contract is `type/foreign_contract`.
- Observer stream/index requires apply to the domain checks of both code and contracts.

### 3.5 Drop

`ProcessArgs` auto-drops at normal scope end. `Process` never ends normally through auto-drop. The
generated runtime has a defensive `Drop` (best-effort kill and reap) for unwinding and internal bugs, but it
does not satisfy the must-consume rule. `File`, `String`, `Vec` and `HashMap` drop policies are unchanged.

## 4. Verification encoding

1. **Process value.** A symbolic record with the public state only:

   ```text
   error: Int
   stdin_open: Bool
   stdout_eof: Bool
   stderr_eof: Bool
   stdout_buf: (length: Int, bytes: Array Int Int)
   stderr_buf: (length: Int, bytes: Array Int Int)
   ```

   `proc_ok` is `error == 0`. The child, PID, descriptors, queues and reader timing are not modeled.

2. **Well-formedness.**
   - `0 <= error <= 6`.
   - Each buffer length is in `0..M`; bytes at valid indexes are in `0..255`.
   - `stdin_open ==> error == 0`.
   - `error != 0` implies stdin closed, both buffers empty, both EOFs false.

   EOF true and an empty buffer are not made globally equivalent: `read_all` can return EOF true with a
   non-empty final buffer.

3. **ProcessArgs value.** Only `argc: Int` with `0 <= argc <= M`. new and push change it exactly. Argument
   contents and their mapping to the OS argv are trusted runtime meaning, checked by runtime gates, not
   proved.

4. **Effect calls.** Same order as `File`: catalog requires → fresh result → well-formedness → ensures. Two
   identical spawns, successive read contents and exit codes are independent external results; they are
   never memoized or treated as equal because their inputs are equal.

5. **Preservation.** A successful write or close preserves both output snapshots. A successful single-stream
   read preserves the other stream's snapshot. Encode this as equal length and equal byte map. Write the
   success/failure cases exactly as the §2 transitions; do not drop preservation facts because the result
   is fresh.

6. **Observers and copies.** Observers are field reads or array selects. `proc_bytes` is a new array with
   the snapshot's length and byte map; at runtime its memory is independent.

7. **Terminal results.** Use the existing `Result<i64>` encoding.
   - With an entry error, `result == Err(proc_error(p))`.
   - On `is_ok(result)` the payload is the i64 exit status.
   - On Err, `1 <= err_val(result) && err_val(result) <= 6`.
   - `Ok(0)` is never assumed. A successful kill is not tied to any exit number.

8. **Entry, return, havoc.** Function parameters, user function returns, loop havoc, counterexample output
   and type recovery handle Process and ProcessArgs. After havoc only well-formedness and proven invariants
   remain; earlier `ok`, sizes and EOFs are not kept.

9. **Domains.** Register `proc_byte` for contract-domain checks like the File byte observer. A postcondition
   cannot become true through `proc_size`/`proc_eof` with an unchecked stream or `proc_byte` with an
   unchecked index.

10. **Ownership and termination.** Must-consume is static and is not re-encoded in SMT. No axioms about
    child termination, EOF arrival, wall-clock time or total memory.

11. **Inference.** `--infer` does not guess OS-state invariants or termination measures for Process. Add
    only the branches needed so the new types are not treated as scalars or collection elements.

## 5. Rust source backend

### 5.1 Representation

```rust
struct pruv_ProcessArgs {
    args: Vec<String>,
}

struct pruv_Process {
    child: Option<std::process::Child>,
    stdin: Option<std::process::ChildStdin>,
    // stdout/stderr collector state and join handles
    // public state, changed only by explicit operations
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: Vec<u8>,
    stderr_buf: Vec<u8>,
}
```

The queue struct is an implementation detail, but public state and worker state must be separate.

### 5.2 Spawn

1. `Command::new(program).args(...)`. No shell, no command strings, no splitting on spaces.
2. `current_dir` only when cwd is non-empty.
3. stdin, stdout and stderr are all piped.
4. Check NUL in program/arguments/cwd and an empty program before spawning.
5. On Windows, `.bat`/`.cmd` are refused as targets, including when a bare name would resolve to one.
   Refusal is error 1.
6. Windows quoting of `proc_run` uses `Command`'s standard argument passing. No `raw_arg`, no hand-made shell quoting.
   argv identity for non-standard command-line parsers is not promised.
7. If collector setup fails after spawn, clean up the child and return a failed handle with error 2.

### 5.3 Draining both outputs

One internal reader thread each for stdout and stderr, sending chunks, EOF and read errors to an internal
queue.

- The queues drain ahead of the consumer so one full pipe never blocks the other stream.
- A public read takes at most `max` bytes from the chosen queue and keeps the rest for the next read.
- `read_all` collects the rest of both queues until EOF.
- Order within a stream is kept; no order across streams is synthesized.
- A read error before EOF is error 3. A reader thread panic is a read failure, never success.
- EOF and errors become public at explicit effect calls, not at observer calls.

Internal errors are published in a fixed order: the already recorded error → the current operation's error
→ the stdout collector's error → the stderr collector's error. Arrival time is not part of the contract.

### 5.4 Writing and cleanup

- Writes use `write_all`: success means everything was delivered; failure may mean a partial write.
- A broken pipe must not abort the Pruv process; it is error 4.
- close really releases the stdin endpoint. A second close on the same handle is a requires violation.
- wait closes stdin, keeps draining both outputs, waits, and joins the collectors.
- kill targets the direct child only, then waits to reap it, handling the already-exited race.
- Neither terminal operation returns the public buffers; copy them first with `proc_bytes`.
- Update operations consume the old value and return the new one. The defensive `Drop` (best-effort kill
  and reap) is never a reason to skip must-consume.

### 5.5 Runtime contract checks

Follows the existing `--foreign-checks requires|all|off`.

- An enabled requires violation uses the existing `pruv: foreign requires violated:` prefix and exit 101.
- Under `--no-verify`, the default foreign requires checks still catch writes to closed stdin, bad streams
  and bad max/index.
- With checks off, a bad index or handle still cannot cause UB; the existing representation defenses stay.
- OS failures never use this panic path.

## 6. LLVM backend

### 6.1 Same Rust shim as File

1. LLVM holds Process and ProcessArgs as opaque pointers.
2. The generated Rust bindings' G6 shim contains **the same runtime/helper code** as §5.
3. Catalog adapters evaluate arguments once, in order.
4. A take adapter unboxes its owned box exactly once.
5. Process updates return a new owned box. wait and kill do not create a new box.
6. A moved LLVM slot becomes null so scope cleanup does not consume it again.
7. ProcessArgs uses the normal drop adapter.
8. The Process drop adapter is defensive only; a live Process drop in a normal program is rejected by §3.
9. Observers that appear only in contracts are still collected for the shim.

### 6.2 Adapter ABI (shim-internal, not host ABI)

| Kind | Shape |
|---|---|
| spawn | program `(ptr,len)`, args handle, cwd `(ptr,len)` → Process pointer |
| update | Process pointer plus scalar/slice arguments → Process pointer |
| observer | borrowed pointer plus scalars → `i64`; bool is 0/1 |
| wait, kill | Process pointer, `tag_out: ptr`, `value_out: ptr` → void |
| bytes snapshot | borrowed Process pointer, stream → borrowed `(data,len)` view through out parameters |

Terminal shim tags are fixed: `1 = Ok`, `0 = Err`. LLVM assembles the existing internal Result from them.
Host Result returns keep the existing target ABI lowering.

`proc_bytes` copies the borrowed view at once with the existing `pruv_copy_v2(..., size=1, align=1)`; the
handle is not updated or consumed in between. Rust-allocated buffers are never passed to C `free`. Copying a
whole buffer never calls the shim once per byte.

### 6.3 `runtime.c`

**No new functions in `runtime.c`.** Only the existing v2 byte copy, allocation, free and representation
checks are used. No `posix_spawn`, `CreateProcess` or C pipe/wait code. Platform I/O for both backends lives
in the shared Rust runtime. The C runtime ABI and allocator markers do not change. A standalone process
runtime without the Rust shim is later work and needs its own C runtime design.

### 6.4 Build limits

- Run with `--backend llvm --rust-bindings PATH` and a Rust host build.
- Native `--emit exe|obj` for programs that need the shim keeps `codegen/foreign_target`.
- A program that only declares `! proc` without using Process or the catalog does not get the shim limit.
- The `io` host stdout flush policy does not change.

## 7. Diagnostics and compatibility

### 7.1 New diagnostic

| Stage / code | Condition | Hint |
|---|---|---|
| `type/proc_unconsumed` | a Process duty is left at scope end, return, overwrite or a discarded temporary | consume it with `proc_wait(move p)` or `proc_kill(move p)`, or return / transfer ownership |

Location is where the duty is lost: the return for return, the assignment for overwrite, the expression for
a temporary, and the binding's declaration for normal scope end. The message names the binding or says it is
a temporary Process.

### 7.2 Reused diagnostics

| Condition | Diagnostic |
|---|---|
| missing `proc` or `alloc` | `effect/missing_effect` |
| unknown effect | existing parse diagnostic, longer hint list |
| double wait/kill, use after move | `type/foreign_move` |
| consuming a borrowed Process | `type/foreign_borrow` |
| loop does not restore an outer owner | `type/foreign_loop_move` |
| bad placement of an owned type | `type/foreign_owned_type` |
| handle in a host entry | `type/entry_signature` (`pub fn`), `type/foreign_export` (`fn main`) |
| trusted declaration bypassing signatures | `type/foreign_signature` |
| effect operation in a contract | `type/foreign_contract` |
| `proc` on a `par` block path | `effect/parallel_effect` |
| unproved catalog requires | `verify/call_requires` |
| contract observer domain not met | existing `verify/contract_domain` |
| staging guard for unimplemented batches | `codegen/unsupported_type` |
| native output without the shim | `codegen/foreign_target` |

`proc_unconsumed` had no matches in the repository when this was designed; A0 re-runs the search once.
Runtime error values 1–6 are read only inside `proc_error` and proc terminal Results, so they do not clash
with compiler diagnostics or OS exit codes.

### 7.3 Compatibility

- Programs that do not use Process keep their ownership and drop meaning.
- Programs that do not use the new features generate identical Rust, LLVM and bindings.
- The unknown-effect hint change is an intended diagnostic change.
- An existing user struct named `Process` keeps its meaning.
- `File` is not redesigned.

## 8. Batches and gates

Each batch finishes the Python implementation and the Rust port together. New frontend, proof and runtime
rows must agree between the compilers. Generated text must be byte-identical for the same target and
options. Asynchronous chunk boundaries and cross-stream order are not compared; each stream's reassembled
bytes are. During a batch only that batch's tests run; the full suite and row comparison follow the
repository commit procedure.

### A0. Effect, types, must-consume

Files: `pruvc/vparser.py`, `pruvc/vast.py`, `pruvc/typeinfo.py`, `pruvc/check.py`, `pruvc/foreign.py`,
`pruvc/pruvc.py`, `C/parser.rs`, `C/typeinfo.rs`, `C/gtype.rs`, `C/check.rs`, `C/foreign.rs`,
`D/driver.rs`, `tests/run_all.py`, `tests/run_all_rows.txt`, new `tests/g10_proc/frontend/*.pruv`, new
`tests/must_reject/g10p_*.pruv` with `.json`, this document.

Work: effect, types, catalog signatures and effect registration; Process must-consume and the `par` effect;
a staging guard for unimplemented parts; the diagnostic name clash search.

Gates:

1. Moves, borrows, helper returns and the argument builder type-check.
2. Each of these is rejected with its diagnostic: double termination, use after move, consuming a borrow;
   consumed in one branch only, missing on an early return, a forgotten take parameter; overwriting a live
   owner, discarding a borrowed temporary, discarding an update result; a loop local left unconsumed, an
   outer owner not restored; placement in Result/struct/collection, host entry exposure; a missing `proc`
   effect, an indirect `par` effect.
3. Consumed in both branches, `p = update(move p)` and `return move p` are allowed.
4. Existing File auto-drop cases are still allowed.
5. Programs using Process stop at the staging guard in every mode. A function with only `! proc` is not
   guarded.
6. Frontend diagnostics (stage/code/location) and output agree between the compilers.

The A0 catalog contract placeholders can never run past the staging guard or be reported as proved.

### A1. Verification

Files: `pruvc/foreign.py`, `pruvc/verify.py`, `pruvc/pruvc.py`, `C/foreign.rs`, `P/symbolic.rs`,
`P/obligation.rs`, `D/driver.rs`, `tests/run_all.py`, `tests/run_all_rows.txt`, new
`tests/g10_proc/proof/*.pruv`, new `tests/must_reject/g10p_v_*.pruv` with `.json`.

Work: the §4 encoding and the full catalog contracts; observer domains, call-entry snapshots, havoc and
counterexamples; move the guard to the codegen entry, after verification.

Gates:

1. stdin write, close, read-all and termination after a confirmed spawn verify.
2. Paths that wait or kill a failed handle verify.
3. write/read without a confirmed spawn, write after close, bad stream/max/index are rejected.
4. Preservation of the other buffer on a single-stream read, and the exact copy relation of `proc_bytes`,
   verify.
5. `read_all` with EOF true and a non-empty buffer is consistent.
6. Claims that use an earlier `ok`, size or EOF after loop havoc without an invariant are rejected.
7. Claims that two identical spawns give equal results, claims about arbitrary output content, and
   unconditional exit code 0 are rejected.
8. Wrong observer domains in contracts are rejected.
9. A finite read-budget helper verifies. A loop claiming to decrease by EOF alone does not pass.
10. New obligations, conclusions and diagnostics agree between py and rs.

### A2. Rust runtime and source generation

Files: `pruvc/codegen.py`, `pruvc/foreign_codegen.py`, `pruvc/foreign.py`, `C/codegen.rs`,
`C/foreign_codegen.rs`, `C/foreign.rs`, `pruvc/pruvc.py`, `D/driver.rs`, `tests/run_all.py`,
`tests/run_all_rows.txt`, new `tests/g10_proc/child.rs`, new `tests/runtime/g10p_r*.pruv`, `.rs`, `.json`.

Work: the §5 runtime and helpers, snapshot copy; remove the Rust backend guard (the LLVM guard stays). The
fixture child executable is prepared in the test work directory; no real engine, account or Git install is
needed.

Gates:

1. Argument order, empty arguments, spaces, quotes, backslashes and Unicode arrive exactly.
2. Inherited and explicit cwd work, and the parent's cwd is unchanged.
3. A missing program, a bad cwd, NUL and initial setup failure are error values.
4. stdin echo with explicit EOF, empty writes, and partial write / broken pipe errors.
5. stdout and stderr reassembled across chunk boundaries equal the fixture's bytes.
6. A run finishes when stderr exceeds the pipe capacity and the parent reads stdout first.
7. A child that writes a lot to both outputs before reading stdin does not hang on pipe backpressure.
8. `read_all` does not repeat chunks already delivered.
9. Exit 0, a non-zero exit, killing a running child and killing an exited child are told apart.
10. Termination after a failed handle or an I/O failure cleans up endpoints, workers and the direct child.
11. Runtime requires violations exit 101 and are distinct from OS failures.
12. Generated Rust is identical between py and rs.

read, wait and kill errors and post-spawn setup failures that the OS cannot produce reliably are tested
through a fixture-only fault path. No fault option is exposed in the user API.

### A3. LLVM shim, Windows, user spec

Files: `pruvc/llvmgen.py`, `pruvc/foreign_shim.py`, `C/llvmgen.rs`, `C/foreign_shim.rs`, `D/driver.rs`,
`tests/run_all.py`, `tests/run_all_rows.txt`, `tests/runtime/g10p_r*.pruv`, `.rs`, `.json`,
`tests/g10_proc/child.rs`, new `tests/g10_proc/windows.py`, `SPEC.md`, this document. `pruvc/runtime.c`
does not change.

Work: Process and ProcessArgs adapters, the Result out-parameter adapter, borrowed bytes view plus v2 copy;
remove the LLVM guard; at most one page of proc user rules in `SPEC.md`.

Gates:

1. The A2 runtime cases pass on LLVM too.
2. `Result` Ok/Err and payloads are never swapped.
3. G6 live boxes are 0 after updates, branches, helper returns, wait and kill.
4. A `proc_bytes` copy stays valid after the handle is updated or consumed.
5. Observers that appear only in contracts are linked.
6. Generated IR and bindings are identical between py and rs.
7. The native output limit is `foreign_target` and does not conflict with the existing File limit.
8. On Windows, the real fixture checks argument quoting, Unicode, cwd, stdin EOF, both outputs, exit codes
   and kill.
9. Windows batch files, direct or found by search, are refused and never run through a shell.
10. The negative mapping of Unix signal exits is checked for real.

Coverage: gate 1, all g10p runtime cases on LLVM with both compilers; gates 2 and 10, `g10p_r10`
(Unix signal exits are negative); gate 3, the G6 drop balance check; gate 4, `g10p_r21_copy_contract`; gate 5,
the same case, whose `proc_stdin_open` and `proc_eof` appear only in a contract and are defined in the
bindings; gate 6, `diff_compilers.py --backend llvm`; gate 7, `foreign_target`; gates 8 and 9, `tests/g10_proc/windows.py`
on Windows. Windows drops trailing dots and spaces, so the batch check trims `x.bat.` and `x.bat ` first.

### Q. Quality

Problems:

1. A `--version`-style run: exact argv and cwd, stdin close, both outputs kept, the exit Result handled.
2. Line streaming: lines longer than a chunk, empty lines, a last line without LF, concurrent stderr, a
   finite budget and a kill on budget exhaustion. Byte-based line assembly; no UTF-8 conversion assumed.

Gates:

1. Both reference solutions pass on all four py/rs × rust/llvm combinations.
2. Both problems are solvable from `SPEC.md` alone.
3. 16 explicit wrong mutants: missing consume, overwrite, branch, temporary, unchecked I/O, write after
   close, range errors, EOF misreading, read-all duplication, line boundary errors.
4. Static and contract mutants are caught at compile time; wrong handling of external output is caught by
   the fixture oracle. The two are reported separately; no claim that all external behavior is proved.
5. Four compiler faults are caught by named tests: removing must-consume, removing a catalog requires, a
   wrong snapshot preservation, an inverted Result tag.
6. One fixed workload moves 1 MiB total over both outputs in 4 KiB chunks with zero loss and duplication,
   and reports time and memory against hand-written Rust.
7. No performance target is declared without evidence. Per-byte shim cost and bulk copy cost are recorded
   separately.
8. Results and limits are recorded. Existing File measurements are not replaced by proc measurements.

Measured: 1 MiB with exact totals on both sides; bulk copy 0.98-1.01x and per byte 1.14-1.86x hand Rust.

## 8b. Environment

Signature: `proc_spawn_env(program: str, args: ProcessArgs, cwd: str, env_names: ProcessArgs, env_values: ProcessArgs) -> Process ! proc, alloc`.
All parameters are borrowed; the returned handle carries the same must-consume duty as `proc_spawn`.

- **Order:** the child inherits the parent environment first; then the pairs `(env_names[i], env_values[i])` are set in
  list order. A new name is added; a name the parent already has is overridden. The parent's own environment never changes.
- **Repeated name:** the last pair wins.
- **No removal:** a pair always sets. An empty value is a set, empty variable (`NAME=`), not a removal. Removing or
  clearing variables is later work (§9).
- **Error 1 (bad input):** the counts of names and values differ; a name is empty; a name contains `=` or NUL; a value
  contains NUL. The result is a failed Process with `proc_error == 1`, exactly like an invalid `proc_spawn` input. The
  handle is still owned and must be consumed with `proc_wait` or `proc_kill` (`proc_wait` returns `Err(1)`). Program,
  argument and cwd errors are checked as in `proc_spawn`; an OS refusal is error 2.
- **Windows:** variable names are case-insensitive there; Rust `std::process::Command` handles that, the runtime adds
  no handling of its own.
- **PATH:** if the pairs set `PATH`, a bare program name is looked up the way Rust `std::process::Command` does it (on
  Unix the new `PATH`; on Windows the platform rules). An explicit path is used as is.
- **Verification:** the same contract as `proc_spawn` (§2.3): no requires; on success `ok(result) && open(result)`; on
  failure `!ok(result) && !open(result)`, error 1 or 2, buffers empty, EOFs false. Nothing is proved about the child's
  environment.
- **Lowering:** Rust and LLVM share one runtime function `pruv_proc_spawn_in`, used by both `proc_spawn` (no pairs) and
  `proc_spawn_env`; the Rust backend emits `pruv_proc_spawn_env`, the LLVM shim `pruv_g6_proc_spawn_env`.

Tests:

| Test | What it checks |
|---|---|
| `tests/runtime/g10p_r22_env` | inherited, new, overridden, repeated, empty and Unicode / quoted values, zero pairs, PATH lookup (Unix), error 1 for each invalid case with the failed handle consumed, parent environment unchanged; fixture child mode `env` |
| `tests/g10_proc/proof/spawn_env.pruv` | a root that verifies completely: failed-handle branch and a write / close / read-all / wait session |
| `tests/must_reject/g10p_env_unconsumed` | `type` / `proc_unconsumed`: a `proc_spawn_env` handle leaked on an early return |
| `tests/must_reject/g10p_v_env_unchecked` | `verify` / `call_requires`: `proc_write_str` on a `proc_spawn_env` result without `proc_ok` |
| fault `f5_env_ignored` | the runtime ignores the pairs; caught by `g10p_r22_env` |
| fault `f6_env_validation` | the `=` rule of names is dropped; caught by `g10p_r22_env` |

## 8c. Bounded capture

See SPEC §6l, R-6l-7. The blocking `proc_run` operation owns the direct child until reap. It
borrows `Vec<String>` arguments and two `ProcessArgs` environment lists. It has no public
Process state and never enters a Loop. All spawn paths share argument and environment checks
and set CREATE_NO_WINDOW on Windows, or DETACHED_PROCESS when `no_console` is true. The caller drains both streams through EOF or the
shared deadline, including output from inherited writers. Each stream has a separate decoded
UTF-8 byte allowance. Invalid sequences use U+FFFD (three bytes). Only stdout is retained.
As in Node's UTF-8 StringDecoder, defer up to three bytes of an incomplete sequence, including
structurally incomplete sequences starting with C0 through F7. Resolve these bytes on EOF,
but omit them if the deadline destroys the pipe before EOF.

Watch direct exit alongside output. Unix poll includes a macOS kqueue with EVFILT_PROC or
a Linux pidfd. Without pidfd, a blocking waitid helper notifies poll through a local socket.
Windows waits for overlapped pipe reads and the process handle. Pending reads are cancelled
and completed before returning. No pipe reader threads are needed. Delaying reap preserves
the Unix group number. Both deadline and overflow trigger group or Job cleanup. A deadline
with a previously observed successful exit returns the decoded stdout prefix. An observed
unsuccessful exit gives 9 and an unobserved exit gives 7. Overflow always fails, even after
successful direct exit. Unlike execFile's callback, the Result exposes no output on error.
Stdin is either the null device or an open pipe. The LLVM adapter borrows the native vector headers
and copies a successful string to the runtime allocator. The proof assumes only a well-formed
result and the documented error range. See `tests/runtime/g10p_run` and `tests/napi`.

Detached processes and pid operations follow SPEC §6l R-6l-8. Ordinary spawns retain
the direct-child semantics above. The checked Node boundary in R-7-10 transfers an
owned Process to a JS handle with explicit close or wait. Use `--napi-sync NAME` for immediate
lookup, signal or detached launch. Keep waits off the JS thread. Detached launch uses null
stdio and no output collectors. Each handle wait can run independently on the libuv pool.
`proc_signal_raw` preserves permission denial separately from absence and other errors.
`proc_start_marker` reads just stat field 22 on Linux for same-boot comparisons.
The Linux helpers read stat and boot_id into stack buffers, rejecting inputs longer than
2,048 and 37 bytes respectively. A short read does not establish EOF. Locate the last closing
parenthesis before interpreting field 22 so arbitrary command-name bytes are harmless. See `tests/runtime/g10p_tree`.

## 9. Later work

- Deadlines and cancellation on ordinary Process operations. Loops have bounded
  process waits and writes (G10_ASYNC_SPEC §8b). See [Live stdout](#live-stdout)
  for cancellable reads from long-running children.
- Expressing an external event loop beyond a finite budget.
- Explicit memory limits, backpressure or spooling for output queues.
- Tracking Unix descendants that leave the group established by R-6l-7 or R-6l-8.
- Environment variable changes and explicit execution environments.
- PTYs, user signals, pipes between children.
- An incremental UTF-8 decoder and verified line / JSONL stream libraries.
- General string collections and richer error types.
- A C process runtime for LLVM without the Rust shim.
- Verifying real application protocols, run lifetimes and output volumes.

## Bounded byte capture

R-6l-11 and R-6l-12 use the Rust backend with `--rust-extern pruv_fs=PATH`.
The trusted type may have any local name bound to `"::pruv_fs::Cancel"`.

```pruv
proc_exec(program: str, args: Vec<ref [u8]>, cwd: str,
          env_names: ProcessArgs, env_values: ProcessArgs, inherit_env: bool,
          stdin: Vec<ref [u8]>, stdin_sep: i64,
          inout out: [u8], out_cap: i64, inout err: [u8], err_cap: i64,
          err_tail: bool, timeout_ms: i64, grace_ms: i64, kill_after_ms: i64,
          flag: Cancel) -> ExecStatus ! proc, alloc
```

Pass local byte view lists. Empty stdin closes immediately. A separator of -1
concatenates pieces, 0 through 255 adds one byte after each piece, including
the last. Input and both output streams progress together. A broken stdin
pipe ends writing normally. Unix arguments preserve bytes. Windows requires
UTF-8 and uses CREATE_NO_WINDOW. No shell is involved. Empty cwd inherits the
current directory. When inheritance is disabled, the environment contains
only the supplied name/value pairs. Otherwise pairs override inherited values.

Each cap must be nonnegative and fit with the initial buffer length in 2^40.
The buffers must be exclusive. The function preserves their prefixes and
appends up to out_cap bytes directly into out. The first excess byte sets
overflow. Stderr is drained independently. Keep its first err_cap bytes or,
with err_tail, its last err_cap bytes. The verifier knows that out grows by
exactly out_len, that 0 <= out_len <= out_cap and that err grows by at most
err_cap. The consumer can reserve capacity before calling.

The deadline runs from spawn for 1 through 2^40 ms. After leader exit, close
stdin and wait for output EOF up to grace_ms within that deadline. Use 2000 ms
for Git hooks.

A grace_ms of 0 ends the call with the leader: nothing waits for descendants,
and what the leader wrote is still read, within the deadline and the caps. On
Windows the Job is terminated when the leader's exit is observed and both pipes
are read to EOF, so no descendant runs on after that. Unix reads until the pipes
have nothing ready. proc_exec_tail kills the group first. proc_exec leaves the
descendants running, as on any normal return. On Unix, a writer that survives
(a proc_exec descendant, or one that left the group) and never lets the pipes
empty is read until out_cap or the deadline, which then applies as usual. Use 0
when the output of a command ends with its shell.

Cancel, timeout or overflow closes the pipes and requests TERM
for the Unix group, escalating to KILL if the leader remains after kill_after_ms.
Windows terminates the Job immediately. Both intervals permit 0 through 2^40 ms.
An already cancelled flag skips spawn. The call reaps the leader before returning.

ExecStatus contains bool fields spawned, exited, timed_out, cancelled and
overflow, and i64 fields error, code, out_len, err_total and out_total. A normal nonzero
exit retains its code. err_total counts observed stderr bytes before truncation.
Error 0 indicates no runtime failure, 1 invalid input, 2 spawn, 3 read or wake,
4 write, 5 exit observation or reap, 6 failure to terminate. Check the reason
flags independently of error. See [Node integration](../tests/napi/lanes.cjs).

A program that builds an ExecStatus literal must list out_total, which v0.1.0
did not have. For proc_exec, out_total equals out_len, including on overflow. R-6l-12 adds
the following operation with the same environment, timing ranges, error codes
and cancellation handle.

```pruv
proc_exec_tail(program: str, args: Vec<ref [u8]>, raw_args: bool, cwd: str,
               env_names: ProcessArgs, env_values: ProcessArgs, inherit_env: bool,
               inout out: [u8], out_cap: i64, out_tail: i64,
               inout err: [u8], err_cap: i64,
               timeout_ms: i64, grace_ms: i64, kill_after_ms: i64,
               flag: Cancel) -> ExecStatus ! proc, alloc
```

Stdin is null. Unix ignores raw_args. On Windows, true passes each UTF-8
argument verbatim with one space between arguments. The caller supplies any
quotes needed by the target, including the outer quotes for cmd.exe /d /s /c.
Raw arguments are not escaped: untrusted text placed in one can add arguments
or, with cmd.exe, run other commands. The caller must reject or escape it.
NUL bytes and invalid Windows UTF-8 give error 1.

All three capacities must be nonnegative. Prove that len(out) + out_cap +
out_tail and len(err) + err_cap are each at most 2^40. Both exclusive buffers
retain their original prefixes. Append the first out_cap stdout bytes, then
the last out_tail bytes of the remaining stdout, in order. Append only the last
err_cap stderr bytes. Capture continues after overflow. The verifier knows
that error is in 0..=6, out grows by out_len = min(out_total, out_cap + out_tail)
with out_len nonnegative, and err grows by 0 through err_cap bytes. These
bounds also hold on failure. Counts cover bytes actually read and start at
zero even when spawn is skipped. The number dropped from stdout is out_total
minus out_len. A positive difference sets overflow.

After leader exit, drain inherited pipes until EOF or the earlier of the
deadline and grace_ms after exit (a grace_ms of 0 as described for
proc_exec). On cancellation or timeout Unix sends TERM
to the group and drains both pipes for up to kill_after_ms. Cancellation
during timeout cleanup sets both flags. Every Unix path after spawn sends
KILL to the group before reaping the leader, including normal return. A failed
KILL after observed exit is ignored. Windows terminates the Job immediately
on cancellation or timeout.

## Live stdout

R-6l-13 supplies `LiveProcess`, an opaque R-6d-12 resource with `drop ! proc`.
For reads, pass `--rust-extern pruv_fs=PATH` and borrow a trusted Rust
handle for `::pruv_fs::Cancel`.

```pruv
proc_live_spawn(program: str, args: Vec<ref [u8]>, raw_args: bool, cwd: str,
                env_names: ProcessArgs, env_values: ProcessArgs, inherit_env: bool,
                keep_stdin_open: bool, stderr_cap: i64, inout err: i64)
                -> Option<LiveProcess> ! proc, alloc
  requires 0 <= stderr_cap && stderr_cap <= 1048576
proc_live_pid(p: LiveProcess) -> i64 ! proc
  ensures 0 <= result && result <= 4294967295
proc_live_read(inout p: LiveProcess, inout buf: [u8], start: i64, flag: Cancel) -> i64 ! proc
  requires 0 <= start && start <= len(buf)
  ensures len(buf) == len(old(buf))
  ensures -4 <= result && start + result <= len(buf)
  ensures forall k in 0..start: buf[k] == old(buf)[k]
proc_live_write(inout p: LiveProcess, data: [u8], start: i64) -> i64 ! proc
  requires 0 <= start && start <= len(data)
  ensures -2 <= result && start + result <= len(data)
proc_live_close_stdin(inout p: LiveProcess) -> () ! proc
proc_live_end(take p: LiveProcess, kill_after_ms: i64, inout tail: [u8])
                -> Result<i64> ! proc, alloc
  requires 0 <= kill_after_ms && kill_after_ms <= 1099511627776
  requires len(tail) <= 1099510579200
  ensures len(old(tail)) <= len(tail) && len(tail) <= len(old(tail)) + 1048576
  ensures forall k in 0..len(old(tail)): tail[k] == old(tail)[k]
```

Arguments and environment follow the rules of proc_exec_tail. The child leads
its own session and process group, or runs in its own Job on Windows (SPEC R-6l-14).
Stdout is a pipe. Stdin is a pipe when keep_stdin_open is true and null
otherwise. Stderr is a pipe when stderr_cap is above 0 and null otherwise. Some
means success (err 0). None means invalid input (1), a program that was not
found (3) or any other spawn failure (2), as SPEC R-6l-13 defines them.

The difference between 2 and 3 is decided after the start has failed, by looking
at the file system, because Unix reports a missing program, a missing working
directory and a missing `#!` interpreter with the same error. On Unix a program
containing `/` is that path, taken from the working directory when relative. A
bare name is looked for in each entry of the PATH that the start searches: the
child's when env_names sets PATH or inherit_env is false (`/bin:/usr/bin` when
it then has none), else the parent's. Windows looks for a bare name in the
child's PATH, the folder of the running executable, the system folder, the
Windows folder and the parent's PATH, adding `.exe` to a name without a suffix;
a `.cmd` or `.bat` file is therefore not found under its name without the suffix.
A Windows path is taken from the parent's current directory when relative, and
`.exe` is tried first.

### Leader pid

`proc_live_pid` borrows the handle and returns the process id of the leader. The
number is the one stored at the start, so it stays the same until end, also after
the leader has exited. Until then it names the leader: Unix keeps the number of a
process that is not reaped, and Windows keeps that of a process with an open
handle. This does not hold if other code of the host process reaps the leader.
After end or drop the number may be given to another process.

To recognise the process later, record `proc_start_id` of the number right after
the start. A leader may already have exited by then:

| OS | `proc_start_id` of an exited leader before end |
|---|---|
| Linux | `Ok`, the identifier it had while running |
| macOS | `Err(1)` |
| Windows | `Err(1)` |

`Err(1)` leaves the identity unknown; it does not say that the group or Job has
no members left.

Read waits on stdout and the cancellation descriptor, then reads directly into
the suffix once. Windows starts one overlapped read into the suffix and waits for
it or the cancellation event. A cancelled read has ended before the call returns.
A `--napi-loop` entry (SPEC R-7-9l) on Windows waits on the event loop instead: libuv
reads into the suffix once there is data. On Linux and macOS the event loop watches the
same descriptors and keeps its watches from one read of a process to the next, on
duplicates of stdout, the cancellation descriptor and the leader's (up to three more
descriptors per process read this way). It closes them on a turn after the process is
ended or dropped, or when the environment is torn down.
If it had already received bytes, the call returns them instead of -1. At EOF
the reader waits for the leader without reaping it. Further reads return 0
once both conditions hold.

A descendant may keep stdout open after the leader exits, so EOF alone does not
tell that the command ended. Read watches the leader as well. When the leader
has exited, stdout is still open and nothing is ready, read returns -3, once for
a process. What the leader wrote or closed before exiting is read first, and a
descendant that writes without a pause delays -3 until it pauses. A caller that
wants the command to end with its leader calls End, which on Unix gives the group
TERM and the grace described under End, then KILL, and on Windows ends the Job. A caller that wants the descendant's output reads again. Cancellation returns -1 even if already set, and
leaves the handle available for another call. A read or wait failure returns -2.

With start == len(buf) there is no room for output: read takes nothing from
stdout and waits for the other results only. -1, -4 and -3 are as above, except
that -3 means that the leader has exited and stdout has not been read to its end.
0 means that stdout was read to its end and the leader exited. A caller that
holds back stdout uses this to wait until stdin takes bytes again.

### Stdin

Write never waits for the child. It returns how many bytes of data[start..] it
took, 0 when stdin is full, -1 when stdin is not open (not requested, closed by
the caller, or closed by the child) and -2 on any other failure. After -1 or -2
stdin stays closed, so that no later bytes follow a gap. A child that has
closed stdin, or exited, never ends the host with SIGPIPE.

A short write (fewer bytes than given, including 0) is followed by one -4 from a
read when stdin may take more. Only a read that would otherwise wait returns -4,
so a child that writes without a pause delays it: a caller with bytes left tries
the write again after every read, not only after -4. A write of 0 bytes right
after -4 is possible; wait with read again.

Close stdin after the last write. The child reads end of file after all bytes
that were taken. Calling it twice, or without a stdin pipe, does nothing.

On Unix a write moves bytes into the pipe. Windows has no wait for room in a
pipe, so the handle copies up to 65536 bytes into a buffer of its own and writes
them with one overlapped operation; write returns 0 while one is in flight. That
operation does not belong to the calling thread. The buffer is allocated by
spawn. Taken bytes that are still in flight are lost when the process ends, and
close_stdin closes the pipe only when a later read finds them delivered, so
keep reading until 0.

### Stderr tail

With stderr_cap above 0 the handle reads stderr on a thread of its own with a
small stack, so the child never waits on stderr, whether or not the caller is
reading. It keeps the last stderr_cap bytes. End appends them to tail after the
group is dead: these are the last bytes that were in the pipe when the group was
dead, plus at most 1 MiB from a writer outside the group, so a descendant
that holds stderr cannot delay end. Drop discards them.

### End

End sends TERM to the group, whether or not the leader has exited, also after a
read has seen the exit, and then closes stdin. So TERM is pending in the child
before it can read the end of file. A child with one thread runs a signal handler
before that read returns; a child with an event loop or several threads may
still act on the end of file before its TERM handler has run. A
write never blocks on Unix, so nothing is waiting to be written when stdin
closes: bytes that write took are in the pipe and the child can still read them
before the end of file, and the rest of a short write stays with the caller. A
host does not need close_stdin before End. It discards output while it waits until no member of the
group runs any more, or until kill_after_ms passes, then sends KILL to the group
before reaping. On Linux 6.9 or later the leader may be reaped first, and the
group is then asked and killed through the leader's pidfd, which never reaches
a later group with the same number; a group with no process left is not listed.
The wait is on exit events: the leader's first, then one member
at a time, listing the group again until no running member is found, so members
started during the grace are seen too. A group with nothing but its leader adds
no wait. A member that ignores TERM makes End take kill_after_ms, whether or not
it holds stdout. A process that had already left the group gets no signal and
does not delay End. kill_after_ms 0 waits for nothing: KILL at once, with no
TERM. Where the group cannot be listed or a member cannot be watched (for example
Linux without pidfd), End waits out kill_after_ms. A caller that wants an
immediate end passes 0. Drop skips TERM and grace. End returns Ok(exit code or
negative signal), Err(5) on wait failure or Err(6) on kill failure. End and drop
may block until the leader exits when the system refuses both KILLs. With
kill_after_ms 0, KILL comes first and stdin closes after it.

Windows has no TERM and no grace: End terminates the Job at once, and a leader
stopped this way returns Ok(1). A leader that has already set its exit status
returns that status: it has the status a while before it has ended, and ending
the Job in between would replace it, so such a leader is waited for first (at
most 5000 ms). End then waits until no process of the Job is
left, so the folder a member had as its current one can be removed when End
returns. The wait is on the process handles of the members, not on the leader
alone and not by polling, lasts at most 5000 ms and does not depend on
kill_after_ms. If a process is still there after it, End returns Err(6). The
bound does not cover the leader: End waits for it without a limit, as Drop does.
Stdin is closed after the wait, so a child never
reads that end of file. A write still in flight is cancelled and the bytes it
had not delivered are lost. Drop waits for the leader only, not for the other
members.
See the [Node tests](../tests/runtime/g10p_live.cjs).
