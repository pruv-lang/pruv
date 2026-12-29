// Runtime of net_write_some (SPEC 6m): one write that returns how many bytes it
// took and ends within the write timeout of net_set_timeout. Emitted only for a
// program that uses it.
#[allow(dead_code, unused_imports, unused_mut, non_snake_case)]
mod pruv_net_write {
    use super::{pruv_Socket, pruv_net_fail, pruv_net_timed_out};
    use ::std::{io, io::Write, net::TcpStream, time::Instant};

    //@polling

    // Linux and Windows end one blocking write within the write timeout, so there
    // this is the std write.
    #[cfg(any(target_os = "linux", windows))]
    fn once(st: &mut TcpStream, data: &[u8]) -> io::Result<usize> {
        st.write(data)
    }

    // macOS starts the timeout again after every partial send, so a blocking write
    // can run far past it, and it ignores MSG_DONTWAIT on a send. The socket is
    // switched for the call, and the only wait is for room, under one deadline.
    #[cfg(not(any(target_os = "linux", windows)))]
    fn once(st: &mut TcpStream, data: &[u8]) -> io::Result<usize> {
        let Some(limit) = st.write_timeout()? else {
            return st.write(data);
        };
        let deadline = Instant::now() + limit;
        st.set_nonblocking(true)?;
        let sent = send_before(st, data, deadline);
        st.set_nonblocking(false)?;
        sent
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    fn send_before(st: &mut TcpStream, data: &[u8], deadline: Instant) -> io::Result<usize> {
        const POLLOUT: i16 = 4;
        let fd = ::std::os::fd::AsRawFd::as_raw_fd(st);
        let mut room = [polling::Fd { fd, events: POLLOUT, revents: 0 }];
        loop {
            match st.write(data) {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                done => return done,
            }
            match polling::wait(&mut room, deadline) {
                Ok(true) => {}
                Ok(false) => return Err(io::ErrorKind::TimedOut.into()),
                Err(_) => return Err(io::ErrorKind::Other.into()),
            }
        }
    }

    pub(super) fn pruv_net_write_some(mut s: pruv_Socket, data: &[u8], n: &mut i64) -> pruv_Socket {
        *n = 0;
        if s.error != 0 { return s; }
        let mut forced: bool = false;
        //@hook write forced = true;
        let mut code: i64 = if forced { 4 } else { 0 };
        // at most 1 MiB a call, as net_read
        let data = &data[..data.len().min(1 << 20)];
        if code == 0 && !data.is_empty() {
            code = match s.stream.as_mut() {
                Some(st) => loop {
                    match once(st, data) {
                        // no progress is a failed write, as in write_all
                        Ok(0) => break 4,
                        Ok(k) => {
                            *n = k as i64;
                            break 0;
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => break if pruv_net_timed_out(&e) { 6 } else { 4 },
                    }
                },
                None => 4,
            };
        }
        if code != 0 { pruv_net_fail(&mut s, code); }
        s
    }
}
use self::pruv_net_write::pruv_net_write_some;
