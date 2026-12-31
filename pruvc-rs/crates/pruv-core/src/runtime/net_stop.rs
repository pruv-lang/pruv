// Runtime of net_connect_for / net_accept_for (SPEC 6m): a socket whose waits
// also end on a time limit or a ::pruv_fs::Cancel. Emitted only for a program
// that uses one of the two operations.
#[allow(dead_code, unused_imports, non_snake_case)]
mod pruv_net_stop {
    use super::pruv_clock::Instant;
    use super::{pruv_Listener, pruv_Socket};
    use super::{pruv_g6_repr, pruv_net_bad_host, pruv_net_failed, pruv_net_self, pruv_net_timed_out};
    use ::std::{
        io,
        net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs},
        option::Option::{self, None, Some},
        result::Result::{self, Err, Ok},
        sync::{Arc, Mutex},
        time::Duration,
    };

    //@polling
    //@handles

    #[cfg(windows)]
    mod events {
        use ::std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
        #[repr(C)]
        pub(super) struct Seen {
            pub(super) events: i32,
            pub(super) errors: [i32; 10],
        }
        pub(super) const READ: i32 = 1;
        pub(super) const WRITE: i32 = 2;
        pub(super) const ACCEPT: i32 = 8;
        pub(super) const CONNECT: i32 = 16;
        pub(super) const CLOSE: i32 = 32;
        #[link(name = "ws2_32")]
        unsafe extern "system" {
            pub(super) fn WSAEventSelect(socket: usize, event: RawHandle, events: i32) -> i32;
            pub(super) fn WSAEnumNetworkEvents(socket: usize, event: RawHandle, seen: *mut Seen) -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateEventW(security: *const u8, manual: i32, set: i32, name: *const u16) -> RawHandle;
        }
        pub(super) fn new() -> ::std::io::Result<OwnedHandle> {
            // unnamed, non-inheritable, manual reset, initially clear
            let raw = unsafe { CreateEventW(::std::ptr::null(), 1, 0, ::std::ptr::null()) };
            if raw.is_null() {
                return ::std::result::Result::Err(::std::io::Error::last_os_error());
            }
            ::std::result::Result::Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
        }
    }

    pub(super) struct Stop {
        flag: ::pruv_fs::Cancel,
        // net_set_timeout: the longest wait of one read or write call
        pub(super) limit: Option<Duration>,
        #[cfg(windows)]
        event: ::std::os::windows::io::OwnedHandle,
    }

    // The only error with a payload: OS errors carry none.
    fn stopped() -> io::Error {
        io::Error::new(io::ErrorKind::Other, "cancelled")
    }

    pub(super) fn code(e: &io::Error, plain: i64) -> i64 {
        if e.kind() == io::ErrorKind::Other && e.get_ref().is_some() {
            7
        } else if pruv_net_timed_out(e) {
            6
        } else {
            plain
        }
    }

    // Ok means "try the operation again". The flag wins over the deadline.
    #[cfg(unix)]
    fn ready(flag: &::pruv_fs::Cancel, fd: i32, events: i16, deadline: Option<Instant>) -> io::Result<()> {
        let wake = ::pruv_fs::cancel_wake_fd(flag)?;
        let mut fds = [
            polling::Fd { fd, events, revents: 0 },
            polling::Fd { fd: wake, events: 1, revents: 0 },
        ];
        let got = polling::wait(&mut fds, deadline);
        if ::pruv_fs::cancelled(flag) {
            return Err(stopped());
        }
        match got {
            Ok(true) => Ok(()),
            Ok(false) => Err(io::ErrorKind::TimedOut.into()),
            Err(_) => Err(io::ErrorKind::Other.into()),
        }
    }

    #[cfg(windows)]
    fn ready(flag: &::pruv_fs::Cancel, handle: ::std::os::windows::io::RawHandle, deadline: Option<Instant>) -> io::Result<()> {
        let wake = ::pruv_fs::cancel_wake_handle(flag)?;
        let got = wait_handles(&[wake, handle], deadline, 3);
        if ::pruv_fs::cancelled(flag) {
            return Err(stopped());
        }
        match got {
            Ok(_) => Ok(()),
            // wait_handles reports an expired deadline as 7
            Err(7) => Err(io::ErrorKind::TimedOut.into()),
            Err(_) => Err(io::ErrorKind::Other.into()),
        }
    }

    // Waits for the socket and returns what happened on it.
    #[cfg(windows)]
    fn network(
        flag: &::pruv_fs::Cancel,
        socket: ::std::os::windows::io::RawSocket,
        event: &::std::os::windows::io::OwnedHandle,
        deadline: Option<Instant>,
    ) -> io::Result<events::Seen> {
        use ::std::os::windows::io::AsRawHandle;
        ready(flag, event.as_raw_handle(), deadline)?;
        let mut seen = events::Seen { events: 0, errors: [0; 10] };
        // also resets the event
        if unsafe { events::WSAEnumNetworkEvents(socket as usize, event.as_raw_handle(), &mut seen) } != 0 {
            return Err(io::ErrorKind::Other.into());
        }
        Ok(seen)
    }

    // The stream of a read or write: a plain socket blocks in the call, a
    // socket with a Stop is non-blocking and waits here.
    pub(super) struct Io<'a> {
        pub(super) st: &'a mut TcpStream,
        pub(super) stop: Option<&'a Stop>,
    }

    impl Io<'_> {
        #[cfg_attr(windows, allow(unused_variables))]
        fn run(&mut self, writing: bool, mut call: impl FnMut(&mut TcpStream) -> io::Result<usize>) -> io::Result<usize> {
            let Some(stop) = self.stop else {
                return call(self.st);
            };
            // one limit per call: it starts at the first wait, so wakeups
            // that move no byte do not extend it
            let mut until: Option<Option<Instant>> = None;
            loop {
                if ::pruv_fs::cancelled(&stop.flag) {
                    return Err(stopped());
                }
                match call(self.st) {
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    done => return done,
                }
                let deadline = *until.get_or_insert_with(|| stop.limit.map(|t| Instant::now() + t));
                #[cfg(unix)]
                ready(
                    &stop.flag,
                    ::std::os::fd::AsRawFd::as_raw_fd(&*self.st),
                    if writing { 4 } else { 1 },
                    deadline,
                )?;
                #[cfg(windows)]
                network(
                    &stop.flag,
                    ::std::os::windows::io::AsRawSocket::as_raw_socket(&*self.st),
                    &stop.event,
                    deadline,
                )?;
            }
        }
    }

    impl io::Read for Io<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.run(false, |st| io::Read::read(st, buf))
        }
    }

    impl io::Write for Io<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.run(true, |st| io::Write::write(st, buf))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    // Back to a plain blocking socket; the event loop then switches it to non-blocking itself.
    fn blocking(socket: &TcpStream) -> bool {
        #[cfg(windows)]
        {
            use ::std::os::windows::io::AsRawSocket;
            // the event selection must go first, or the socket stays non-blocking
            if unsafe { events::WSAEventSelect(socket.as_raw_socket() as usize, ::std::ptr::null_mut(), 0) } != 0 {
                return false;
            }
        }
        socket.set_nonblocking(false).is_ok()
    }

    pub(super) fn release(stop: Stop, socket: &TcpStream) -> bool {
        blocking(socket) && socket.set_write_timeout(stop.limit).is_ok()
    }

    fn open(stream: TcpStream, stop: Stop) -> pruv_Socket {
        let _ = stream.set_nodelay(true);
        pruv_Socket {
            stream: Some(stream),
            error: 0,
            write_open: true,
            eof: false,
            buf: ::std::vec::Vec::new(),
            stop: Some(::std::boxed::Box::new(stop)),
        }
    }

    // The addresses of a host name. getaddrinfo cannot be interrupted, so it
    // runs on its own thread; a caller that stops waiting leaves it to finish.
    fn resolve(flag: &::pruv_fs::Cancel, host: &str, port: u16, deadline: Option<Instant>) -> Result<::std::vec::Vec<SocketAddr>, i64> {
        // a test's own address list, so that no test depends on what a name resolves to
        //@hook connect_list if host.contains(',') { return Ok(host.split(',').filter_map(|a| a.parse().ok()).map(|a: IpAddr| SocketAddr::new(a, port)).collect()); }
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        let found: Arc<Mutex<Option<::std::vec::Vec<SocketAddr>>>> = Arc::default();
        let out = found.clone();
        let name = host.to_owned();
        // dropping the write end is the signal: no write can raise SIGPIPE
        #[cfg(unix)]
        let (done, ended) = ::std::os::unix::net::UnixStream::pair().map_err(|_| 2i64)?;
        #[cfg(windows)]
        if !::pruv_fs::pin_code(resolve as *const ()) {
            return Err(2);
        }
        let thread = ::std::thread::Builder::new()
            .name("pruv-resolve".into())
            .spawn(move || {
                let got = (name.as_str(), port).to_socket_addrs().ok().map(|a| a.collect());
                *out.lock().unwrap_or_else(|e| e.into_inner()) = got;
                #[cfg(unix)]
                drop(done);
            })
            .map_err(|_| 2i64)?;
        #[cfg(unix)]
        let waited = ready(flag, ::std::os::fd::AsRawFd::as_raw_fd(&ended), 1, deadline);
        #[cfg(windows)]
        let waited = ready(flag, ::std::os::windows::io::AsRawHandle::as_raw_handle(&thread), deadline);
        waited.map_err(|e| code(&e, 2))?;
        drop(thread);
        let got = found.lock().unwrap_or_else(|e| e.into_inner()).take();
        got.ok_or(2)
    }

    // One address: Ok(None) means it refused, so the next one is tried; 6 means
    // `deadline` passed.
    #[cfg(unix)]
    fn attempt(flag: &::pruv_fs::Cancel, addr: &SocketAddr, deadline: Option<Instant>) -> Result<Option<pruv_Socket>, i64> {
        let Ok(stream) = ::pruv_fs::connect_start(addr) else {
            return Ok(None);
        };
        ready(flag, ::std::os::fd::AsRawFd::as_raw_fd(&stream), 4, deadline).map_err(|e| code(&e, 2))?;
        if !matches!(stream.take_error(), Ok(None)) || pruv_net_self(&stream) {
            return Ok(None);
        }
        Ok(Some(open(stream, Stop { flag: ::pruv_fs::share_cancel(flag), limit: None })))
    }

    #[cfg(windows)]
    fn attempt(flag: &::pruv_fs::Cancel, addr: &SocketAddr, deadline: Option<Instant>) -> Result<Option<pruv_Socket>, i64> {
        use ::std::os::windows::io::{AsRawHandle, AsRawSocket};
        let event = events::new().map_err(|_| 2i64)?;
        let interest = events::CONNECT | events::READ | events::WRITE | events::CLOSE;
        let Ok(stream) = ::pruv_fs::connect_start(addr, event.as_raw_handle(), interest) else {
            return Ok(None);
        };
        loop {
            let seen = network(flag, stream.as_raw_socket(), &event, deadline).map_err(|e| code(&e, 2))?;
            if seen.events & events::CONNECT != 0 {
                if seen.errors[4] != 0 || pruv_net_self(&stream) {
                    return Ok(None);
                }
                break;
            }
        }
        Ok(Some(open(stream, Stop { flag: ::pruv_fs::share_cancel(flag), limit: None, event })))
    }

    fn deadline(timeout_ms: i64) -> Option<Instant> {
        if timeout_ms < -1 || timeout_ms > 86400000 {
            pruv_g6_repr("timeout");
        }
        (timeout_ms >= 0).then(|| Instant::now() + Duration::from_millis(timeout_ms as u64))
    }

    // As Node's autoSelectFamily: the two families take turns, starting with that
    // of the first address, and an address is tried once.
    fn in_turn(found: ::std::vec::Vec<SocketAddr>) -> ::std::vec::Vec<SocketAddr> {
        let v6 = found.first().is_some_and(SocketAddr::is_ipv6);
        let mut same = ::std::vec::Vec::new();
        let mut other = ::std::vec::Vec::new();
        for addr in found {
            let family = if addr.is_ipv6() == v6 { &mut same } else { &mut other };
            if !family.contains(&addr) {
                family.push(addr);
            }
        }
        let count = same.len() + other.len();
        let (mut same, mut other) = (same.into_iter(), other.into_iter());
        let mut order = ::std::vec::Vec::with_capacity(count);
        while order.len() < count {
            order.extend(same.next());
            order.extend(other.next());
        }
        order
    }

    // Node's autoSelectFamilyAttemptTimeout: an address before the last one gets
    // this long, then it is dropped for the next one.
    const ATTEMPT: Duration = Duration::from_millis(500);

    fn connect(flag: &::pruv_fs::Cancel, host: &str, port: u16, deadline: Option<Instant>) -> Result<pruv_Socket, i64> {
        let mut addrs = in_turn(resolve(flag, host, port, deadline)?).into_iter().peekable();
        while let Some(addr) = addrs.next() {
            if ::pruv_fs::cancelled(flag) {
                return Err(7);
            }
            if deadline.is_some_and(|at| Instant::now() >= at) {
                return Err(6);
            }
            let mut until = deadline;
            if addrs.peek().is_some() {
                let next = Instant::now() + ATTEMPT;
                until = Some(deadline.map_or(next, |at| at.min(next)));
            }
            match attempt(flag, &addr, until) {
                Ok(Some(socket)) => return Ok(socket),
                Ok(None) => {}
                Err(6) if until != deadline => {}
                Err(code) => return Err(code),
            }
        }
        Err(2)
    }

    pub(super) fn pruv_net_connect_for(host: &str, port: i64, timeout_ms: i64, flag: &::pruv_fs::Cancel) -> pruv_Socket {
        if port < 1 || port > 65535 {
            pruv_g6_repr("port");
        }
        let deadline = deadline(timeout_ms);
        if pruv_net_bad_host(host) {
            return pruv_net_failed(1);
        }
        if ::pruv_fs::cancelled(flag) {
            return pruv_net_failed(7);
        }
        // only the caller's check above moves a fixture's count
        let flag = ::pruv_fs::share_cancel(flag);
        match connect(&flag, host, port as u16, deadline) {
            Ok(socket) => socket,
            Err(code) => pruv_net_failed(code),
        }
    }

    // The listener is non-blocking here (on Windows, also selecting `event`).
    fn take(
        flag: &::pruv_fs::Cancel,
        listener: &::std::net::TcpListener,
        #[cfg(windows)] event: &::std::os::windows::io::OwnedHandle,
        deadline: Option<Instant>,
    ) -> Result<TcpStream, i64> {
        loop {
            match listener.accept() {
                Ok((stream, _)) => return Ok(stream),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    #[cfg(unix)]
                    ready(flag, ::std::os::fd::AsRawFd::as_raw_fd(listener), 1, deadline).map_err(|e| code(&e, 5))?;
                    #[cfg(windows)]
                    network(flag, ::std::os::windows::io::AsRawSocket::as_raw_socket(listener), event, deadline)
                        .map_err(|e| code(&e, 5))?;
                }
                Err(_) => return Err(5),
            }
        }
    }

    #[cfg(unix)]
    fn accept(flag: &::pruv_fs::Cancel, listener: &::std::net::TcpListener, deadline: Option<Instant>) -> Result<pruv_Socket, i64> {
        listener.set_nonblocking(true).map_err(|_| 5i64)?;
        let got = take(flag, listener, deadline);
        // net_accept expects a blocking listener
        let restored = listener.set_nonblocking(false);
        let stream = got?;
        // macOS hands the listener's mode to the new socket, Linux does not
        restored.and_then(|()| stream.set_nonblocking(true)).map_err(|_| 5i64)?;
        Ok(open(stream, Stop { flag: ::pruv_fs::share_cancel(flag), limit: None }))
    }

    #[cfg(windows)]
    fn accept(flag: &::pruv_fs::Cancel, listener: &::std::net::TcpListener, deadline: Option<Instant>) -> Result<pruv_Socket, i64> {
        use ::std::os::windows::io::{AsRawHandle, AsRawSocket};
        let select = |socket: u64, event: &::std::os::windows::io::OwnedHandle, interest: i32| unsafe {
            events::WSAEventSelect(socket as usize, event.as_raw_handle(), interest) == 0
        };
        let waiting = events::new().map_err(|_| 5i64)?;
        if !select(listener.as_raw_socket(), &waiting, events::ACCEPT) {
            return Err(5);
        }
        let got = take(flag, listener, &waiting, deadline);
        let restored = unsafe {
            events::WSAEventSelect(listener.as_raw_socket() as usize, ::std::ptr::null_mut(), 0) == 0
        } && listener.set_nonblocking(false).is_ok();
        let stream = got?;
        // the new socket inherits the listener's selection: give it its own
        let event = events::new().map_err(|_| 5i64)?;
        if !restored || !select(stream.as_raw_socket(), &event, events::READ | events::WRITE | events::CLOSE) {
            return Err(5);
        }
        Ok(open(stream, Stop { flag: ::pruv_fs::share_cancel(flag), limit: None, event }))
    }

    pub(super) fn pruv_net_accept_for(l: &pruv_Listener, timeout_ms: i64, flag: &::pruv_fs::Cancel) -> pruv_Socket {
        let deadline = deadline(timeout_ms);
        let Some(listener) = l.listener.as_ref() else {
            return pruv_net_failed(5);
        };
        if ::pruv_fs::cancelled(flag) {
            return pruv_net_failed(7);
        }
        let flag = ::pruv_fs::share_cancel(flag);
        match accept(&flag, listener, deadline) {
            Ok(socket) => socket,
            Err(code) => pruv_net_failed(code),
        }
    }
}
use self::pruv_net_stop::{pruv_net_accept_for, pruv_net_connect_for};
