// The driver leaves a pipe inheritable and names its write end to the child, which tries to write to it. A
// child that did not receive it leaves the pipe empty. Linux passes on whatever other code left inheritable
// (R-6l-14), so there only the session is checked.
#[cfg(unix)]
mod os {
    extern "C" {
        fn pipe(ends: *mut i32) -> i32;
        fn dup2(from: i32, to: i32) -> i32;
        fn close(fd: i32) -> i32;
        fn read(fd: i32, buf: *mut std::ffi::c_void, n: usize) -> isize;
        fn pthread_sigmask(how: i32, set: *const u64, old: *mut u64) -> i32;
    }
    pub fn block_usr1(on: bool) {
        let mac = cfg!(target_os = "macos");
        // SIG_BLOCK and SIG_UNBLOCK
        let how = match (mac, on) {
            (true, true) => 1,
            (true, false) => 2,
            (false, true) => 0,
            (false, false) => 1,
        };
        // either system's sigset_t fits in 16 words and counts signals from bit 0 of the first
        let mut set = [0u64; 16];
        set[0] = 1 << (if mac { 30 } else { 10 } - 1);
        assert_eq!(unsafe { pthread_sigmask(how, set.as_ptr(), std::ptr::null_mut()) }, 0);
    }
    pub fn inheritable_pipe() -> (usize, usize) {
        let mut ends = [0; 2];
        assert_eq!(unsafe { pipe(ends.as_mut_ptr()) }, 0);
        // a number the child does not reuse for a file of its own
        assert_eq!(unsafe { dup2(ends[1], 200) }, 200);
        unsafe { close(ends[1]) };
        (ends[0] as usize, 200)
    }
    pub fn shut(end: usize) {
        unsafe { close(end as i32) };
    }
    pub fn take(end: usize) -> usize {
        let mut bytes = [0u8; 8];
        let n = unsafe { read(end as i32, bytes.as_mut_ptr().cast(), bytes.len()) };
        n.max(0) as usize
    }
}

#[cfg(windows)]
mod os {
    use std::{ffi::c_void, os::windows::io::RawHandle as Handle, ptr::null_mut};

    #[repr(C)]
    struct Security {
        size: u32,
        descriptor: usize,
        inherit: i32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreatePipe(read: *mut Handle, write: *mut Handle, security: *mut c_void, size: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
        fn ReadFile(handle: Handle, buf: *mut c_void, n: u32, done: *mut u32, overlapped: *mut c_void) -> i32;
    }
    pub fn inheritable_pipe() -> (usize, usize) {
        let (mut read, mut write) = (null_mut(), null_mut());
        let mut security = Security { size: std::mem::size_of::<Security>() as u32, descriptor: 0, inherit: 1 };
        let attributes = (&mut security as *mut Security).cast();
        assert_ne!(unsafe { CreatePipe(&mut read, &mut write, attributes, 0) }, 0);
        (read as usize, write as usize)
    }
    pub fn shut(end: usize) {
        unsafe { CloseHandle(end as Handle) };
    }
    pub fn take(end: usize) -> usize {
        let (mut bytes, mut done) = ([0u8; 8], 0u32);
        unsafe { ReadFile(end as Handle, bytes.as_mut_ptr().cast(), 8, &mut done, null_mut()) };
        done as usize
    }
}

// A script without a `#!` line runs through the shell: from its path on macOS, and from the command's own PATH
// on macOS and Linux. The child keeps the caller's blocked signals. (All as std::process::Command does.)
#[cfg(unix)]
fn found(_child: &str, dir: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    for (name, text) in [("plain", "exit 7\n"), ("masked", "kill -USR1 $$\nexit 5\n")] {
        let script = dir.join(name);
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    if cfg!(target_os = "macos") {
        let script = dir.join("plain");
        assert_eq!(sol::start(script.to_str().unwrap(), "a", "b", "", ""), 7, "script by its path");
        assert_eq!(sol::start("./plain", "a", "b", dir.to_str().unwrap(), ""), 7, "script by a relative path");
    }
    let path = format!("{}/missing:{}", dir.display(), dir.display());
    assert_eq!(sol::start("plain", "a", "b", "", &path), 7, "script from PATH");
    os::block_usr1(true);
    let status = sol::start("masked", "a", "b", "", &path);
    os::block_usr1(false);
    assert_eq!(status, 5, "the child lost the blocked signal");
}

// `tool-1.2` names tool-1.2.exe, and a `\\?\` folder or program is what it names without the prefix.
#[cfg(windows)]
fn found(child: &str, dir: &std::path::Path) {
    std::fs::copy(child, dir.join("tool-1.2.exe")).unwrap();
    let verbatim = std::fs::canonicalize(dir).unwrap();
    let program = dir.join("tool-1.2");
    let status = sol::start(program.to_str().unwrap(), "cwdfile", "mark", verbatim.to_str().unwrap(), "");
    assert_eq!(status, 0, "dotted name in a verbatim folder");
    let folder = std::fs::read(dir.join("mark")).expect("the child ran in another folder");
    assert!(!folder.starts_with(br"\\?\"), "the child's folder kept the verbatim prefix");
    let program = verbatim.join("tool-1.2");
    let status = sol::start(program.to_str().unwrap(), "exefile", "exe", dir.to_str().unwrap(), "");
    assert_eq!(status, 0, "a verbatim program path");
    let exe = std::fs::read(dir.join("exe")).expect("the child did not report its program");
    assert!(!exe.starts_with(br"\\?\"), "the child's program kept the verbatim prefix");
}

fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    // proc_spawn stays in the caller's session; detached and stream children lead their own on Unix
    for kind in 0..3 {
        let (read, write) = os::inheritable_pipe();
        let status = sol::probe(&child, &write.to_string(), kind);
        os::shut(write);
        let leaked = os::take(read);
        os::shut(read);
        assert_eq!(status, if cfg!(unix) && kind != 0 { 41 } else { 40 }, "spawn kind {kind}");
        if cfg!(any(target_os = "macos", windows)) {
            assert_eq!(leaked, 0, "spawn kind {kind} received the pipe");
        }
    }
    let dir = std::env::temp_dir().join(format!("pruv-r25-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    found(&child, &dir);
    std::fs::remove_dir_all(&dir).unwrap();
}
