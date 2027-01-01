// Runtime of ev_resolve, ev_connect, ev_add_signals (SPEC R-6n-7, R-6n-8) and the slot ev_add_stop fills
// (loop_stop.rs). The loop text of async.rs reaches these through the rewrites of foreign_codegen/loop_ops.rs.
// PruvEvQueue.wake: 0 nothing, 1 connecting, 2 connected and not reported, 3 stopped and not reported

struct PruvEvLookup(PruvEvRx);
impl Drop for PruvEvLookup { fn drop(&mut self) { self.0.detach(); } }
#[cfg(unix)]
type PruvEvWatch = ::std::os::unix::io::OwnedFd;
#[cfg(windows)]
type PruvEvWatch = ::std::net::UdpSocket;
#[cfg(not(any(unix,windows)))]
type PruvEvWatch = ();
// what the poll watches, what says the flag is set, and what ends with the slot
#[allow(dead_code)]
struct PruvEvStop { watch: PruvEvWatch, set: Box<dyn Fn() -> bool + Send>, guard: Box<dyn ::std::any::Any + Send> }

// a free slot for an add; else the loop error
fn pruv_ev_new_slot(l: &mut pruv_Loop) -> Option<usize> {
    l.last = -1;
    match pruv_ev_free(l) { Some(i) if l.error == 0 => Some(i), _ => { pruv_ev_fail(l, 1); None } }
}
fn pruv_ev_filled(l: &mut pruv_Loop, i: usize, kind: i64, r: PruvEvResource) {
    l.slots[i] = r;
    l.public[i] = PruvEvPublic { kind, ..Default::default() };
    l.top = l.top.max(i + 1);
    l.last = i as i64;
}
// ev_resolve and ev_connect add a slot as the ev_add_ operations do
fn pruv_ev_adds(op: &str) -> bool { op.as_bytes().starts_with(b"ev_add_") || op == "ev_resolve" || op == "ev_connect" }

// Keeps this image mapped for the life of the process: a thread or a handler of it may outlive the loop, and a
// Node worker can unload its addon
#[cfg(windows)]
fn pruv_ev_pin() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn GetModuleHandleExW(flags: u32, address: *const u8, module: *mut usize) -> i32; }
    let mut module = 0usize;
    // GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
    unsafe { GetModuleHandleExW(0x1 | 0x4, pruv_ev_pin as *const u8, &mut module) != 0 }
}
#[cfg(not(windows))]
fn pruv_ev_pin() -> bool { true }

// The lookup thread is not joined: a lookup cannot be cancelled. A removed slot detaches the route, so a late
// answer goes nowhere
#[allow(dead_code)]
fn pruv_ev_resolve(mut l: pruv_Loop, host: &str) -> pruv_Loop {
    let Some(i) = pruv_ev_new_slot(&mut l) else { return l; };
    l.shared.state.lock().unwrap()[i] = PruvEvQueue::default();
    let route: PruvEvRoute = ::std::sync::Arc::new(::std::sync::Mutex::new((l.shared.clone(), i, 0, true)));
    let tx = PruvEvTx { route: route.clone(), discard: Default::default() };
    let host = host.to_string();
    if !pruv_ev_pin() || pruv_ev_spawn(move || pruv_ev_lookup(&host, tx)).is_none() { pruv_ev_fail(&mut l, 2); return l; }
    pruv_ev_filled(&mut l, i, 1, PruvEvResource::Lookup(PruvEvLookup(PruvEvRx { route })));
    l
}
fn pruv_ev_lookup(host: &str, tx: PruvEvTx) {
    match ::std::net::ToSocketAddrs::to_socket_addrs(&(host, 0u16)) {
        Ok(found) => {
            let lines: String = found.map(|a| format!("{}\n", a.ip())).collect();
            tx.send(Ok(Some(lines.into_bytes())));
            tx.send(Ok(None));
        }
        Err(_) => {
            let route = tx.route.lock().unwrap();
            let sh = route.0.clone();
            sh.state.lock().unwrap()[route.1].err = 2;
            sh.notify();
        }
    }
}

