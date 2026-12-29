// Runtime of net_listen_unix and net_connect_unix (SPEC R-6m-5) and of ev_peer_uid (R-6n-9). On Unix the socket is
// held in the TCP handle types: read, write, shutdown, timeouts and non-blocking mode are the same system calls; only
// accept differs. Windows (named pipes) has its own `pruv_unix` in pipe_win.rs.
#[cfg(unix)]
#[allow(dead_code)]
mod pruv_unix {
    use ::std::io;
    use ::std::net::{TcpListener, TcpStream};
    use ::std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
    use ::std::os::unix::net::{UnixListener, UnixStream};
    #[cfg(any(target_os="linux",target_os="android"))]
    #[repr(C)] struct SockAddrUn { family: u16, path: [u8; 108] }
    #[cfg(not(any(target_os="linux",target_os="android")))]
    #[repr(C)] struct SockAddrUn { len: u8, family: u8, path: [u8; 104] }
    unsafe extern "C" {
        fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
        fn bind(fd: i32, addr: *const SockAddrUn, len: u32) -> i32;
        fn listen(fd: i32, backlog: i32) -> i32;
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
    }
    // accepted sockets inherit it: a write to a closed peer is an error, never a SIGPIPE death (LLVM main keeps SIGPIPE)
    #[cfg(target_vendor="apple")]
    pub fn quiet(fd: i32) {
        unsafe extern "C" { fn setsockopt(fd: i32, level: i32, name: i32, value: *const i32, len: u32) -> i32; }
        unsafe { setsockopt(fd, 0xffff, 0x1022, &1i32, 4); } // SOL_SOCKET, SO_NOSIGPIPE
    }
    #[cfg(not(target_vendor="apple"))]
    pub fn quiet(_fd: i32) {}
    // bind, set the mode, then listen: nobody can connect before the permission bits are in place
    pub fn listen_at(path: &str, mode: u32) -> io::Result<TcpListener> {
        let mut addr: SockAddrUn = unsafe { ::std::mem::zeroed() };
        if path.len() >= addr.path.len() { return Err(io::ErrorKind::InvalidInput.into()); }
        addr.path[..path.len()].copy_from_slice(path.as_bytes());
        addr.family = 1; // AF_UNIX
        #[cfg(not(any(target_os="linux",target_os="android")))]
        { addr.len = ::std::mem::size_of::<SockAddrUn>() as u8; }
        let raw = unsafe { socket(1, 1, 0) }; // SOCK_STREAM
        if raw < 0 { return Err(io::Error::last_os_error()); }
        let fd: OwnedFd = unsafe { OwnedFd::from_raw_fd(raw) };
        unsafe { fcntl(raw, 2, 1i32); } // F_SETFD FD_CLOEXEC
        quiet(raw);
        if unsafe { bind(raw, &addr, ::std::mem::size_of::<SockAddrUn>() as u32) } != 0 { return Err(io::Error::last_os_error()); }
        let set = ::std::fs::set_permissions(path, ::std::os::unix::fs::PermissionsExt::from_mode(mode));
        let ready = set.and_then(|()| if unsafe { listen(raw, 128) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) });
        if let Err(e) = ready { let _ = ::std::fs::remove_file(path); return Err(e); }
        Ok(TcpListener::from(fd))
    }
    pub fn connect_at(path: &str) -> io::Result<TcpStream> { Ok(TcpStream::from(OwnedFd::from(UnixStream::connect(path)?))) }
    // std reads an internet address of a TCP handle and refuses a Unix one
    pub fn accept(l: &TcpListener) -> io::Result<TcpStream> {
        if l.local_addr().is_ok() { return l.accept().map(|(s, _)| s); }
        let u = ::std::mem::ManuallyDrop::new(unsafe { UnixListener::from_raw_fd(l.as_raw_fd()) });
        u.accept().map(|(s, _)| TcpStream::from(OwnedFd::from(s)))
    }
    pub fn closing(_s: &TcpStream) {}
    pub fn lclosing(_l: &TcpListener) {}
    // -1: a TCP socket, or a system that does not say
    pub fn peer_uid(s: &TcpStream) -> i64 {
        if s.local_addr().is_ok() { return -1; }
        uid_of(s.as_raw_fd())
    }
    #[cfg(all(any(target_os="linux",target_os="android"),any(target_arch="x86_64",target_arch="x86",target_arch="aarch64",target_arch="arm",target_arch="riscv64")))]
    fn uid_of(fd: i32) -> i64 {
        unsafe extern "C" { fn getsockopt(fd: i32, level: i32, name: i32, value: *mut u32, len: *mut u32) -> i32; }
        let mut cred = [0u32; 3]; let mut len = 12u32; // struct ucred { pid, uid, gid }
        if unsafe { getsockopt(fd, 1, 17, cred.as_mut_ptr(), &mut len) } != 0 || len != 12 || cred[1] == u32::MAX { return -1; }
        cred[1] as i64
    }
    #[cfg(any(target_os="macos",target_os="ios",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly"))]
    fn uid_of(fd: i32) -> i64 {
        unsafe extern "C" { fn getpeereid(fd: i32, uid: *mut u32, gid: *mut u32) -> i32; }
        let mut uid = 0u32; let mut gid = 0u32;
        if unsafe { getpeereid(fd, &mut uid, &mut gid) } != 0 { -1 } else { uid as i64 }
    }
    #[cfg(not(any(all(any(target_os="linux",target_os="android"),any(target_arch="x86_64",target_arch="x86",target_arch="aarch64",target_arch="arm",target_arch="riscv64")),target_os="macos",target_os="ios",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly")))]
    fn uid_of(_fd: i32) -> i64 { -1 }
}
#[cfg(not(any(unix,windows)))]
#[allow(dead_code)]
mod pruv_unix {
    use ::std::io;
    use ::std::net::{TcpListener, TcpStream};
    pub fn listen_at(_path: &str, _mode: u32) -> io::Result<TcpListener> { Err(io::ErrorKind::Unsupported.into()) }
    pub fn connect_at(_path: &str) -> io::Result<TcpStream> { Err(io::ErrorKind::Unsupported.into()) }
    pub fn accept(l: &TcpListener) -> io::Result<TcpStream> { l.accept().map(|(s, _)| s) }
    pub fn closing(_s: &TcpStream) {}
    pub fn lclosing(_l: &TcpListener) {}
    pub fn peer_uid(_s: &TcpStream) -> i64 { -1 }
}
#[allow(dead_code, non_camel_case_types)]
fn pruv_net_listen_unix(path: &str, mode: i64) -> pruv_Listener {
    if mode < 0 || mode > 511 { pruv_g6_repr("mode"); }
    if pruv_net_bad_host(path) { return pruv_net_lfailed(1); }
    match pruv_unix::listen_at(path, mode as u32) {
        Ok(l) => pruv_Listener { listener: Some(l), error: 0, port: 0 },
        Err(e) => pruv_net_lfailed(if e.kind() == ::std::io::ErrorKind::InvalidInput { 1 } else { 2 }),
    }
}
#[allow(dead_code, non_camel_case_types)]
fn pruv_net_connect_unix(path: &str) -> pruv_Socket {
    if pruv_net_bad_host(path) { return pruv_net_failed(1); }
    match pruv_unix::connect_at(path) {
        Ok(st) => { let mut s = pruv_net_failed(0); s.stream = Some(st); s.write_open = true; s }
        Err(e) => pruv_net_failed(if e.kind() == ::std::io::ErrorKind::InvalidInput { 1 } else { 2 }),
    }
}
