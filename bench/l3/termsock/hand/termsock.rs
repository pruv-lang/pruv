// Hand Rust for the pure gates of Lair src/server/terminal-socket.ts (5f14b25b).
// Bytes are walked as u8 with usize positions (LMAPHE-S1); sockets, fs calls, timers, JSON.parse and
// timingSafeEqual stay on the host.

pub fn max_sock_path(darwin: bool) -> i64 {
    if darwin { 104 } else { 108 }
}
pub fn max_frame() -> i64 { 8 * 1024 * 1024 }
pub fn max_pending() -> i64 { 4 }
pub fn max_queue_bytes() -> i64 { 8 * 1024 * 1024 }

pub fn sock_path_ok(byte_len: i64, darwin: bool) -> bool {
    byte_len <= max_sock_path(darwin)
}

// 0 ok, 1 not a plain directory, 2 mode is not 0700, 3 owner differs.
pub fn dir_code(is_symlink: bool, is_dir: bool, mode: i64, uid_known: bool, uid_equal: bool) -> i64 {
    if is_symlink || !is_dir { return 1; }
    if mode & 0o777 != 0o700 { return 2; }
    if uid_known && !uid_equal { return 3; }
    0
}

// 0 ok, 1 symlink, 2 not a socket, 3 mode is not 0600, 4 owner differs.
pub fn socket_file_code(is_symlink: bool, mode: i64, uid_known: bool, uid_equal: bool) -> i64 {
    if is_symlink { return 1; }
    if mode & 0o170000 != 0o140000 { return 2; }
    if mode & 0o777 != 0o600 { return 3; }
    if uid_known && !uid_equal { return 4; }
    0
}

pub fn secrets_match(left: &str, right: &str) -> bool {
    let a = left.as_bytes();
    let b = right.as_bytes();
    if a.len() != b.len() || a.is_empty() { return false; }
    let mut i: usize = 0;
    while i < a.len() {
        if a[i] != b[i] { return false; }
        i += 1;
    }
    true
}

// Index of the first newline at or after `from`, or -1.
pub fn frame_end(buffer: &str, from: usize) -> i64 {
    let bytes = buffer.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        if bytes[i] == b'\n' { return i as i64; }
        i += 1;
    }
    -1
}

pub fn frame_ok(byte_len: i64) -> bool { byte_len <= max_frame() }

// 0 accept, 1 payload is not an object, 2 t is not "hello", 3 secret is not a string, 4 epoch differs,
// 5 secret differs.
pub fn hello_code(payload_is_object: bool, t_is_hello: bool, secret_is_string: bool, epoch_equal: bool, secret_ok: bool) -> i64 {
    if !payload_is_object { return 1; }
    if !t_is_hello { return 2; }
    if !secret_is_string { return 3; }
    if !epoch_equal { return 4; }
    if !secret_ok { return 5; }
    0
}

pub fn enqueue_ok(queued: i64, bytes: i64) -> bool {
    !(bytes > max_frame() || queued + bytes > max_queue_bytes())
}

pub fn accept_ok(pending: i64) -> bool { pending < max_pending() }