// struct sockaddr_in / sockaddr_in6: the BSD layout starts with a length byte
fn pruv_ev_sockaddr(a: &::std::net::SocketAddr, family: i32) -> ([u8; 28], u32) {
    let mut b = [0u8; 28];
    let len = if a.is_ipv4() { 16 } else { 28 };
    if cfg!(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos",windows)) {
        b[..2].copy_from_slice(&(family as u16).to_ne_bytes());
    } else {
        b[0] = len as u8;
        b[1] = family as u8;
    }
    b[2..4].copy_from_slice(&a.port().to_be_bytes());
    match a {
        ::std::net::SocketAddr::V4(v) => b[4..8].copy_from_slice(&v.ip().octets()),
        ::std::net::SocketAddr::V6(v) => { b[8..24].copy_from_slice(&v.ip().octets()); b[24..28].copy_from_slice(&v.scope_id().to_ne_bytes()); }
    }
    (b, len)
}
// A connect that does not wait. It does what connect_start of pruv_fs does, which only a program with a Cancel
// links. Err: no socket. true: the connect was refused at once; otherwise the poll says how it ends
#[cfg(unix)]
fn pruv_ev_dial(a: &::std::net::SocketAddr) -> ::std::io::Result<(::std::net::TcpStream, bool)> {
    use ::std::os::unix::io::{FromRawFd, OwnedFd};
    unsafe extern "C" { fn socket(domain: i32, kind: i32, protocol: i32) -> i32; fn connect(fd: i32, addr: *const u8, len: u32) -> i32; }
    let family = if a.is_ipv4() { 2 }
        else if cfg!(any(target_os="linux",target_os="android")) { 10 }
        else if cfg!(target_vendor="apple") { 30 }
        else if cfg!(target_os="freebsd") { 28 }
        else if cfg!(any(target_os="solaris",target_os="illumos")) { 26 }
        else { 24 };
    // SOCK_STREAM; Linux takes SOCK_CLOEXEC with it, so no child spawned meanwhile inherits the socket
    let cloexec = if cfg!(any(target_arch="sparc",target_arch="sparc64")) { 0x400000 } else { 0x80000 };
    let kind = if cfg!(any(target_os="linux",target_os="android")) { 1 | cloexec } else { 1 };
    let raw = unsafe { socket(family, kind, 0) };
    if raw < 0 { return Err(::std::io::Error::last_os_error()); }
    let st = ::std::net::TcpStream::from(unsafe { OwnedFd::from_raw_fd(raw) });
    unsafe { pruv_ev_sys::fcntl(raw, 2, 1i32); } // F_SETFD FD_CLOEXEC
    pruv_unix::quiet(raw);
    st.set_nonblocking(true)?;
    let (addr, len) = pruv_ev_sockaddr(a, family);
    // EINTR and EINPROGRESS: the connect goes on
    let refused = unsafe { connect(raw, addr.as_ptr(), len) } != 0 && !matches!(::std::io::Error::last_os_error().raw_os_error(), Some(4 | 36 | 115 | 150));
    Ok((st, refused))
}
#[cfg(windows)]
fn pruv_ev_dial(a: &::std::net::SocketAddr) -> ::std::io::Result<(::std::net::TcpStream, bool)> {
    use ::std::os::windows::io::{AsRawSocket, FromRawSocket};
    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSASocketW(family: i32, kind: i32, protocol: i32, info: *const u8, group: u32, flags: u32) -> usize;
        fn connect(s: usize, addr: *const u8, len: i32) -> i32;
    }
    // std starts Winsock with its first socket
    static WINSOCK: ::std::sync::Once = ::std::sync::Once::new();
    WINSOCK.call_once(|| { let _ = ::std::net::UdpSocket::bind("127.0.0.1:0"); });
    let family = if a.is_ipv4() { 2 } else { 23 };
    // WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT, as std makes its sockets
    let raw = unsafe { WSASocketW(family, 1, 6, ::std::ptr::null(), 0, 0x81) };
    if raw == usize::MAX { return Err(::std::io::Error::last_os_error()); }
    let st = unsafe { ::std::net::TcpStream::from_raw_socket(raw as _) };
    st.set_nonblocking(true)?;
    let (addr, len) = pruv_ev_sockaddr(a, family);
    let refused = unsafe { connect(st.as_raw_socket() as usize, addr.as_ptr(), len as i32) } != 0 && ::std::io::Error::last_os_error().kind() != ::std::io::ErrorKind::WouldBlock;
    Ok((st, refused))
}
#[cfg(not(any(unix,windows)))]
fn pruv_ev_dial(_a: &::std::net::SocketAddr) -> ::std::io::Result<(::std::net::TcpStream, bool)> { Err(::std::io::ErrorKind::Unsupported.into()) }
#[allow(dead_code)]
fn pruv_ev_connect(mut l: pruv_Loop, ip: &str, port: i64) -> pruv_Loop {
    let Some(i) = pruv_ev_new_slot(&mut l) else { return l; };
    let addr = ip.parse::<::std::net::IpAddr>().ok().filter(|_| (1..=65535).contains(&port));
    let Some(addr) = addr else { pruv_ev_fail(&mut l, 1); return l; };
    let Ok((st, refused)) = pruv_ev_dial(&::std::net::SocketAddr::new(addr, port as u16)) else { pruv_ev_fail(&mut l, 2); return l; };
    let mut q = PruvEvQueue::default();
    if refused { q.err = 2; } else { q.wake = 1; }
    l.shared.state.lock().unwrap()[i] = q;
    pruv_ev_filled(&mut l, i, 1, PruvEvResource::Socket(st, None));
    l
}
// what the poll said about a connecting socket: connected, failed, or nothing yet (a failed connect is writable
// and has no peer)
fn pruv_ev_connected(st: &::std::net::TcpStream, revents: i16, s: &mut PruvEvQueue) {
    match (st.take_error(), st.peer_addr()) {
        (Ok(None), Ok(_)) if !pruv_net_self(st) => { let _ = st.set_nodelay(true); s.wake = 2; }
        (Ok(None), Err(_)) if revents & pruv_ev_os::POLLOUT == 0 => {}
        _ => { s.wake = 0; s.err = 2; }
    }
}

