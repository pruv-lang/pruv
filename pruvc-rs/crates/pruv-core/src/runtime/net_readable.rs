// Runtime of net_readable (SPEC 6m): whether a read of the socket would return at
// once, asked with a zero wait. Emitted only for a program that uses it.
#[allow(dead_code, unused_imports, non_snake_case)]
mod pruv_net_readable {
    use super::pruv_Socket;
    use ::std::{io, net::TcpStream, time::Instant};

    //@polling

    #[cfg(unix)]
    fn now(st: &TcpStream) -> bool {
        const POLLIN: i16 = 1;
        let fd = ::std::os::fd::AsRawFd::as_raw_fd(st);
        let mut fds = [polling::Fd { fd, events: POLLIN, revents: 0 }];
        polling::peek(&mut fds).unwrap_or(true)
    }

    #[cfg(windows)]
    fn now(st: &TcpStream) -> bool {
        #[repr(C)]
        struct Fd { fd: usize, events: i16, revents: i16 }
        #[link(name = "ws2_32")]
        unsafe extern "system" {
            fn WSAPoll(fds: *mut Fd, n: u32, ms: i32) -> i32;
        }
        const POLLIN: i16 = 0x300;
        let fd = ::std::os::windows::io::AsRawSocket::as_raw_socket(st) as usize;
        let mut one = Fd { fd, events: POLLIN, revents: 0 };
        // an error of the call counts as readable, as above
        unsafe { WSAPoll(&mut one, 1, 0) != 0 }
    }

    pub(super) fn pruv_net_readable(s: &pruv_Socket) -> bool {
        match s.stream.as_ref() {
            Some(st) if s.error == 0 => now(st),
            _ => true,
        }
    }
}
use self::pruv_net_readable::pruv_net_readable;
