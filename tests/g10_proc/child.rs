// G10 proc fixture child (std only). tests/run_all.py compiles it once with rustc into the work directory and passes
// its absolute path to the g10p runtime drivers in the environment variable PRUV_PROC_CHILD.
//
// argv[1] selects the mode; the other arguments belong to the mode:
//   args A...         print every argument after the mode, each followed by one LF, with its exact bytes
//   cwd               print the current directory followed by LF
//   env NAME...       for each NAME print `NAME=value` and LF when the variable is set (exact bytes of its value; an empty
//                     value prints `NAME=`), or `NAME!` and LF when it is not set; exit 0 without reading stdin
//   echo              copy stdin to stdout until EOF, exit 0
//   count             read stdin until EOF, print its length in decimal and LF
//   errout N M        write N pattern bytes to stderr, then M pattern bytes to stdout, exit 0
//   ascii N M         write N ASCII bytes to stderr and M to stdout
//   invalid N M       write N 0xff bytes to stderr and M to stdout
//   split_utf8        split a scalar across writes, then end with an incomplete sequence
//   flood N M         write N pattern bytes to both stdout and stderr (alternating 4096-byte blocks) BEFORE reading
//                     stdin, then read stdin to EOF; exit 0 when it is exactly M pattern(0) bytes, 17 otherwise
//   exit CODE         exit with CODE at once
//   direct            check stdin EOF, write to both null outputs and exit 7
//   quick             exit 0 at once without reading stdin (a later stdin write hits a closed pipe)
//   hold              print "ready" and LF on stdout, then sleep until killed (gives up after two minutes with exit 9)
//   sleep             like hold without the output
//   mark FILE         write FILE, then like sleep
//   split_deadline    close outputs after 500 ms and exit after 500 ms more
//   close_both        close both output streams before a delayed successful exit
//   close_out         close stdout, sleep a little, exit 3 (stdout EOF arrives while the child still runs)
//   close_out_read    close stdout, read stdin to EOF, exit 4 (a fake server that ends only when its stdin ends)
//   late STREAM       write A, then let a descendant write B to stdout or BC to stderr after 200 ms
//   orphan_out MS N  like orphan, after writing N bytes to stdout
//   orphan MS        start a grandchild (`nap MS`) that inherits stdout and stderr, then exit 5 at once (a descendant
//                     holds both output pipes open MS milliseconds after the direct child is reaped)
//   nap MS            sleep MS milliseconds, exit 0
//   probe END         write one byte to descriptor (Windows: handle) END, which the parent did not hand over on
//                     purpose; exit 41 when this process leads its own session, else 40
//   touch MS FILE     sleep MS milliseconds, then create FILE, exit 0 (a killed child never creates it)
//   take N [FILE]     read exactly N bytes of stdin (exit 18 on an early EOF), write them to FILE when given, print them to
//                     stdout, then exit 0 WITHOUT reading more (a larger stdin write fails half way through with a broken
//                     pipe, and FILE shows what arrived; a failed Pruv handle publishes no output, hence the file)
//   pidfile FILE      write std::process::id() to FILE (via FILE.tmp and rename, so FILE is never half written), then read
//                     stdin to EOF, exit 0 (a driver can tell whether the child ran, and whether it was reaped)
//   exit_mark CODE FILE  write its pid to FILE, then exit CODE at once (FILE is the very last observable action before the exit)
//   waitfile FILE     poll up to 10 s for a pid in FILE, then until `ps` shows that process as a zombie (it has exited), and exit
//                     0 (exit 19 on a timeout). Used as a
//                     synchronisation helper inside a Pruv function, which has no sleep of its own
//
// pattern(stream, i) = (i * 31 + stream * 7 + 5) % 251; the drivers and the Pruv tests use the same formula.
use std::io::{Read, Write};

#[cfg(unix)]
fn exited(pid: &str) -> bool {
    match std::process::Command::new("ps").args(["-o", "stat=", "-p", pid]).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim_start().starts_with('Z'),
        Err(_) => false,
    }
}

#[cfg(not(unix))]
fn exited(_pid: &str) -> bool {
    sleep_ms(200);
    true
}

fn pat(stream: u64, i: u64) -> u8 {
    ((i.wrapping_mul(31).wrapping_add(stream * 7 + 5)) % 251) as u8
}

fn block(stream: u64, start: u64, n: usize) -> Vec<u8> {
    (0..n).map(|j| pat(stream, start + j as u64)).collect()
}

