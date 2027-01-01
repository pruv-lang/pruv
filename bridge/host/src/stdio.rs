//! Bytes on the standard input and output of this process.

use std::io::{ErrorKind, Read, Write};

/// One read from standard input into `out[start..]`, retrying interruptions:
/// the number of bytes read, 0 at the end of the input, -1 on failure (also
/// when `start` is outside `out`). It goes through std's buffered `Stdin`, so
/// it composes with other std readers of the same process.
pub fn stdin_read(out: &mut [u8], start: i64) -> i64 {
    let Some(rest) = usize::try_from(start)
        .ok()
        .and_then(|start| out.get_mut(start..))
    else {
        return -1;
    };
    let mut input = std::io::stdin().lock();
    loop {
        match input.read(rest) {
            Ok(n) => return n as i64,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return -1,
        }
    }
}

/// Write all of `data` to standard output and flush it. It goes through std's
/// `Stdout`, the buffer `print!` uses, so the two keep the order of the calls.
/// False when the system refuses; a part of `data` may have been written.
pub fn stdout_write(data: &[u8]) -> bool {
    let mut out = std::io::stdout().lock();
    out.write_all(data).and_then(|()| out.flush()).is_ok()
}
