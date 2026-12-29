// Runtime of ev_write_some, ev_proc_write_some, ev_interest and ev_peer_uid (SPEC R-6n-3, R-6n-4, R-6n-9). The loop
// text of async.rs reaches these through the rewrites of foreign_codegen/loop_ops.rs.

// the event kind of a socket or process slot
fn pruv_ev_slot_kind(l: &pruv_Loop, i: usize, s: &PruvEvQueue) -> i64 {
    let data = !s.paused && (s.ready[0] || s.ready[1] || s.bytes.iter().any(|b| !b.is_empty()));
    let writable = s.want_write && l.public[i].open && match &l.writers[i] {
        // a process slot fed by the writer thread takes bytes while the thread is idle
        Some(w) => { let j = w.job.0.lock().unwrap_or_else(|e| e.into_inner()); !j.busy || j.err }
        None => s.writable || !pruv_ev_polls_write(&l.slots[i]),
    };
    let last = if s.err != 0 && !s.reported { 5 }
        else if !s.paused && s.ended[0] && (l.public[i].kind == 1 || s.ended[1]) && !s.reported { 3 }
        else { 0 };
    if writable && ((!data && last == 0) || (data && s.turn)) { 6 }
    else if data { 1 }
    else { last }
}
// the event just reported: data and writable take turns, so neither hides the other
fn pruv_ev_reported(s: &mut PruvEvQueue, kind: i64) {
    if kind == 6 { s.writable = false; s.turn = false; }
    if kind == 1 { s.turn = true; }
}
// a process stdin is waited for in the poll on unix; elsewhere the writer thread says when it is idle
fn pruv_ev_polls_write(s: &PruvEvResource) -> bool {
    match s {
        PruvEvResource::Socket(..) => true,
        #[cfg(unix)]
        PruvEvResource::Process(_) => pruv_ev_sys::O_NONBLOCK != 0,
        _ => false,
    }
}
// the write side of every slot that waits for room joins the poll array, which stays in key order. True when a slot
// is waited for through its writer thread, which ends the poll with the wake datagram
fn pruv_ev_collect_writes(l: &mut pruv_Loop, q: &[PruvEvQueue]) -> bool {
    use pruv_ev_os::POLLOUT;
    let mut fed = false;
    for i in 0..l.top {
        if l.public[i].failed || !l.public[i].open || !q[i].want_write || q[i].writable { continue; }
        if l.writers[i].is_some() || !pruv_ev_polls_write(&l.slots[i]) { fed = true; continue; }
        let (fd, k) = match &l.slots[i] {
            PruvEvResource::Socket(s, _) => (pruv_ev_os::raw(s), 0),
            #[cfg(unix)]
            PruvEvResource::Process(p) => match p.stdin.as_ref() { Some(s) => (pruv_ev_os::raw(s), 2), None => continue },
            _ => continue,
        };
        pruv_ev_poll_for(l, (i, k), fd, POLLOUT);
    }
    fed
}
// a descriptor to poll for `events` under `who`, at its place in key order
fn pruv_ev_poll_for(l: &mut pruv_Loop, who: (usize, usize), fd: pruv_ev_os::Raw, events: i16) {
    let at = l.who.iter().position(|&w| pruv_ev_key(w) >= pruv_ev_key(who)).unwrap_or(l.who.len());
    if l.who.get(at) == Some(&who) { l.fds[at].events |= events; }
    else { l.who.insert(at, who); l.fds.insert(at, pruv_ev_os::PollFd { fd, events, revents: 0 }); }
}
// the write half of one poll result; what is left is for the read side
fn pruv_ev_written(events: i16, revents: i16, s: &mut PruvEvQueue) -> i16 {
    use pruv_ev_os::{POLLIN, POLLOUT, POLLBAD};
    if events & POLLOUT == 0 { return revents; }
    if revents & (POLLOUT | POLLBAD) != 0 { s.writable = true; }
    if events & POLLIN == 0 || s.paused { 0 } else { revents & !POLLOUT }
}
// the set registers a descriptor with its events: one that waits for room and whose events changed leaves it, to be
// added again (a socket has one key for reading and writing). The AFD set of Windows changes its one request in place:
// a socket never has two polls pending
#[cfg_attr(windows, allow(unused_variables))]
fn pruv_ev_rearm(os: &mut pruv_ev_os::Set, armed: &mut Vec<(usize, pruv_ev_os::Raw)>, writes: &mut Vec<usize>, who: &[(usize, usize)], fds: &[pruv_ev_os::PollFd]) {
    // `writes` holds key * 2, plus 1 when the entry also reads
    let now = |n: usize| (fds[n].events & pruv_ev_os::POLLOUT != 0).then(|| pruv_ev_key(who[n]) * 2 + (fds[n].events & pruv_ev_os::POLLIN != 0) as usize);
    if writes.is_empty() && !(0..who.len()).any(|n| now(n).is_some()) { return; }
    for n in 0..who.len() {
        let key = pruv_ev_key(who[n]);
        if now(n) == writes.iter().copied().find(|&w| w / 2 == key) { continue; }
        if let Some(a) = armed.iter().position(|x| x.0 == key) { let _fd = armed.remove(a).1; #[cfg(not(windows))] os.del(_fd, key); }
    }
    writes.clear();
    writes.extend((0..who.len()).filter_map(now));
}
fn pruv_ev_interest(mut l: pruv_Loop, slot: i64, read: bool, write: bool) -> pruv_Loop {
    l.last = -1;
    let ok = pruv_ev_valid(&l, slot, 0) && (1..=3).contains(&l.public[slot as usize].kind)
        && (!write || l.public[slot as usize].kind != 2 && l.public[slot as usize].open);
    if !ok { pruv_ev_fail(&mut l, 1); return l; }
    let i = slot as usize;
    let sh = l.shared.clone();
    let mut q = sh.state.lock().unwrap();
    q[i].paused = !read;
    q[i].waited = false;
    if !read { q[i].ready = [false; 2]; q[i].seen = [0; 2]; }
    q[i].want_write = write;
    q[i].writable = false;
    sh.cv.notify_all();
    drop(q);
    l
}
// R-6n-3: a failed write closes the write side of the slot and leaves the loop error alone
fn pruv_ev_close_write(l: &mut pruv_Loop, i: usize) {
    if matches!(l.slots[i], PruvEvResource::Process(..)) { pruv_ev_half(l, i); } else { l.public[i].open = false; }
}
fn pruv_ev_write_some(mut l: pruv_Loop, slot: i64, data: &[u8], start: i64, n: &mut i64) -> pruv_Loop {
    l.last = -1;
    *n = 0;
    if !pruv_ev_valid(&l, slot, 1) || !l.public[slot as usize].open || start < 0 || start > data.len() as i64 { pruv_ev_fail(&mut l, 1); return l; }
    let i = slot as usize;
    let rest = &data[start as usize..];
    if rest.is_empty() { return l; }
    let r = match &l.slots[i] {
        PruvEvResource::Socket(s, _) => loop {
            match ::std::io::Write::write(&mut &*s, rest) { Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => {}, r => break r }
        },
        _ => Err(::std::io::ErrorKind::NotConnected.into()),
    };
    //@hook write let r: ::std::io::Result<usize> = { let _ = r; Err(::std::io::ErrorKind::BrokenPipe.into()) };
    match r {
        Ok(k) => *n = k as i64,
        Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => {}
        Err(_) => pruv_ev_close_write(&mut l, i),
    }
    l
}
// one write that does not wait: the pipe is non-blocking for this call only
#[cfg(unix)]
fn pruv_ev_pipe_some(s: &mut ::std::process::ChildStdin, data: &[u8]) -> ::std::io::Result<usize> {
    use pruv_ev_sys::*;
    let fd = ::std::os::unix::io::AsRawFd::as_raw_fd(s);
    let fl = unsafe { fcntl(fd, F_GETFL) };
    if fl < 0 || !set_nonblocking(fd, true) { return Err(::std::io::Error::last_os_error()); }
    let r = loop {
        match ::std::io::Write::write(s, data) { Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => {}, r => break r }
    };
    if fl & O_NONBLOCK == 0 && !set_nonblocking(fd, false) { return Err(::std::io::Error::last_os_error()); }
    r
}
fn pruv_ev_proc_write_some(mut l: pruv_Loop, slot: i64, data: &[u8], start: i64, n: &mut i64) -> pruv_Loop {
    l.last = -1;
    *n = 0;
    if !pruv_ev_valid(&l, slot, 3) || !l.public[slot as usize].open || start < 0 || start > data.len() as i64 { pruv_ev_fail(&mut l, 1); return l; }
    let i = slot as usize;
    let rest = &data[start as usize..];
    if rest.is_empty() { return l; }
    #[cfg(unix)]
    if pruv_ev_sys::O_NONBLOCK != 0 && l.writers[i].is_none() {
        let r = match &mut l.slots[i] {
            PruvEvResource::Process(p) => match p.stdin.as_mut() { Some(s) => pruv_ev_pipe_some(s, rest), None => Err(::std::io::ErrorKind::NotConnected.into()) },
            _ => Err(::std::io::ErrorKind::NotConnected.into()),
        };
        match r {
            Ok(k) => *n = k as i64,
            Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => {}
            Err(_) => pruv_ev_close_write(&mut l, i),
        }
        return l;
    }
    // no direct write here (Windows): an idle writer thread takes at most 64 KiB, a busy one nothing
    if !pruv_ev_writer_start(&mut l, i) { pruv_ev_close_write(&mut l, i); return l; }
    let job = l.writers[i].as_ref().unwrap().job.clone();
    let (m, cv) = &*job;
    let mut j = m.lock().unwrap_or_else(|e| e.into_inner());
    if j.err { drop(j); pruv_ev_close_write(&mut l, i); return l; }
    if !j.busy {
        let k = rest.len().min(65536);
        j.data = rest[..k].to_vec();
        j.off = 0;
        j.busy = true;
        j.wake = Some(l.shared.clone());
        cv.notify_all();
        *n = k as i64;
    }
    drop(j);
    l
}
// what the writer thread does after a piece: a wait on the loop sees that it is idle again. The shared lock is taken
// (with the job lock released) so that the notify cannot fall between a wait's look and its sleep
fn pruv_ev_drain(l: &pruv_Loop, i: usize) {
    if let Some(w) = &l.writers[i] { let mut j = w.job.0.lock().unwrap_or_else(|e| e.into_inner()); if j.wake.is_some() { j.drain = true; } }
}
fn pruv_ev_writer_woke(wake: Option<::std::sync::Arc<PruvEvShared>>) {
    if let Some(w) = wake { drop(w.state.lock().unwrap_or_else(|e| e.into_inner())); w.notify(); }
}
// ev_proc_write_for on a slot whose writer thread exists: the bytes of an earlier ev_proc_write_some go first, within
// the same limit
#[cfg(windows)]
fn pruv_ev_write_for_queued(mut l: pruv_Loop, slot: i64, data: &[u8], ms: i64) -> pruv_Loop {
    let start = pruv_clock::Instant::now();
    if data.is_empty() && pruv_ev_valid(&l, slot, 3) { l.last = -1; return l; }
    if (0..=86400000).contains(&ms) && pruv_ev_valid(&l, slot, 3) {
        let i = slot as usize;
        if let Some(job) = l.writers[i].as_ref().map(|w| w.job.clone()) {
            let (m, cv) = &*job;
            let until = start + ::std::time::Duration::from_millis(ms as u64);
            let mut j = m.lock().unwrap_or_else(|e| e.into_inner());
            while j.busy && !j.err && pruv_clock::Instant::now() < until { j = cv.wait_timeout(j, until.saturating_duration_since(pruv_clock::Instant::now())).unwrap_or_else(|e| e.into_inner()).0; }
            let late = j.busy && !j.err;
            drop(j);
            if late && l.public[i].open { pruv_ev_half(&mut l, i); l.last = -1; return l; }
        }
    }
    let left = if ms < 0 { ms } else { (ms - start.elapsed().as_millis() as i64).max(0) };
    pruv_ev_write_for_thread(l, slot, data, left)
}
fn pruv_ev_peer_uid(l: &pruv_Loop, slot: i64) -> i64 {
    if !pruv_ev_valid(l, slot, 1) { return -1; }
    match &l.slots[slot as usize] { PruvEvResource::Socket(s, _) => pruv_unix::peer_uid(s), _ => -1 }
}