fn put(stream: u64, data: &[u8]) {
    if stream == 1 {
        let so = std::io::stdout();
        let mut l = so.lock();
        l.write_all(data).unwrap();
        l.flush().unwrap();
    } else {
        let se = std::io::stderr();
        let mut l = se.lock();
        l.write_all(data).unwrap();
        l.flush().unwrap();
    }
}

fn emit(stream: u64, n: u64) {
    let mut i: u64 = 0;
    while i < n {
        let k = std::cmp::min(4096, n - i) as usize;
        put(stream, &block(stream, i, k));
        i += k as u64;
    }
}

#[cfg(unix)]
fn os_bytes(a: &std::ffi::OsStr) -> Vec<u8> {
    std::os::unix::ffi::OsStrExt::as_bytes(a).to_vec()
}

#[cfg(not(unix))]
fn os_bytes(a: &std::ffi::OsStr) -> Vec<u8> {
    a.to_string_lossy().as_bytes().to_vec()
}

#[cfg(unix)]
fn close_output(fd: i32) {
    extern "C" {
        fn close(fd: i32) -> i32;
    }
    unsafe {
        close(fd);
    }
}

// On windows the child's stdout is the inherited pipe handle; closing it (and clearing the std slot) ends
// the parent's stdout stream as close(1) does on unix.
#[cfg(windows)]
fn close_output(fd: i32) {
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn SetStdHandle(n: u32, h: *mut core::ffi::c_void) -> i32;
        fn CloseHandle(h: *mut core::ffi::c_void) -> i32;
    }
    let std_handle = (-10 - fd) as u32;
    unsafe {
        let h = GetStdHandle(std_handle);
        SetStdHandle(std_handle, core::ptr::null_mut());
        CloseHandle(h);
    }
}

#[cfg(not(any(unix, windows)))]
fn close_output(fd: i32) {}