// The signal slots: what each wants (1 interrupt, 2 terminate, 4 hang-up) and the write end of its socket pair
struct PruvEvSigTable { slots: Vec<(u64, i64, ::std::net::TcpStream)>, next: u64, old: [Option<PruvEvSigAction>; 3] }
static PRUV_EV_SIGNALS: ::std::sync::Mutex<PruvEvSigTable> = ::std::sync::Mutex::new(PruvEvSigTable { slots: Vec::new(), next: 0, old: [None, None, None] });
// one byte to every slot that wants the signal; true when one took it
fn pruv_ev_deliver(n: u8) -> bool {
    let t = PRUV_EV_SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
    let mut taken = false;
    for (_, set, w) in &t.slots {
        if set & n as i64 != 0 && ::std::io::Write::write(&mut &*w, &[n]).is_ok() { taken = true; }
    }
    taken
}
struct PruvEvSignals { read: ::std::net::TcpStream, id: u64 }
impl Drop for PruvEvSignals {
    fn drop(&mut self) {
        let mut t = PRUV_EV_SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
        t.slots.retain(|s| s.0 != self.id);
        pruv_ev_sig_handlers(&mut t);
    }
}
// a struct sigaction is only kept and given back; 512 bytes hold it on every target
#[cfg(unix)]
#[derive(Clone, Copy)] #[repr(C, align(16))] struct PruvEvSigAction([u8; 512]);
#[cfg(not(unix))]
#[derive(Clone, Copy)] struct PruvEvSigAction;
#[cfg(unix)]
static PRUV_EV_SIG_PIPE: ::std::sync::atomic::AtomicI32 = ::std::sync::atomic::AtomicI32::new(-1);
// the handler does nothing but write the signal's byte, and keeps errno
#[cfg(unix)]
extern "C" fn pruv_ev_on_signal(sig: i32) {
    unsafe extern "C" {
        fn write(fd: i32, buf: *const u8, n: usize) -> isize;
        #[cfg(any(target_os="linux",target_os="dragonfly"))]
        #[link_name = "__errno_location"] fn errno() -> *mut i32;
        #[cfg(any(target_vendor="apple",target_os="freebsd"))]
        #[link_name = "__error"] fn errno() -> *mut i32;
        #[cfg(any(target_os="android",target_os="netbsd",target_os="openbsd"))]
        #[link_name = "__errno"] fn errno() -> *mut i32;
        #[cfg(any(target_os="solaris",target_os="illumos"))]
        #[link_name = "___errno"] fn errno() -> *mut i32;
    }
    let n: u8 = match sig { 2 => 1, 15 => 2, _ => 4 };
    unsafe {
        let saved = *errno();
        write(PRUV_EV_SIG_PIPE.load(::std::sync::atomic::Ordering::SeqCst), &n, 1);
        *errno() = saved;
    }
}
// a handler is installed while some slot wants its signal; the earlier action comes back after. false: refused
#[cfg(unix)]
fn pruv_ev_sig_handlers(t: &mut PruvEvSigTable) -> bool {
    unsafe extern "C" {
        fn sigaction(sig: i32, new: *const PruvEvSigAction, old: *mut PruvEvSigAction) -> i32;
        fn signal(sig: i32, handler: usize) -> usize;
    }
    let wanted = t.slots.iter().fold(0, |w, s| w | s.1);
    for (at, (bit, sig)) in [(1i64, 2i32), (2, 15), (4, 1)].into_iter().enumerate() {
        if wanted & bit != 0 && t.old[at].is_none() {
            let mut old = PruvEvSigAction([0; 512]);
            if unsafe { sigaction(sig, ::std::ptr::null(), &mut old) } != 0 { return false; }
            if unsafe { signal(sig, pruv_ev_on_signal as *const () as usize) } == usize::MAX { return false; }
            t.old[at] = Some(old);
        } else if wanted & bit == 0 {
            if let Some(old) = t.old[at].take() { unsafe { sigaction(sig, &old, ::std::ptr::null_mut()); } }
        }
    }
    true
}
// the process-wide pipe of the handler and the thread that hands its bytes to the slots, made once
#[cfg(unix)]
fn pruv_ev_sig_start() -> bool {
    static STARTED: ::std::sync::OnceLock<bool> = ::std::sync::OnceLock::new();
    *STARTED.get_or_init(|| {
        let Ok((mut r, w)) = ::std::os::unix::net::UnixStream::pair() else { return false; };
        if w.set_nonblocking(true).is_err() { return false; }
        let dispatch = move || {
            let mut b = [0u8; 64];
            loop {
                match ::std::io::Read::read(&mut r, &mut b) {
                    Ok(n) if n > 0 => for &x in &b[..n] { pruv_ev_deliver(x); },
                    Err(e) if e.kind() == ::std::io::ErrorKind::Interrupted => {}
                    _ => return,
                }
            }
        };
        if ::std::thread::Builder::new().spawn(dispatch).is_err() { return false; }
        PRUV_EV_SIG_PIPE.store(::std::os::unix::io::IntoRawFd::into_raw_fd(w), ::std::sync::atomic::Ordering::SeqCst);
        true
    })
}
#[cfg(unix)]
fn pruv_ev_sig_pair() -> ::std::io::Result<(::std::net::TcpStream, ::std::net::TcpStream)> {
    use ::std::os::unix::io::{AsRawFd, OwnedFd};
    let (a, b) = ::std::os::unix::net::UnixStream::pair()?;
    pruv_unix::quiet(b.as_raw_fd());
    Ok((::std::net::TcpStream::from(OwnedFd::from(a)), ::std::net::TcpStream::from(OwnedFd::from(b))))
}
// Windows: Ctrl-C is the interrupt and the console close the termination; there is no hang-up. The handler runs on a
// thread of its own
#[cfg(windows)]
unsafe extern "system" fn pruv_ev_on_console(kind: u32) -> i32 {
    let n = match kind { 0 => 1u8, 2 => 2, _ => return 0 };
    if !pruv_ev_deliver(n) { return 0; }
    // the process ends when a close handler returns: the program keeps its time until it leaves
    if kind == 2 { loop { ::std::thread::sleep(::std::time::Duration::from_secs(1)); } }
    1
}
#[cfg(windows)]
fn pruv_ev_sig_start() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" { fn SetConsoleCtrlHandler(f: unsafe extern "system" fn(u32) -> i32, add: i32) -> i32; }
    static STARTED: ::std::sync::OnceLock<bool> = ::std::sync::OnceLock::new();
    *STARTED.get_or_init(|| pruv_ev_pin() && unsafe { SetConsoleCtrlHandler(pruv_ev_on_console, 1) } != 0)
}
#[cfg(windows)]
fn pruv_ev_sig_handlers(_t: &mut PruvEvSigTable) -> bool { true }
#[cfg(windows)]
fn pruv_ev_sig_pair() -> ::std::io::Result<(::std::net::TcpStream, ::std::net::TcpStream)> { pruv_unix::pair() }
#[cfg(not(any(unix,windows)))]
fn pruv_ev_sig_start() -> bool { false }
#[cfg(not(any(unix,windows)))]
fn pruv_ev_sig_handlers(_t: &mut PruvEvSigTable) -> bool { true }
#[cfg(not(any(unix,windows)))]
fn pruv_ev_sig_pair() -> ::std::io::Result<(::std::net::TcpStream, ::std::net::TcpStream)> { Err(::std::io::ErrorKind::Unsupported.into()) }
fn pruv_ev_signal_slot(set: i64) -> Option<PruvEvSignals> {
    if !pruv_ev_sig_start() { return None; }
    let (read, write) = pruv_ev_sig_pair().ok()?;
    read.set_nonblocking(true).ok()?;
    write.set_nonblocking(true).ok()?;
    let mut t = PRUV_EV_SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
    t.next += 1;
    let id = t.next;
    t.slots.push((id, set, write));
    let ok = pruv_ev_sig_handlers(&mut t);
    drop(t);
    let s = PruvEvSignals { read, id };
    // a refused handler: dropping the slot takes its entry out again
    ok.then_some(s)
}
#[allow(dead_code)]
fn pruv_ev_add_signals(mut l: pruv_Loop, set: i64) -> pruv_Loop {
    let Some(i) = pruv_ev_new_slot(&mut l) else { return l; };
    if !(1..=7).contains(&set) { pruv_ev_fail(&mut l, 1); return l; }
    let Some(s) = pruv_ev_signal_slot(set) else { pruv_ev_fail(&mut l, 2); return l; };
    l.shared.state.lock().unwrap()[i] = PruvEvQueue::default();
    pruv_ev_filled(&mut l, i, 1, PruvEvResource::Signals(s));
    l
}

