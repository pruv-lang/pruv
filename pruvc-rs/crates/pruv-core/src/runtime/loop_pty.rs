// A terminal of proc_spawn_pty as a process slot of a Loop (SPEC R-6l-10). Registration gives the slot its own
// handles of the terminal (input and stream 1; stream 2 is at its end), so the loop reads and writes it like a piped
// child. The session keeps the terminal itself for its size and its end.

fn pruv_ev_holds(p: &pruv_Process) -> bool { p.session.as_ref().map_or(true, |s| s.terminal()) }
fn pruv_ev_terminal(s: &PruvEvResource) -> bool { matches!(s, PruvEvResource::Process(p) if p.session.is_some()) }

#[cfg(unix)]
fn pruv_ev_terminal_input(f: ::std::fs::File) -> Option<::std::process::ChildStdin> {
    Some(::std::os::unix::io::OwnedFd::from(f).into())
}
// the console input cannot be written with a deadline: the loop writes a pipe of its own, which a thread carries over
#[cfg(windows)]
fn pruv_ev_terminal_input(f: ::std::fs::File) -> Option<::std::process::ChildStdin> {
    pruv_unix::feed(f).ok().map(::std::convert::Into::into)
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_terminal_input(_f: ::std::fs::File) -> Option<::std::process::ChildStdin> { None }

fn pruv_ev_adopt(p: &mut pruv_Process) -> bool {
    let Some(s) = p.session.as_mut() else { return true; };
    let Ok((input, out)) = s.lend() else { return false; };
    p.stdin_open = input.is_some();
    if let Some(f) = input { p.stdin = pruv_ev_terminal_input(f); if p.stdin.is_none() { return false; } }
    if let Some(f) = out { p.outq = pruv_proc_collector(f, 1); if p.outq.is_none() { return false; } }
    true
}
// Linux reports the hangup of a terminal as EIO: it is the end of its output
fn pruv_ev_hangup(r: ::std::io::Result<usize>, terminal: bool) -> ::std::io::Result<usize> {
    match r {
        Err(e) if terminal && cfg!(any(target_os="linux",target_os="android")) && e.raw_os_error() == Some(5) => Ok(0),
        r => r,
    }
}
// the console of a Windows terminal is closed when its child is asked after exit, which ends its output
#[cfg(windows)]
fn pruv_ev_console(l: &mut pruv_Loop, i: usize) {
    if !pruv_ev_terminal(&l.slots[i]) { return; }
    let sh = l.shared.clone();
    let mut q = sh.state.lock().unwrap();
    pruv_ev_watch_child(&mut l.slots[i], &mut q[i].child);
}
#[cfg(not(windows))]
fn pruv_ev_console(_l: &mut pruv_Loop, _i: usize) {}
// a read with nothing queued asks too, so a program that only reads reaches the end
#[cfg(windows)]
fn pruv_ev_console_read(p: &mut pruv_Process) { if p.session.is_some() { let _ = pruv_proc_poll(p); } }
#[cfg(not(windows))]
fn pruv_ev_console_read(_p: &mut pruv_Process) {}
// the end of a terminal slot, before the finish of its handle: the loop's handles are given back. A kill closes the
// terminal first; a wait reads and drops it, and reads the loop's other sources, until the child exits
fn pruv_ev_pty_end(l: &mut pruv_Loop, p: &mut pruv_Process, kill: bool) {
    p.stdin = None;
    p.stdin_open = false;
    if let Some(s) = p.session.as_mut() { s.close_stdin(); }
    if let Some(q) = p.outq.as_ref() { pruv_proc_discard(q); q.rx.detach(); }
    if kill { p.outq = None; if let Some(s) = p.session.as_mut() { s.hang_up(); } return; }
    let mut step = 1u64;
    #[cfg(unix)]
    let mut sink = [0u8; 16384];
    while !pruv_proc_poll(p).unwrap_or(true) {
        #[allow(unused_mut)]
        let mut out = None;
        // unix: nothing else reads the terminal, and a child with a full one does not exit
        #[cfg(unix)]
        if let Some(q) = p.outq.as_mut() {
            let got = q.pipe.as_ref().map(|f| (::std::io::Read::read(&mut &*f, &mut sink), pruv_ev_os::raw(f)));
            match got {
                Some((Ok(n), _)) if n > 0 => step = 0,
                Some((Err(e), fd)) if matches!(e.kind(), ::std::io::ErrorKind::WouldBlock | ::std::io::ErrorKind::Interrupted) => out = Some((fd, pruv_ev_os::POLLIN)),
                _ => q.pipe = None,
            }
        }
        pruv_ev_pump(l, out, Some(pruv_clock::Instant::now() + ::std::time::Duration::from_millis(step)));
        step = (step * 2).clamp(1, 10);
    }
    p.outq = None;
}
