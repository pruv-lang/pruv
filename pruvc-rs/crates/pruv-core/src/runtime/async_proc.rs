#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct pruv_ProcessArgs { args: pruv_ArgStorage }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
enum PruvProcMsg { Chunk(::std::vec::Vec<u8>), Eof, Err }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
struct PruvProcStream {
    rx: PruvEvRx,
    rest: ::std::vec::Vec<u8>,
    off: usize,
    done: bool,
    failed: bool,
    join: ::std::option::Option<::std::thread::JoinHandle<()>>,
    discard: ::std::sync::Arc<::std::sync::atomic::AtomicBool>,
    // R-6l-5e: on unix the pipe read end is kept here and no reader thread runs until one is
    // needed; a loop slot reads it on the caller thread (direct), other uses start the reader (`pruv_proc_start`)
    pipe: ::std::option::Option<::std::fs::File>,
    stream: i64,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
pub(crate) struct pruv_Process {
    session: ::std::option::Option<::std::boxed::Box<pruv_interactive::Session>>,
    tree: ::std::option::Option<pruv_tree::Tree>,
    child: ::std::option::Option<pruv_tree::Child>,
    stdin: ::std::option::Option<::std::process::ChildStdin>,
    outq: ::std::option::Option<PruvProcStream>,
    errq: ::std::option::Option<PruvProcStream>,
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: ::std::vec::Vec<u8>,
    stderr_buf: ::std::vec::Vec<u8>,
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
impl ::std::ops::Drop for pruv_Process {
    fn drop(&mut self) {
        // defensive only (must-consume is the contract): an unconsumed handle still kills and reaps its direct child
        self.stdin = None;
        if let Some(mut c) = self.child.take() {
            if let Some(tree) = &self.tree { let _ = tree.kill(&mut c); }
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_sigpipe() {
    unsafe extern "C" { fn signal(signum: i32, handler: usize) -> usize; }
    static PRUV_PROC_ONCE: ::std::sync::Once = ::std::sync::Once::new();
    // a write to a closed pipe is the error 4, never a SIGPIPE death of the Pruv process (SIGPIPE = 13, SIG_IGN = 1)
    PRUV_PROC_ONCE.call_once(|| { unsafe { signal(13, 1); } });
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_sigpipe() {}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(windows)]
fn pruv_proc_batch(program: &str) -> bool {
    // Windows drops trailing dots and spaces from a file name, so x.bat. and x.bat followed by a space name it too
    let path = program.trim_end_matches(['.', ' ']).as_bytes();
    let ext = &path[path.len().saturating_sub(4)..];
    ext.eq_ignore_ascii_case(b".bat") || ext.eq_ignore_ascii_case(b".cmd")
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(windows))]
fn pruv_proc_batch(program: &str) -> bool { false }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() {
        Some(c) => c as i64,
        None => match ::std::os::unix::process::ExitStatusExt::signal(&st) { Some(s) => -(s as i64), None => -1 },
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_status(st: ::std::process::ExitStatus) -> i64 {
    match st.code() { Some(c) => (c as u32) as i64, None => -1 }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_failed(code: i64) -> pruv_Process {
    pruv_Process { session: None, tree: None, child: None, stdin: None, outq: None, errq: None, error: code, stdin_open: false, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_fail(p: &mut pruv_Process, code: i64) {
    if let Some(s) = &mut p.session { s.close_stdin(); }
    // the first published error is kept; an update failure closes stdin and empties the public state
    if p.error == 0 { p.error = code; }
    p.stdin = None;
    p.stdin_open = false;
    p.stdout_buf = ::std::vec::Vec::new();
    p.stderr_buf = ::std::vec::Vec::new();
    p.stdout_eof = false;
    p.stderr_eof = false;
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_reader<R: ::std::io::Read>(mut r: R, tx: PruvEvTx, stream: i64) {
    let mut buf: ::std::vec::Vec<u8> = vec![0u8; PRUV_EV_CHUNK];
    // test hook: fixed 3000-byte batches (reads until 3000 bytes or end of file), so the batch that reaches the 1 MiB
    // queue cap is split (1048576 = 349 * 3000 + 1576: 1576 bytes queued, 1424 kept back; R-6l-5f) whatever the load
    //@async_hook queue_len { let mut buf=[0u8; 3000]; loop { let mut n=0; while n<buf.len() { match ::std::io::Read::read(&mut r,&mut buf[n..]) { Ok(0)=>break, Ok(m)=>n+=m, Err(e) if e.kind()==::std::io::ErrorKind::Interrupted=>{}, Err(_)=>{ tx.send(Err(())); return; } } } if n>0 { tx.send(Ok(Some(buf[..n].to_vec()))); } if n<buf.len() { tx.send(Ok(None)); return; } } }
    //@hook read1 if stream == 1 { tx.send(Err(())); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    //@hook read2 if stream == 2 { tx.send(Err(())); while let Ok(n) = ::std::io::Read::read(&mut r, &mut buf) { if n == 0 { break; } } return; }
    //@async_hook proc_io { tx.send(Err(())); return; }
    loop {
        match ::std::io::Read::read(&mut r, &mut buf) {
            Ok(0) => { tx.send(Ok(None)); return; }
            Ok(n) => { let c = pruv_ev_chunk(&mut buf, n); tx.send(Ok(Some(c))) }
            Err(e) => {
                if e.kind() == ::std::io::ErrorKind::Interrupted { continue; }
                tx.send(Err(()));
                return;
            }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(not(unix))]
fn pruv_proc_collector<R: ::std::io::Read + Send + 'static>(r: R, stream: i64) -> ::std::option::Option<PruvProcStream> {
    let discard = ::std::sync::Arc::new(::std::sync::atomic::AtomicBool::new(false));
    let shared=pruv_ev_new(1).shared.clone();
    let route=::std::sync::Arc::new(::std::sync::Mutex::new((shared,0,0,false)));
    let rx=PruvEvRx {route:route.clone()};
    let tx=PruvEvTx {route,discard:discard.clone()};
    let join = match ::std::thread::Builder::new().spawn(move || { let _guard=PruvEvThread::new(); pruv_proc_reader(r, tx, stream) }) {
        Ok(h) => h,
        Err(_) => return None,
    };
    Some(PruvProcStream { rx, rest: ::std::vec::Vec::new(), off: 0, done: false, failed: false, join: Some(join), discard, pipe: None, stream })
}
// R-6l-5e: on unix the stream keeps the pipe; the reader thread starts only when a use needs one
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_collector<R: Into<::std::os::unix::io::OwnedFd>>(r: R, stream: i64) -> ::std::option::Option<PruvProcStream> {
    let discard = ::std::sync::Arc::new(::std::sync::atomic::AtomicBool::new(false));
    let shared=pruv_ev_new(1).shared.clone();
    let route=::std::sync::Arc::new(::std::sync::Mutex::new((shared,0,0,false)));
    let pipe=::std::fs::File::from(r.into());
    let mut q=PruvProcStream { rx: PruvEvRx {route}, rest: ::std::vec::Vec::new(), off: 0, done: false, failed: false, join: None, discard, pipe: Some(pipe), stream };
    // a target with no claimed O_NONBLOCK has no direct read: its reader starts at once, as before
    if (pruv_ev_sys::O_NONBLOCK == 0 || pruv_proc_hooked(stream)) && !pruv_proc_start(&mut q) { return None; }
    Some(q)
}
// the test hooks that fail a stream's reader: such a stream always runs its reader thread (the hook is in the reader)
#[allow(dead_code)]
fn pruv_proc_hooked(stream: i64) -> bool {
    //@hook read1 if stream == 1 { return true; }
    //@hook read2 if stream == 2 { return true; }
    //@async_hook proc_io { return true; }
    false
}
// start the reader thread of a stream that still holds its pipe (blocking again); its messages go to the stream's
// route (a private queue, or the loop slot it is attached to). false = the thread did not start (the dropped sender
// records the read error 7 on the route)
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_start(q: &mut PruvProcStream) -> bool {
    let Some(f) = q.pipe.take() else { return true };
    let tx=PruvEvTx {route:q.rx.route.clone(),discard:q.discard.clone()};
    // a pipe left non-blocking would make the blocking reader fail at random; a failed restore is the read
    // error 7 (dropping the sender records it), not a silently non-blocking reader. It returns true: false means a
    // thread that could not start, which a loop slot reports as setup error 2 in place of the 7
    #[cfg(unix)]
    {
        if pruv_ev_sys::O_NONBLOCK != 0 && !pruv_ev_sys::set_nonblocking(::std::os::unix::io::AsRawFd::as_raw_fd(&f), false) {
            drop(tx);
            return true;
        }
    }
    let stream=q.stream;
    match ::std::thread::Builder::new().spawn(move || { let _guard=PruvEvThread::new(); pruv_proc_reader(f, tx, stream) }) {
        Ok(h) => { q.join = Some(h); true }
        Err(_) => false,
    }
}
// how long finish waits, after reaping the direct child, for its outputs to end before it leaves them to a descendant
#[allow(dead_code)]
const PRUV_PROC_GRACE_MS: u64 = 50;
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, false)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_env_quiet(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs) -> pruv_Process {
    pruv_proc_spawn_in(program, args, cwd, &names.args, &values.args, true)
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_spawn_in(program: &str, args: &pruv_ProcessArgs, cwd: &str, names: &pruv_ArgStorage, values: &pruv_ArgStorage, quiet: bool) -> pruv_Process {
    pruv_proc_sigpipe();
    let cmd = match pruv_proc_command(program, args.args.iter(), cwd, names, values) {
        Ok(c) => c,
        Err(e) => return pruv_proc_failed(e),
    };
    // A quiet spawn hands the child's stderr to the null device
    let how = PruvProcStart { pipes: [true, true, !quiet], clear_env: false, raw_args: false };
    let mut child = match pruv_tree::launch(&cmd, &how) {
        Ok(c) => c,
        Err(_) => return pruv_proc_failed(2),
    };
    let stdin = child.stdin.take();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let mut outq: ::std::option::Option<PruvProcStream> = None;
    let mut errq: ::std::option::Option<PruvProcStream> = None;
    let mut bad: bool = stdin.is_none() || stdout.is_none() || (stderr.is_none() && !quiet);
    //@hook setup bad = true;
    if !bad {
        outq = match stdout { Some(r) => pruv_proc_collector(r, 1), None => None };
        // a quiet child has no stderr pipe: stream 2 is at end of file at once, with no reader thread
        errq = match stderr { Some(r) => pruv_proc_collector(r, 2), None => None };
        bad = outq.is_none() || (!quiet && errq.is_none());
        //@hook setup_late bad = true;
    }
    if bad {
        // setup failed after the spawn: release stdin, kill and reap the direct child, stop and join the started readers
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        let until = pruv_clock::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
        if let Some(q) = outq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        if let Some(q) = errq.take() { pruv_proc_discard(&q); let _ = pruv_proc_finish_stream(q, until); }
        return pruv_proc_failed(2);
    }
    pruv_Process { session: None, tree: None, child: Some(child), stdin, outq, errq, error: 0, stdin_open: true, stdout_eof: false, stderr_eof: false, stdout_buf: ::std::vec::Vec::new(), stderr_buf: ::std::vec::Vec::new() }
}
// a standalone (not loop) use reads both outputs with their reader threads, so neither pipe stalls the child
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_start_all(p: &mut pruv_Process) {
    if let Some(q) = p.outq.as_mut() { pruv_proc_start(q); }
    if let Some(q) = p.errq.as_mut() { pruv_proc_start(q); }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_take(q: &mut PruvProcStream, max: usize) -> ::std::option::Option<::std::vec::Vec<u8>> {
    // at most max bytes of the queue; blocks until bytes, EOF or an error; None = the stream failed
    loop {
        if q.off < q.rest.len() {
            let end: usize = q.off + ::std::cmp::min(q.rest.len() - q.off, max);
            let out: ::std::vec::Vec<u8> = q.rest[q.off..end].to_vec();
            q.off = end;
            if q.off == q.rest.len() {
                q.rest.clear();
                q.off = 0;
            }
            return Some(out);
        }
        if q.done {
            return Some(::std::vec::Vec::new());
        }
        if q.failed {
            return None;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_collect(q: &mut PruvProcStream, out: &mut ::std::vec::Vec<u8>) -> bool {
    // everything not yet delivered, up to EOF; false = the stream failed
    loop {
        if q.off < q.rest.len() {
            out.extend_from_slice(&q.rest[q.off..]);
            q.rest.clear();
            q.off = 0;
        }
        if q.done {
            return true;
        }
        if q.failed {
            return false;
        }
        match q.rx.recv() {
            Ok(PruvProcMsg::Chunk(c)) => { q.rest = c; q.off = 0; }
            Ok(PruvProcMsg::Eof) => { q.done = true; }
            Ok(PruvProcMsg::Err) | Err(_) => { q.failed = true; }
        }
    }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_discard(q: &PruvProcStream) {
    q.discard.store(true, ::std::sync::atomic::Ordering::SeqCst);
}
// R-6l-5e: the rest of a pipe no reader thread ever read, after the direct child is reaped: read and dropped on the
// caller thread until end of file or `until`; one still open then is held by a descendant and is left to a discard
// thread that ends on its own (R-6l-5). false = a read error
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
#[cfg(unix)]
fn pruv_proc_drain(f: ::std::fs::File, until: pruv_clock::Instant) -> bool {
    use pruv_ev_sys::*;
    let fd = ::std::os::unix::io::AsRawFd::as_raw_fd(&f);
    if set_nonblocking(fd, true) {
        let mut buf = [0u8; 16384]; // discarded bytes: a stack buffer, no heap
        loop {
            let r = ::std::io::Read::read(&mut &f, &mut buf);
            //@async_hook drain_busy let r = match r { Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => Ok(1), r => r };
            // a descendant that keeps writing, or reads cut short by signals, do not hold the caller past `until`
            let late = pruv_clock::Instant::now() >= until;
            match r {
                Ok(0) => return true,
                Ok(_) => { if late { break; } }
                Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => { if late { break; } }
                Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => {
                    let now = pruv_clock::Instant::now(); if now >= until { break; }
                    let ms = ((until - now).as_micros() + 999) / 1000;
                    let mut p = PollFd { fd, events: POLLIN, revents: 0 };
                    unsafe { poll(&mut p, 1, ms.min(i32::MAX as u128) as i32) };
                }
                Err(_) => return false,
            }
        }
        let _ = set_nonblocking(fd, false);
    }
    // a discard thread that cannot start is reported (the stream fails), not dropped silently
    let r = ::std::thread::Builder::new().spawn(move || {
        let _guard = PruvEvThread::new();
        let mut buf = [0u8; 16384]; // discarded bytes: a stack buffer, no heap
        loop { match ::std::io::Read::read(&mut &f, &mut buf) { Ok(0) => break, Ok(_) => {}, Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => {}, Err(_) => break } }
    });
    r.is_ok()
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish_stream(mut q: PruvProcStream, until: pruv_clock::Instant) -> bool {
    // discard the rest of a stream up to EOF, then join its reader thread; false = the stream failed. The direct
    // child is reaped already: a stream still open at `until` is held by a descendant, so its reader thread is left
    // to end on its own (discarding) and the stream counts as ended (R-6l-5)
    let mut ok: bool = true;
    // a direct stream (R-6l-5e) may have its end or error in the loop queue it is attached to
    while q.pipe.is_some() && !q.done && !q.failed {
        match q.rx.recv_until(pruv_clock::Instant::now()) {
            Ok(Some(PruvProcMsg::Chunk(_))) => {}
            Ok(Some(PruvProcMsg::Eof)) => { q.done = true; }
            Ok(Some(PruvProcMsg::Err)) | Err(_) => { q.failed = true; }
            Ok(None) => break,
        }
    }
    if q.done { q.pipe = None; } else if q.failed { q.pipe = None; return false; }
    #[cfg(unix)]
    if let Some(f) = q.pipe.take() { return pruv_proc_drain(f, until); }
    loop {
        if q.done { break; }
        if q.failed { ok = false; break; }
        match q.rx.recv_until(until) {
            Ok(Some(PruvProcMsg::Chunk(_))) => {}
            Ok(Some(PruvProcMsg::Eof)) => { q.done = true; }
            Ok(Some(PruvProcMsg::Err)) | Err(_) => { q.failed = true; }
            Ok(None) => { q.rx.detach(); q.join = None; return ok; }
        }
    }
    if let Some(h) = q.join.take() {
        // the slot error is shared by both streams: a stream that reports another stream's failure may still be
        // held open by a descendant, so its reader is joined only once it has ended, else left as above
        if q.done || h.is_finished() { if h.join().is_err() { ok = false; } } else { q.rx.detach(); }
    }
    ok
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_write(mut p: pruv_Process, data: &[u8]) -> pruv_Process {
    if p.error != 0 { return p; }
    // the readers drain both outputs while the write blocks (a child that answers as it reads keeps going)
    pruv_proc_start_all(&mut p);
    if let Some(s) = &mut p.session {
        let mut rest = data;
        while !rest.is_empty() {
            match s.write(rest, true) {
                Ok(0) | Err(_) => { pruv_proc_fail(&mut p, 4); break; }
                Ok(n) => rest = &rest[n..],
            }
        }
        return p;
    }
    let ok: bool = match p.stdin.as_mut() {
        Some(w) => ::std::io::Write::write_all(w, data).is_ok(),
        None => false,
    };
    if !ok { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_close(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    if let Some(s) = &mut p.session {
        s.close_stdin();
        p.stdin_open = false;
        return p;
    }
    let mut bad: bool = p.stdin.is_none();
    //@hook close bad = true;
    p.stdin = None;
    p.stdin_open = false;
    if bad { pruv_proc_fail(&mut p, 4); }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read(mut p: pruv_Process, stream: i64, max: i64) -> pruv_Process {
    if stream != 1 && stream != 2 { pruv_g6_repr("stream"); }
    if max <= 0 || max > (1i64 << 40) { pruv_g6_repr("max"); }
    if p.error != 0 { return p; }
    pruv_proc_start_all(&mut p);
    let lim: usize = ::std::cmp::min(max as u64, usize::MAX as u64) as usize;
    let got: ::std::option::Option<::std::vec::Vec<u8>> = if let Some(s) = &mut p.session {
        let mut chunk = vec![0; lim.min(65536)];
        s.read(stream, &mut chunk, true).ok().map(|n| { chunk.truncate(n); chunk })
    } else {
        let q = if stream == 1 { p.outq.as_mut() } else { p.errq.as_mut() };
        // After successful setup, a missing collector denotes the null device.
        match q { Some(q) => pruv_proc_take(q, lim), None => Some(::std::vec::Vec::new()) }
    };
    match got {
        Some(chunk) => {
            let eof: bool = chunk.is_empty();
            if stream == 1 { p.stdout_buf = chunk; p.stdout_eof = eof; } else { p.stderr_buf = chunk; p.stderr_eof = eof; }
        }
        None => { pruv_proc_fail(&mut p, 3); }
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_read_all(mut p: pruv_Process) -> pruv_Process {
    if p.error != 0 { return p; }
    pruv_proc_start_all(&mut p);
    let mut ok: bool = true;
    let mut a: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    let mut b: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
    if let Some(s) = &mut p.session {
        match s.drain(false) {
            Ok((out, err)) => { a = out; b = err; }
            Err(_) => ok = false,
        }
    }
    // fixed publication order: stdout, then stderr (both are always drained to EOF)
    if let Some(q) = p.outq.as_mut() { if !pruv_proc_collect(q, &mut a) { ok = false; } }
    if let Some(q) = p.errq.as_mut() { if !pruv_proc_collect(q, &mut b) { ok = false; } }
    if ok {
        p.stdout_buf = a;
        p.stderr_buf = b;
        p.stdout_eof = true;
        p.stderr_eof = true;
    } else {
        pruv_proc_fail(&mut p, 3);
    }
    p
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_finish(mut p: pruv_Process, kill: bool) -> ::std::result::Result<i64, i64> {
    if let Some(mut s) = p.session.take() {
        let status = s.finish(kill);
        return if p.error != 0 { Err(p.error) } else { status };
    }
    // wait / kill: release stdin, (kill,) reap the direct child, discard the rest of both outputs and join the readers
    p.stdin = None;
    p.stdin_open = false;
    let mut code: i64 = 0;
    let mut op_err: i64 = 0;
    // both collectors stop queueing before the wait, so output the child writes meanwhile is not held in memory
    if let Some(q) = p.outq.as_ref() { pruv_proc_discard(q); }
    if let Some(q) = p.errq.as_ref() { pruv_proc_discard(q); }
    // R-6l-5e: a wait (no kill) on a child whose output no reader drains yet starts the readers first, so a child
    // blocked on a full pipe still ends; a kill drains on this thread after the reap (`pruv_proc_drain`)
    if !kill { pruv_proc_start_all(&mut p); }
    if let Some(mut c) = p.child.take() {
        let mut kbad: bool = false;
        if kill {
            // Signal the group before reaping its leader. A successful poll has
            // already relinquished the Unix group id and cleared the Tree.
            if let Some(tree) = &p.tree { kbad = tree.kill(&mut c).is_err(); }
            let exited: bool = match c.try_wait() { Ok(Some(_)) => true, _ => false };
            if !exited {
                if c.kill().is_err() {
                    // the child may have exited between the check and the request: that race is not a failure
                    kbad |= match c.try_wait() { Ok(Some(_)) => false, _ => true };
                }
            }
            //@hook kill kbad = true;
        }
        let mut st = c.wait();
        //@hook wait st = Err(::std::io::Error::new(::std::io::ErrorKind::Other, "pruv test wait fault"));
        match st {
            Ok(s) => { code = pruv_proc_status(s); if kbad { op_err = 6; } }
            Err(_) => { op_err = if kbad { 6 } else { 5 }; }
        }
    }
    let mut cbad: bool = false;
    let until = pruv_clock::Instant::now() + ::std::time::Duration::from_millis(PRUV_PROC_GRACE_MS);
    if let Some(q) = p.outq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    if let Some(q) = p.errq.take() { if !pruv_proc_finish_stream(q, until) { cbad = true; } }
    let err: i64 = if p.error != 0 { p.error } else if op_err != 0 { op_err } else if cbad { 3 } else { 0 };
    if err != 0 { Err(err) } else { Ok(code) }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_buf(p: &pruv_Process, stream: i64) -> &::std::vec::Vec<u8> {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_g6_repr("stream") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_proc_wf(p: &pruv_Process) -> bool {
    p.error >= 0 && p.error <= 6 && (p.error == 0 || (!p.stdin_open && p.stdout_buf.is_empty() && p.stderr_buf.is_empty() && !p.stdout_eof && !p.stderr_eof))
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_buf(p: &pruv_Process, stream: i128) -> &::std::vec::Vec<u8> {
    if stream == 1 { &p.stdout_buf } else if stream == 2 { &p.stderr_buf } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_eof(p: &pruv_Process, stream: i128) -> bool {
    if stream == 1 { p.stdout_eof } else if stream == 2 { p.stderr_eof } else { pruv_ud("process stream outside 1..2") }
}
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables, unused_mut, unused_assignments)]
fn pruv_cproc_byte(p: &pruv_Process, stream: i128, i: i128) -> i128 {
    let b = pruv_cproc_buf(p, stream);
    if i >= 0 && i < (b.len() as i128) { b[i as usize] as i128 } else { pruv_ud("process byte index out of range") }
}