// the descriptors of these slots join the poll array; true when a slot is fed by a thread
fn pruv_ev_collect_wake(l: &mut pruv_Loop, q: &[PruvEvQueue]) -> bool {
    use pruv_ev_os::{raw, POLLIN, POLLOUT};
    let mut fed = false;
    for i in 0..l.top {
        if l.public[i].failed { continue; }
        let x = &q[i];
        let (fd, events) = match &l.slots[i] {
            PruvEvResource::Socket(s, _) if x.wake == 1 => (raw(s), POLLOUT),
            PruvEvResource::Signals(g) if x.err == 0 && !x.paused && x.bytes[0].len() < PRUV_EV_READ_CAP => (raw(&g.read), POLLIN),
            #[cfg(any(unix,windows))]
            PruvEvResource::Stop(s) if x.wake == 0 && !x.reported => (raw(&s.watch), POLLIN),
            PruvEvResource::Lookup(_) => { fed |= x.err == 0 && !x.ended[0]; continue; }
            _ => continue,
        };
        pruv_ev_poll_for(l, (i, 0), fd, events);
    }
    fed
}
// true when the poll result belonged to a connect or a stop flag
fn pruv_ev_woke(slot: &PruvEvResource, revents: i16, s: &mut PruvEvQueue) -> bool {
    match slot {
        PruvEvResource::Socket(st, _) if s.wake == 1 => pruv_ev_connected(st, revents, s),
        PruvEvResource::Stop(stop) => if (stop.set)() { s.wake = 3; }
        _ => return false,
    }
    true
}
fn pruv_ev_wake_kind(l: &pruv_Loop, i: usize, s: &PruvEvQueue) -> i64 {
    match s.wake { 2 => 6, 3 => 7, _ => pruv_ev_slot_kind(l, i, s) }
}
fn pruv_ev_wake_reported(l: &mut pruv_Loop, s: &mut PruvEvQueue, i: usize, kind: i64) {
    if kind == 6 && s.wake == 2 { s.wake = 0; l.public[i].open = true; }
    if kind == 7 { s.wake = 0; s.reported = true; }
}