// A grandchild spawned by std on windows inherits every inheritable handle of the child, including the
// stdout/stderr pipe ends (unix std marks them close-on-exec). Clearing the inherit flag keeps the grandchild to the
// handles it is given, as on unix.
#[cfg(windows)]
fn keep_out_err() {
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn SetHandleInformation(h: *mut core::ffi::c_void, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    unsafe {
        for n in [-11i32 as u32, -12i32 as u32] {
            SetHandleInformation(GetStdHandle(n), HANDLE_FLAG_INHERIT, 0);
        }
    }
}

#[cfg(not(windows))]
fn keep_out_err() {}

fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

// The write fails when nothing is open at `end`.
#[cfg(unix)]
fn probe(end: u64) -> i32 {
    extern "C" {
        fn write(fd: i32, data: *const std::ffi::c_void, len: usize) -> isize;
        fn getsid(pid: i32) -> i32;
    }
    unsafe { write(end as i32, b"x".as_ptr().cast(), 1) };
    40 + i32::from(unsafe { getsid(0) } as u32 == std::process::id())
}

#[cfg(windows)]
fn probe(end: u64) -> i32 {
    #[link(name = "kernel32")]
    extern "system" {
        fn WriteFile(handle: usize, data: *const u8, len: u32, done: *mut u32, overlapped: usize) -> i32;
    }
    let mut done = 0;
    unsafe { WriteFile(end as usize, b"x".as_ptr(), 1, &mut done, 0) };
    40
}

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let mode = args.get(1).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let num = |k: usize| -> u64 { args.get(k).and_then(|s| s.to_str()).and_then(|s| s.parse().ok()).unwrap_or(0) };
    match mode.as_str() {
        "async_flood" => {
            for i in 0..512u64 {
                put(1, &block(1, i*4096, 4096));
                put(2, &block(2, i*4096, 4096));
            }
        }
        "args" => {
            let mut out: Vec<u8> = Vec::new();
            for a in args.iter().skip(2) {
                out.extend_from_slice(&os_bytes(a));
                out.push(b'\n');
            }
            put(1, &out);
        }
        "env" => {
            let mut out: Vec<u8> = Vec::new();
            for a in args.iter().skip(2) {
                out.extend_from_slice(&os_bytes(a));
                match std::env::var_os(a) {
                    Some(v) => {
                        out.push(b'=');
                        out.extend_from_slice(&os_bytes(&v));
                    }
                    None => out.push(b'!'),
                }
                out.push(b'\n');
            }
            put(1, &out);
        }
        "cwd" => {
            let mut out = os_bytes(std::env::current_dir().unwrap().as_os_str());
            out.push(b'\n');
            put(1, &out);
        }
        "echo" => {
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
            put(1, &buf);
        }
        "count" => {
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
            put(1, format!("{}\n", buf.len()).as_bytes());
        }
        "errout" => {
            emit(2, num(2));
            emit(1, num(3));
        }
        "ascii" | "invalid" => {
            let bytes = [if mode == "ascii" { b'x' } else { 0xff }; 4096];
            for (stream, mut n) in [(2, num(2)), (1, num(3))] {
                while n > 0 {
                    let k = n.min(bytes.len() as u64);
                    put(stream, &bytes[..k as usize]);
                    n -= k;
                }
            }
        }
        "split_utf8" => {
            put(1, &[0xf0, 0x9f]);
            put(2, &[0xe2]);
            sleep_ms(50);
            put(1, &[0x98, 0x80, 0xe2, 0x82]);
            put(2, &[0x82, 0xac]);
        }
        "flood" => {
            let n = num(2);
            let mut i: u64 = 0;
            while i < n {
                let k = std::cmp::min(4096, n - i) as usize;
                put(1, &block(1, i, k));
                put(2, &block(2, i, k));
                i += k as u64;
            }
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
            let good = buf.len() as u64 == num(3) && buf.iter().enumerate().all(|(i, b)| *b == pat(0, i as u64));
            std::process::exit(if good { 0 } else { 17 });
        }
        "exit" => {
            std::process::exit(num(2) as i32);
        }
        "check-env" => {
            assert_eq!(std::env::var("PRUV_LAUNCH").as_deref(), Ok("override"));
            std::process::exit(21);
        }
        "terminal" => {
            use std::io::IsTerminal;
            assert!(std::io::stdin().is_terminal());
            assert!(std::io::stdout().is_terminal());
            assert!(std::io::stderr().is_terminal());
            assert_eq!(std::env::var("PRUV_TERM").as_deref(), Ok("tty"));
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).unwrap();
            assert_eq!(line.trim_end(), "abc");
            #[cfg(unix)]
            {
                let size = std::process::Command::new(if cfg!(target_os = "macos") { "/bin/stty" } else { "/usr/bin/stty" }).arg("size")
                    .stdin(std::process::Stdio::inherit()).output().unwrap();
                assert_eq!(String::from_utf8(size.stdout).unwrap().trim(), "34 91");
            }
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawHandle;
                // Give conhost time to react if close_stdin broke the input pipe.
                std::thread::sleep(std::time::Duration::from_millis(200));
                #[repr(C)]
                #[derive(Default)]
                struct Screen {
                    buffer: [i16; 2],
                    cursor: [i16; 2],
                    attributes: u16,
                    window: [i16; 4],
                    largest: [i16; 2],
                }
                extern "system" {
                    fn GetConsoleScreenBufferInfo(handle: *mut core::ffi::c_void, info: *mut Screen) -> i32;
                }
                let mut info = Screen::default();
                let output = std::io::stdout();
                // The visible rectangle uses inclusive coordinates.
                assert_ne!(unsafe { GetConsoleScreenBufferInfo(output.as_raw_handle(), &mut info) }, 0);
                let [left, top, right, bottom] = info.window;
                assert_eq!((right - left + 1, bottom - top + 1), (91, 34));
            }
            eprintln!("terminal complete");
            std::process::exit(22);
        }
        "direct" => {
            assert_eq!(std::io::stdin().read(&mut [0u8]).unwrap(), 0);
            put(1, b"out");
            put(2, b"err");
            std::process::exit(7);
        }
        "quick" => {}
        "hold" => {
            put(1, b"ready\n");
            for _ in 0..1200 {
                sleep_ms(100);
            }
            std::process::exit(9);
        }
        "mark" => {
            // announce that this child runs, then stay like `sleep`
            std::fs::write(args.get(2).cloned().unwrap_or_default(), b"x").unwrap();
            for _ in 0..1200 {
                sleep_ms(100);
            }
            std::process::exit(9);
        }
        "sleep" => {
            for _ in 0..1200 {
                sleep_ms(100);
            }
            std::process::exit(9);
        }
        "split_deadline" => {
            // Neither phase alone exceeds 750 ms. Together they must time out.
            sleep_ms(500);
            close_output(1);
            close_output(2);
            sleep_ms(500);
        }
        "close_both" => {
            close_output(1);
            close_output(2);
            sleep_ms(800);
        }
        "close_out" => {
            close_output(1);
            sleep_ms(400);
            std::process::exit(3);
        }
        "close_out_read" => {
            close_output(1);
            let mut v = Vec::new();
            let _ = std::io::stdin().read_to_end(&mut v);
            std::process::exit(4);
        }
        "late" => {
            put(1, b"A");
            if args.get(3).is_some_and(|s| s == "partial") { put(1, &[0xe2]); }
            // The other stream reaches EOF as soon as the leader exits.
            keep_out_err();
            let mut leaf = std::process::Command::new(std::env::current_exe().unwrap());
            leaf.arg("late_write").arg(&args[2]).stdin(std::process::Stdio::null());
            if args[2] == "out" {
                leaf.stderr(std::process::Stdio::null());
            } else {
                leaf.stdout(std::process::Stdio::null());
            }
            leaf.spawn().unwrap();
        }
        "stdin_late" => {
            // The leader exits after A. The leaf inherits stdin and writes B
            // only after stdin EOF, so the parent must close its write end.
            put(1, b"A");
            std::process::Command::new(std::env::current_exe().unwrap())
                .arg("stdin_write").stderr(std::process::Stdio::null()).spawn().unwrap();
        }
        "stdin_write" => {
            let mut v = Vec::new();
            let _ = std::io::stdin().read_to_end(&mut v);
            put(1, b"B");
        }
        "late_write" => {
            sleep_ms(200);
            if args[2] == "out" { put(1, b"B"); } else { put(2, b"BC"); }
        }
        "pipe_holder" => {
            // Inherit both pipes, either past normal exit or during a timeout.
            let normal = args[3] == "normal";
            let nap_ms = if normal { args[2].to_str().unwrap() } else { "8000" };
            let leaf = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["nap", nap_ms]).stdin(std::process::Stdio::null()).spawn().unwrap();
            std::fs::write("leaf.pid", leaf.id().to_string()).unwrap();
            if normal { put(1, b"ok"); } else {
                emit(1, num(2));
                sleep_ms(8000);
            }
        }
        "orphan" | "orphan_out" => {
            if mode == "orphan_out" { emit(1, num(3)); }
            let me = std::env::current_exe().unwrap();
            let _ = std::process::Command::new(me).args(["nap", &num(2).to_string()]).stdin(std::process::Stdio::null()).spawn();
            std::process::exit(5);
        }
        "orphan_in" => {
            // R-6l-5b: a grandchild inherits only stdin and never reads it; the child exits 5 at once
            keep_out_err();
            let me = std::env::current_exe().unwrap();
            let _ = std::process::Command::new(me).args(["nap", &num(2).to_string()])
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
            std::process::exit(5);
        }
        "partial" => {
            // R-6l-5e: a line written in two pieces 300 ms apart, then a last line with no newline
            put(1, b"par");
            sleep_ms(300);
            put(1, b"tial\nend");
        }
        "nap" => {
            sleep_ms(num(2));
        }
        "probe" => std::process::exit(probe(num(2))),
        "touch" => {
            sleep_ms(num(2));
            let path = args.get(3).cloned().unwrap_or_default();
            std::fs::write(path, b"x").unwrap();
        }
        "take" => {
            let n = num(2) as usize;
            let mut buf = vec![0u8; n];
            if std::io::stdin().read_exact(&mut buf).is_err() {
                std::process::exit(18);
            }
            if let Some(path) = args.get(3) {
                std::fs::write(path, &buf).unwrap();
            }
            put(1, &buf);
        }
        "pidfile" => {
            let path = args.get(2).cloned().unwrap_or_default();
            let mut tmp = path.clone();
            tmp.push(".tmp");
            std::fs::write(&tmp, std::process::id().to_string()).unwrap();
            std::fs::rename(&tmp, &path).unwrap();
            let mut buf = Vec::new();
            std::io::stdin().read_to_end(&mut buf).unwrap();
        }
        "cwdfile" => {
            let path = args.get(2).cloned().unwrap_or_default();
            std::fs::write(&path, os_bytes(std::env::current_dir().unwrap().as_os_str())).unwrap();
        }
        "exefile" => {
            let path = args.get(2).cloned().unwrap_or_default();
            std::fs::write(&path, os_bytes(std::env::current_exe().unwrap().as_os_str())).unwrap();
        }
        "exit_mark" => {
            let path = args.get(3).cloned().unwrap_or_default();
            std::fs::write(path, std::process::id().to_string()).unwrap();
            std::process::exit(num(2) as i32);
        }
        "waitfile" => {
            let path = args.get(2).cloned().unwrap_or_default();
            // wait for the pid in FILE, then until that process is a zombie (it has exited; its parent has not reaped it)
            for _ in 0..1000 {
                let pid = std::fs::read_to_string(&path).unwrap_or_default();
                if !pid.trim().is_empty() {
                    if exited(pid.trim()) {
                        return;
                    }
                }
                sleep_ms(10);
            }
            std::process::exit(19);
        }
        _ => std::process::exit(64),
    }
}
