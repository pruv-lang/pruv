// The Windows form of net_listen_unix and net_connect_unix: named pipes (`\\.\pipe\name`). A pipe handle cannot be
// polled with sockets, so each connection is relayed to a loopback socket pair by two threads and the socket end is
// what the program and the loop hold: every socket operation then applies unchanged, and a paused reader still pushes
// back through the socket buffers. A pipe has no half-close: `shutdown(Write)` is not seen by the other side until
// the connection is closed.
#[cfg(windows)]
#[allow(dead_code)]
mod pruv_unix {
    use ::std::collections::VecDeque;
    use ::std::io::{self, Read, Write};
    use ::std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
    use ::std::sync::{Arc, Condvar, Mutex};
    use ::std::sync::atomic::{AtomicBool, Ordering};
    use ::std::time::Duration;
    type H = *mut ::std::ffi::c_void;
    #[repr(C)] struct Overlapped { internal: usize, internal_high: usize, offset: u32, offset_high: u32, event: H }
    #[repr(C)] struct SecurityAttributes { length: u32, descriptor: H, inherit: i32 }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inp: u32, timeout: u32, sa: *const SecurityAttributes) -> H;
        fn ConnectNamedPipe(h: H, ov: *mut Overlapped) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, sa: H, disposition: u32, flags: u32, template: H) -> H;
        fn WaitNamedPipeW(name: *const u16, ms: u32) -> i32;
        fn ReadFile(h: H, buf: *mut u8, n: u32, done: *mut u32, ov: *mut Overlapped) -> i32;
        fn WriteFile(h: H, buf: *const u8, n: u32, done: *mut u32, ov: *mut Overlapped) -> i32;
        fn CreateEventW(attr: H, manual: i32, initial: i32, name: *const u16) -> H;
        fn SetEvent(h: H) -> i32;
        fn WaitForMultipleObjects(n: u32, handles: *const H, all: i32, ms: u32) -> u32;
        fn CancelIoEx(h: H, ov: *mut Overlapped) -> i32;
        fn GetOverlappedResult(h: H, ov: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        fn CloseHandle(h: H) -> i32;
        fn GetLastError() -> u32;
        fn LocalFree(p: H) -> H;
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(text: *const u16, revision: u32, sd: *mut H, size: *mut u32) -> i32;
    }
    struct Handle(usize);
    impl Handle {
        fn get(&self) -> H { self.0 as H }
        fn event() -> io::Result<Handle> {
            let h = unsafe { CreateEventW(::std::ptr::null_mut(), 1, 0, ::std::ptr::null()) };
            if h.is_null() { Err(io::Error::last_os_error()) } else { Ok(Handle(h as usize)) }
        }
    }
    impl Drop for Handle { fn drop(&mut self) { unsafe { CloseHandle(self.get()); } } }
    // one overlapped call, waited for together with `stop`; a set `stop` cancels it
    fn finish(h: &Handle, stop: &Handle, call: impl FnOnce(*mut Overlapped, *mut u32) -> i32) -> io::Result<usize> {
        let done_event = Handle::event()?;
        let mut ov = Overlapped { internal: 0, internal_high: 0, offset: 0, offset_high: 0, event: done_event.get() };
        let mut n = 0u32;
        if call(&mut ov, &mut n) == 0 {
            match unsafe { GetLastError() } {
                997 => { // ERROR_IO_PENDING
                    let both = [done_event.get(), stop.get()];
                    if unsafe { WaitForMultipleObjects(2, both.as_ptr(), 0, u32::MAX) } != 0 { unsafe { CancelIoEx(h.get(), &mut ov); } }
                    // waited out in every case: `ov` and the buffer stay alive until the call ends
                    if unsafe { GetOverlappedResult(h.get(), &mut ov, &mut n, 1) } == 0 { return Err(io::Error::last_os_error()); }
                }
                535 => {} // ERROR_PIPE_CONNECTED
                e => return Err(io::Error::from_raw_os_error(e as i32)),
            }
        }
        Ok(n as usize)
    }
    struct Link { pipe: Handle, stop: Handle, sent: (Mutex<bool>, Condvar), ended: AtomicBool }
    static LINKS: Mutex<Vec<(SocketAddr, SocketAddr, Arc<Link>)>> = Mutex::new(Vec::new());
    // a loopback socket pair; a stranger that reaches the one-time listener first is dropped
    pub fn pair() -> io::Result<(TcpStream, TcpStream)> {
        let l = TcpListener::bind("127.0.0.1:0")?;
        let near = TcpStream::connect(l.local_addr()?)?;
        let want = near.local_addr()?;
        loop {
            let (far, from) = l.accept()?;
            if from == want { let _ = near.set_nodelay(true); let _ = far.set_nodelay(true); return Ok((near, far)); }
        }
    }
    // the socket end of a connected pipe
    fn relay(pipe: Handle) -> io::Result<TcpStream> {
        let (near, far) = pair()?;
        let link = Arc::new(Link { pipe, stop: Handle::event()?, sent: (Mutex::new(false), Condvar::new()), ended: AtomicBool::new(false) });
        let key = (near.local_addr()?, near.peer_addr()?);
        let (mut from_pipe, to_pipe) = (far.try_clone()?, far);
        let a = link.clone();
        ::std::thread::Builder::new().spawn(move || {
            let mut buf = vec![0u8; 65536];
            loop {
                let got = finish(&a.pipe, &a.stop, |ov, n| unsafe { ReadFile(a.pipe.get(), buf.as_mut_ptr(), buf.len() as u32, n, ov) });
                match got { Ok(n) => if from_pipe.write_all(&buf[..n]).is_err() { break }, Err(_) => break } // 0 bytes: an empty write
            }
            a.ended.store(true, Ordering::SeqCst);
            let _ = from_pipe.shutdown(Shutdown::Write);
        })?;
        let b = link.clone();
        ::std::thread::Builder::new().spawn(move || {
            let mut buf = vec![0u8; 65536];
            let mut sock = to_pipe;
            'relay: loop {
                let n = match sock.read(&mut buf) { Ok(n) if n > 0 => n, Err(e) if e.kind() == io::ErrorKind::Interrupted => continue, _ => break };
                let mut off = 0;
                while off < n {
                    let put = finish(&b.pipe, &b.stop, |ov, done| unsafe { WriteFile(b.pipe.get(), buf[off..n].as_ptr(), (n - off) as u32, done, ov) });
                    match put {
                        Ok(k) if k > 0 => off += k,
                        // the other end left: what it sent first still arrives, so the socket stays up. Later writes are
                        // dropped, and one after its last byte was passed on fails the socket like a broken connection
                        _ => {
                            loop {
                                match sock.read(&mut buf) {
                                    Ok(n) if n > 0 => if b.ended.load(Ordering::SeqCst) { let _ = sock.shutdown(Shutdown::Both); break },
                                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                                    _ => break,
                                }
                            }
                            break 'relay
                        }
                    }
                }
            }
            *b.sent.0.lock().unwrap() = true;
            b.sent.1.notify_all();
        }).map_err(|e| { unsafe { SetEvent(link.stop.get()); } e })?;
        LINKS.lock().unwrap().push((key.0, key.1, link));
        Ok(near)
    }
    // before the program's end of a pipe connection is closed: what it wrote reaches the pipe (at most 5 s), then
    // the pipe is released. Other sockets are untouched
    pub fn closing(s: &TcpStream) {
        let Ok(a) = s.local_addr() else { return };
        let b = s.peer_addr().ok(); // a reset socket may no longer name its peer
        let link = {
            let mut links = LINKS.lock().unwrap();
            let Some(at) = links.iter().position(|x| x.0 == a && b.map_or(true, |b| x.1 == b)) else { return };
            links.swap_remove(at).2
        };
        let _ = s.shutdown(Shutdown::Write);
        let sent = link.sent.0.lock().unwrap();
        drop(link.sent.1.wait_timeout_while(sent, Duration::from_secs(5), |done| !*done).unwrap());
        unsafe { SetEvent(link.stop.get()); }
    }
    struct Gate { queue: Mutex<VecDeque<(TcpStream, TcpStream)>>, room: Condvar, stop: Handle }
    static GATES: Mutex<Vec<(SocketAddr, Arc<Gate>, Option<::std::thread::JoinHandle<()>>)>> = Mutex::new(Vec::new());
    fn wide(path: &str) -> io::Result<Vec<u16>> {
        if !path.to_ascii_lowercase().starts_with(r"\\.\pipe\") { return Err(io::ErrorKind::InvalidInput.into()); }
        Ok(path.encode_utf16().chain(Some(0)).collect())
    }
    // the owner alone, or also everyone when the mode gives others read or write
    fn instance(name: &[u16], mode: u32, first: bool) -> io::Result<Handle> {
        let text = if mode & 6 != 0 { "D:P(A;;GA;;;OW)(A;;GA;;;SY)(A;;0x12019b;;;WD)" } else { "D:P(A;;GA;;;OW)(A;;GA;;;SY)" };
        let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let mut sd: H = ::std::ptr::null_mut();
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(text.as_ptr(), 1, &mut sd, ::std::ptr::null_mut()) } == 0 { return Err(io::Error::last_os_error()); }
        let sa = SecurityAttributes { length: ::std::mem::size_of::<SecurityAttributes>() as u32, descriptor: sd, inherit: 0 };
        // PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED (| FILE_FLAG_FIRST_PIPE_INSTANCE), byte mode, PIPE_REJECT_REMOTE_CLIENTS
        let h = unsafe { CreateNamedPipeW(name.as_ptr(), 0x4000_0003 | if first { 0x0008_0000 } else { 0 }, 8, 255, 65536, 65536, 0, &sa) };
        let failed = if h as isize == -1 { Some(io::Error::last_os_error()) } else { None };
        unsafe { LocalFree(sd); }
        match failed { Some(e) => Err(e), None => Ok(Handle(h as usize)) }
    }
    // the listener the program holds is a loopback socket that only says that a connection waits in the queue
    pub fn listen_at(path: &str, mode: u32) -> io::Result<TcpListener> {
        let name = wide(path)?;
        let mut pipe = instance(&name, mode, true)?;
        let signal = TcpListener::bind("127.0.0.1:0")?;
        let addr = signal.local_addr()?;
        let gate = Arc::new(Gate { queue: Mutex::new(VecDeque::new()), room: Condvar::new(), stop: Handle::event()? });
        let g = gate.clone();
        let thread = ::std::thread::Builder::new().spawn(move || {
            let stopped = || unsafe { WaitForMultipleObjects(1, &g.stop.get(), 0, 0) } == 0;
            while !stopped() {
                let got = finish(&pipe, &g.stop, |ov, _| unsafe { ConnectNamedPipe(pipe.get(), ov) });
                if stopped() { break; }
                // the next instance exists before this one is served, so a client does not find the pipe busy
                let Ok(next) = instance(&name, mode, false) else { break };
                let done = ::std::mem::replace(&mut pipe, next);
                if got.is_err_and(|e| e.raw_os_error() != Some(232)) { continue; }
                let Ok(end) = relay(done) else { continue };
                let mut q = g.queue.lock().unwrap();
                let Ok(knock) = TcpStream::connect(addr) else { drop(q); closing(&end); continue };
                q.push_back((end, knock));
                while q.len() >= 64 && !stopped() { q = g.room.wait_timeout(q, Duration::from_millis(50)).unwrap().0; }
            }
        })?;
        GATES.lock().unwrap().push((addr, gate, Some(thread)));
        Ok(signal)
    }
    pub fn accept(l: &TcpListener) -> io::Result<TcpStream> {
        let addr = l.local_addr()?;
        let gate = GATES.lock().unwrap().iter().find(|x| x.0 == addr).map(|x| x.1.clone());
        let Some(gate) = gate else { return l.accept().map(|(s, _)| s) };
        loop {
            let _ = l.accept()?;
            // a stranger on the loopback finds the queue empty
            if let Some((end, _knock)) = gate.queue.lock().unwrap().pop_front() { gate.room.notify_all(); return Ok(end); }
        }
    }
    pub fn lclosing(l: &TcpListener) {
        let Ok(addr) = l.local_addr() else { return };
        let (gate, thread) = {
            let mut gates = GATES.lock().unwrap();
            let Some(at) = gates.iter().position(|x| x.0 == addr) else { return };
            let x = gates.swap_remove(at);
            (x.1, x.2)
        };
        unsafe { SetEvent(gate.stop.get()); }
        gate.room.notify_all();
        if let Some(t) = thread { let _ = t.join(); }
        let waiting: Vec<_> = gate.queue.lock().unwrap().drain(..).collect();
        for (end, _knock) in waiting { closing(&end); }
    }
    pub fn connect_at(path: &str) -> io::Result<TcpStream> {
        let name = wide(path)?;
        for _ in 0..3 {
            // GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION
            let h = unsafe { CreateFileW(name.as_ptr(), 0x8000_0102, 0, ::std::ptr::null_mut(), 3, 0x4011_0000, ::std::ptr::null_mut()) };
            if h as isize != -1 { return relay(Handle(h as usize)); }
            if unsafe { GetLastError() } != 231 { break; } // ERROR_PIPE_BUSY
            unsafe { WaitNamedPipeW(name.as_ptr(), 2000); }
        }
        Err(io::Error::last_os_error())
    }
    // Windows has no user id to report
    pub fn peer_uid(_s: &TcpStream) -> i64 { -1 }
}
// a socket or listener the program only drops releases its pipe too
#[cfg(windows)]
impl Drop for pruv_Socket { fn drop(&mut self) { if let Some(s) = self.stream.as_ref() { pruv_unix::closing(s); } } }
#[cfg(windows)]
impl Drop for pruv_Listener { fn drop(&mut self) { if let Some(l) = self.listener.as_ref() { pruv_unix::lclosing(l); } } }
