use std::io::{Read, Write};
use std::net::TcpListener;

fn server() -> (i64, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port() as i64;
    let h = std::thread::spawn(move || {
        let mut s = l.accept().unwrap().0;
        let mut ping = [0u8; 4];
        s.read_exact(&mut ping).unwrap();
        assert_eq!(&ping, b"ping");
        s.write_all(b"pong!").unwrap();
    });
    (port, h)
}

#[cfg(unix)]
fn signals() {
    use std::sync::atomic::{AtomicBool, Ordering};
    unsafe extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // ignored outside the loop: a signal sent too early is lost instead of ending the test
    unsafe { signal(1, 1); signal(2, 1); signal(15, 1); }
    static DONE: AtomicBool = AtomicBool::new(false);
    let pid = std::process::id() as i32;
    let sender = std::thread::spawn(move || {
        while !DONE.load(Ordering::SeqCst) {
            for sig in [1, 2, 15] {
                unsafe { kill(pid, sig) };
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    });
    assert_eq!(sol::signals(7, 9), 7, "all three signals");
    assert_eq!(sol::signals(3, 6), 3, "both signals");
    assert_eq!(sol::signals(1, 3), 1, "interrupt only");
    assert_eq!(sol::signals(2, 3), 2, "termination only");
    assert_eq!(sol::signals(4, 3), 4, "hang-up only");
    // the handlers are gone with their slots: the action of before is back
    for sig in [1, 2, 15] {
        assert_eq!(unsafe { signal(sig, 1) }, 1, "action of signal {sig} not restored");
    }
    DONE.store(true, Ordering::SeqCst);
    sender.join().unwrap();
}

// Ctrl-C reaches every process of a console, so the test runs in a child with a console of its own
#[cfg(windows)]
fn signals() {
    use std::os::windows::process::CommandExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(f: Option<unsafe extern "system" fn(u32) -> i32>, add: i32) -> i32;
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }
    unsafe extern "system" fn swallow(_kind: u32) -> i32 { 1 }
    if std::env::var_os("PRUV_L5_CONSOLE").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("PRUV_L5_CONSOLE", "1")
            .creation_flags(0x10) // CREATE_NEW_CONSOLE
            .status()
            .unwrap();
        assert!(status.success(), "signals in a console of their own: {status}");
        return;
    }
    unsafe {
        SetConsoleCtrlHandler(None, 0);
        SetConsoleCtrlHandler(Some(swallow), 1);
    }
    static DONE: AtomicBool = AtomicBool::new(false);
    let sender = std::thread::spawn(move || {
        while !DONE.load(Ordering::SeqCst) {
            unsafe { GenerateConsoleCtrlEvent(0, 0) };
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
    assert_eq!(sol::signals(3, 3), 1, "Ctrl-C");
    assert_eq!(sol::signals(1, 3), 1, "Ctrl-C again");
    assert_eq!(sol::signals(5, 3), 1, "the hang-up bit is accepted and gives nothing");
    DONE.store(true, Ordering::SeqCst);
    sender.join().unwrap();
    std::process::exit(0);
}

fn main() {
    #[cfg(windows)]
    if std::env::var_os("PRUV_L5_CONSOLE").is_some() {
        signals();
    }

    assert!(sol::resolve("localhost", false) >= 1, "resolve localhost");
    assert_eq!(sol::resolve("127.0.0.1", false), 1, "one address, one line");
    assert_eq!(sol::resolve("127.0.0.1", true), 1, "a paused lookup");
    assert_eq!(sol::resolve("no-such-host.invalid", false), -5, "a failed lookup");
    // Windows answers an empty name with the local addresses; that answer is passed on
    if cfg!(unix) {
        assert_eq!(sol::resolve("", false), -5, "an empty name");
    }
    assert_eq!(sol::resolve_dropped("localhost"), 4, "a removed lookup");

    for pause in [false, true] {
        let (port, h) = server();
        assert_eq!(sol::connect(port, pause, b"ping"), 5, "connect, pause {pause}");
        h.join().unwrap();
    }
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() as i64;
    // event 5, no open write side, and the setup error 2 from ev_close
    assert_eq!(sol::refused("127.0.0.1", port), 52, "nothing listens");
    assert_eq!(sol::refused("not an address", port), -1, "not a literal address");
    assert_eq!(sol::refused("localhost", port), -1, "a name is not a literal address");
    if let Ok(six) = TcpListener::bind("[::1]:0") {
        let port = six.local_addr().unwrap().port() as i64;
        assert_eq!(sol::refused("::1", port), 106, "connect over IPv6: event 6, write side open");
    }
    assert_eq!(sol::connect_dropped("10.255.255.1"), 4, "a removed connect");

    signals();
    println!("async runtime ok");
}
