// Runs pkgs/sys and pkgs/ct against the operating system: the answers are compared with what std and this process
// know. The same binary is its own child process for the parent id and exit tests.
use std::ffi::OsString;
use std::process::Command;

#[rustfmt::skip]
mod sol;

const ROLE: &str = "PRUV_SYS_ROLE";

fn child(role: &str) -> std::process::Output {
    Command::new(std::env::current_exe().unwrap())
        .env(ROLE, role)
        .output()
        .unwrap()
}

#[cfg(unix)]
fn not_unicode() -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(vec![b'a', 0xff])
}

#[cfg(windows)]
fn not_unicode() -> OsString {
    use std::os::windows::ffi::OsStringExt;
    OsString::from_wide(&[u16::from(b'a'), 0xd800])
}

fn compare() {
    assert!(sol::same(b"", b""));
    assert!(sol::same(b"secret-tag", b"secret-tag"));
    assert!(!sol::same(b"secret-tag", b"Secret-tag"));
    assert!(!sol::same(b"secret-tag", b"secret-taG"));
    assert!(!sol::same(b"secret-tag", b"secret-ta"));
    assert!(!sol::same(b"secret-ta", b"secret-tag"));
    assert!(!sol::same(b"", b"x"));
    for n in [1usize, 15, 16, 32, 64, 4097] {
        let a: Vec<u8> = (0..n).map(|i| (i * 31 + 7) as u8).collect();
        assert!(sol::same(&a, &a.clone()), "equal {n}");
        for at in [0, n / 2, n - 1] {
            let mut b = a.clone();
            b[at] ^= 1;
            assert!(!sol::same(&a, &b), "differs at {at} of {n}");
        }
    }
}

fn process() {
    assert_eq!(sol::pid(), i64::from(std::process::id()));
    #[cfg(unix)]
    assert_eq!(sol::ppid(), i64::from(std::os::unix::process::parent_id()));
    let out = child("ppid");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        std::process::id().to_string()
    );
}

fn resident_memory() {
    let before = sol::rss();
    assert!(before > 256 * 1024 && before < 1 << 32, "rss {before}");
    let mut block = vec![0u8; 64 << 20];
    for i in (0..block.len()).step_by(512) {
        block[i] = 1;
    }
    let after = sol::rss();
    std::hint::black_box(&block);
    let grown = after - before;
    assert!(
        grown > 48 << 20 && grown < 128 << 20,
        "rss {before} then {after}"
    );

    assert_eq!(sol::statm(b"1000 250 30 1 0 9 0\n", 4096), 250 * 4096);
    assert_eq!(sol::statm(b"5 0 ", 16384), 0);
    assert_eq!(
        sol::statm(b"1 999999999999 ", 1 << 20),
        999_999_999_999 << 20
    );
    for bad in [
        "",
        "1000",
        "1000 ",
        "1000 250",
        "abc 1 2",
        " 1 2 ",
        "1  2 ",
        "1 x ",
        "1 -2 ",
        "1 1000000000000 ",
    ] {
        assert_eq!(sol::statm(bad.as_bytes(), 4096), -1, "{bad:?}");
    }
    for page in [-4096, 0, (1 << 20) + 1] {
        assert_eq!(sol::statm(b"1 2 3", page), -1, "page {page}");
    }
}

fn environment() {
    for (name, ok) in [
        ("PATH", true),
        ("a b", true),
        ("\u{e9}", true),
        ("", false),
        ("A=B", false),
        ("=", false),
        ("A\0", false),
    ] {
        assert_eq!(sol::name_ok(name), ok, "{name:?}");
    }
    std::env::set_var("PRUV_SYS_VALUE", "h\u{e9}llo =x");
    std::env::set_var("PRUV_SYS_EMPTY", "");
    std::env::set_var("PRUV_SYS_RAW", not_unicode());
    std::env::remove_var("PRUV_SYS_UNSET");
    assert_eq!(sol::env("PRUV_SYS_VALUE"), "+h\u{e9}llo =x");
    assert_eq!(sol::env("PRUV_SYS_EMPTY"), "+");
    assert_eq!(sol::env("PRUV_SYS_RAW"), "+a\u{fffd}");
    assert_eq!(sol::env("PRUV_SYS_UNSET"), "-");
    // getenv would answer some of these from PRUV_SYS_VALUE or fail; they are not names
    for name in ["", "PRUV_SYS_VALUE=h", "PRUV_SYS_VALUE\0x"] {
        assert_eq!(sol::env(name), "-", "{name:?}");
    }
}

fn uuids() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..1000 {
        let text = sol::uuid();
        assert_eq!(text.len(), 36, "{text}");
        for (i, c) in text.bytes().enumerate() {
            match i {
                8 | 13 | 18 | 23 => assert_eq!(c, b'-', "{text}"),
                14 => assert_eq!(c, b'4', "{text}"),
                19 => assert!(b"89ab".contains(&c), "{text}"),
                _ => assert!(b"0123456789abcdef".contains(&c), "{text}"),
            }
        }
        assert!(seen.insert(text));
    }
}

fn exits() {
    for code in [0, 7, 255] {
        let out = child(&format!("exit {code}"));
        assert_eq!(out.status.code(), Some(code), "{out:?}");
        // output written before the exit arrives, nothing after it runs
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "before");
    }
    assert_eq!(sol::leave(-1), -1);
    assert_eq!(sol::leave(256), 256);
}

// The command line, the executable and the user of a child started with arguments, and of one started with an
// argument that is not Unicode.
fn command_line() {
    let exe = std::env::current_exe().unwrap();
    assert_eq!(sol::exe(), exe.to_str().unwrap());
    #[cfg(unix)]
    {
        let mine = std::fs::metadata(&exe).unwrap();
        // the build made the file, so its owner is who runs the test
        assert_eq!(sol::uid(), i64::from(std::os::unix::fs::MetadataExt::uid(&mine)));
    }
    #[cfg(windows)]
    assert_eq!(sol::uid(), 0);
    let given = ["", "a b", "--x=\u{e9}", "\"q\""];
    let out = Command::new(&exe)
        .args(given)
        .env(ROLE, "args")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let seen = String::from_utf8(out.stdout).unwrap();
    let mut expected = vec![format!("{:?}", exe.to_str().unwrap())];
    expected.extend(given.iter().map(|a| format!("{a:?}")));
    assert_eq!(seen.lines().skip(1).collect::<Vec<_>>(), expected[1..]);
    assert_eq!(seen.lines().count(), expected.len());
    let out = Command::new(&exe)
        .arg(not_unicode())
        .env(ROLE, "args")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), "refused");
}

// The child copies its input to its output between two prints.
fn streams() {
    use std::io::Write;
    for size in [0usize, 5, 7, 70_000] {
        let data: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .env(ROLE, "cat")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let sent = data.clone();
        let writer = std::thread::spawn(move || input.write_all(&sent).unwrap());
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        assert!(out.status.success(), "{size}: {:?}", out.status);
        let mut expected = b"1\n".to_vec();
        expected.extend(&data);
        expected.extend(b"2\n");
        assert!(out.stdout == expected, "{size}: {} bytes", out.stdout.len());
    }
}

// --- env list ---

// The listing is the environment std sees; a child given the list without one name has the rest and not that one.
fn listed_environment() {
    std::env::set_var("PRUV_SYS_KEPT", "k =\u{e9}");
    std::env::set_var("PRUV_SYS_EMPTY", "");
    std::env::set_var("PRUV_SYS_DROPPED", "d");
    std::env::set_var("PRUV_SYS_RAW", not_unicode());
    let (names, values) = (sol::env_names(), sol::env_values());
    let left_out = sol::env_left_out();
    let all: Vec<_> = std::env::vars_os().collect();
    let text: Vec<(String, String)> = all
        .iter()
        .filter_map(|(n, v)| Some((n.to_str()?.to_owned(), v.to_str()?.to_owned())))
        .collect();
    assert_eq!(left_out, (all.len() - text.len()) as i64);
    assert!(left_out >= 1);
    let settable: Vec<(String, String)> = text
        .into_iter()
        .filter(|(n, _)| !n.is_empty() && !n.contains('='))
        .collect();
    let listed: Vec<(String, String)> = names.into_iter().zip(values).collect();
    assert_eq!(listed, settable);

    std::env::set_var(ROLE, "environment");
    let exe = std::env::current_exe().unwrap();
    let flag = pruv_fs::new_cancel(-1);
    let out = sol::run_without(&flag, exe.to_str().unwrap(), "PRUV_SYS_DROPPED");
    std::env::remove_var(ROLE);
    let seen = String::from_utf8(out).unwrap();
    let has = |name: &str| seen.lines().any(|l| l.starts_with(&format!("{name:?}=")));
    assert!(
        seen.lines()
            .any(|l| l == format!("{:?}={:?}", "PRUV_SYS_KEPT", "k =\u{e9}")),
        "{seen}"
    );
    assert!(has("PRUV_SYS_EMPTY"), "{seen}");
    assert!(!has("PRUV_SYS_DROPPED"), "{seen}");
    // not carried: the child would have inherited it, the count above says so
    assert!(!has("PRUV_SYS_RAW"), "{seen}");
    for (name, _) in &listed {
        if name != "PRUV_SYS_DROPPED" {
            assert!(has(name), "{name} is missing: {seen}");
        }
    }
    std::env::remove_var("PRUV_SYS_DROPPED");
}

// A name given twice is listed once, with the value this process reads; entries that are not settable variables are
// not listed and not counted. std's Command cannot pass such a block, so the child is started with execve.
#[cfg(unix)]
fn repeated_names() {
    use std::ffi::{c_char, c_int, CString};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn execve(
            path: *const c_char,
            argv: *const *const c_char,
            envp: *const *const c_char,
        ) -> c_int;
    }
    let exe = std::env::current_exe().unwrap();
    let path = CString::new(exe.as_os_str().as_bytes()).unwrap();
    let vars: Vec<CString> = [
        "PRUV_SYS_ROLE=duplicates",
        "PRUV_SYS_TWICE=1",
        "PRUV_SYS_NOEQ",
        "=PRUV=x",
        "PRUV_SYS_TWICE=2",
        "PRUV_SYS_LAST=z",
    ]
    .iter()
    .map(|v| CString::new(*v).unwrap())
    .collect();
    let mut command = Command::new(&exe);
    // SAFETY: the closure only calls execve with null-terminated arrays of strings it owns.
    unsafe {
        command.pre_exec(move || {
            let argv = [path.as_ptr(), std::ptr::null()];
            let mut envp = [std::ptr::null(); 7];
            for (slot, var) in envp.iter_mut().zip(&vars) {
                *slot = var.as_ptr();
            }
            execve(path.as_ptr(), argv.as_ptr(), envp.as_ptr());
            Err(std::io::Error::last_os_error())
        });
    }
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// A child that lives until its input ends or something kills it.
fn waiter() -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .env(ROLE, "wait")
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}

fn ended_within(child: &mut std::process::Child, limit: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < limit {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

fn ties() {
    assert_eq!(sol::os(), std::env::consts::OS);
    assert_eq!(sol::arch(), std::env::consts::ARCH);
    let limit = std::time::Duration::from_secs(20);
    for bad in [-1, 0, 1, 1 << 32] {
        assert_eq!(sol::tie(bad, false), -1, "{bad}");
    }

    let mut kept = waiter();
    assert_eq!(sol::tie(i64::from(kept.id()), true), 0);
    assert!(!ended_within(&mut kept, std::time::Duration::from_millis(500)));

    // dropping the tie kills; the input stays open, so nothing else ends the child
    let mut cut = waiter();
    let input = cut.stdin.take();
    assert_eq!(sol::tie(i64::from(cut.id()), false), 0);
    assert!(ended_within(&mut cut, limit), "dropped tie");
    assert!(!cut.wait().unwrap().success());
    drop(input);

    // the process holding the tie ends without releasing it
    let mut orphan = waiter();
    let input = orphan.stdin.take();
    let out = child(&format!("tie {}", orphan.id()));
    assert!(out.status.success(), "{out:?}");
    assert!(ended_within(&mut orphan, limit), "holder ended");
    assert_killed(orphan.wait().unwrap());
    drop(input);

    kept.kill().unwrap();
    kept.wait().unwrap();
    gone();
    ends_seen();
    spawns_while_tied();
    owner_killed(false);
    #[cfg(unix)]
    owner_killed(true);
}

// A job that closes ends its processes with status 0 on Windows; only Unix tells a kill apart.
fn assert_killed(status: std::process::ExitStatus) {
    assert!(cfg!(windows) || !status.success(), "{status}");
}

// A program, its option and a script for it.
#[cfg(unix)]
const SHELL: (&str, &str) = ("/bin/sh", "-c");
#[cfg(windows)]
const SHELL: (&str, &str) = ("cmd.exe", "/c");

// A child that has been waited for is no process any more.
fn gone() {
    let mut child = waiter();
    let pid = i64::from(child.id());
    drop(child.stdin.take());
    child.wait().unwrap();
    drop(child);
    // `true` unties at once, so nothing is killed even if the id were in use again
    assert_ne!(sol::tie(pid, true), 0, "a process that is gone");
}

// `child_ended` sees the end of a child without waiting for it.
fn ends_seen() {
    let mut child = waiter();
    let pid = i64::from(child.id());
    assert!(!sol::ended(pid));
    drop(child.stdin.take());
    let start = std::time::Instant::now();
    while !sol::ended(pid) {
        assert!(start.elapsed().as_secs() < 20, "the end is not seen");
        std::thread::yield_now();
    }
    assert!(child.wait().unwrap().success());
    for other in [-1, 0, 1, 1 << 32] {
        assert!(!sol::ended(other), "{other}");
    }
}

// Processes started and read to their end while ties are held: a watcher that kept a pipe of one of them would keep
// its output from ending.
fn spawns_while_tied() {
    let mut kept = waiter();
    let pid = i64::from(kept.id());
    let (done, finished) = std::sync::mpsc::channel();
    let spawners = 4;
    for _ in 0..spawners {
        let done = done.clone();
        std::thread::spawn(move || {
            for _ in 0..25 {
                assert!(sol::output_size(SHELL.0, SHELL.1, "echo pruv") >= 4);
            }
            done.send(()).unwrap();
        });
    }
    let mut ties = std::collections::VecDeque::new();
    let mut left = spawners;
    let mut made = 0;
    while left > 0 {
        // Watchers keep starting while the spawners run. Windows nests one more job with every tie of the same
        // process and refuses before a hundred, so their number is bounded.
        if made < 50 {
            made += 1;
            let mut err = 0;
            ties.push_back(pruv_host::tether(pid, &mut err).expect("tether"));
            if ties.len() > 8 {
                pruv_host::untether(ties.pop_front().unwrap());
            }
        }
        match finished.recv_timeout(std::time::Duration::from_millis(1)) {
            Ok(()) => left -= 1,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(e) => panic!("a spawner failed: {e}"),
        }
    }
    ties.into_iter().for_each(pruv_host::untether);
    assert!(!ended_within(&mut kept, std::time::Duration::from_millis(100)));
    kept.kill().unwrap();
    kept.wait().unwrap();
}

// The process holding a tie is killed while a child it started after the tie still runs: SIGKILL or TerminateProcess,
// or with `group` a signal to its whole process group.
fn owner_killed(group: bool) {
    let here = std::env::temp_dir().join(format!("pruv_sys_hold_{}_{group}", std::process::id()));
    std::fs::create_dir(&here).unwrap();
    let ready = here.join("ready");
    let mut orphan = waiter();
    let input = orphan.stdin.take();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .env(ROLE, format!("hold {}", orphan.id()))
        .current_dir(&here);
    #[cfg(unix)]
    if group {
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    }
    let mut holder = command.spawn().unwrap();
    let start = std::time::Instant::now();
    while !ready.exists() {
        assert!(holder.try_wait().unwrap().is_none(), "the holder ended");
        assert!(start.elapsed().as_secs() < 30, "the holder is not ready");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!ended_within(&mut orphan, std::time::Duration::from_millis(100)));
    if group {
        let status = Command::new("/bin/sh")
            .args(["-c", "kill -s KILL -- \"-$1\"", "sh"])
            .arg(holder.id().to_string())
            .status()
            .unwrap();
        assert!(status.success());
    } else {
        holder.kill().unwrap();
    }
    holder.wait().unwrap();
    // the child started by the holder runs for 30 seconds more
    assert!(
        ended_within(&mut orphan, std::time::Duration::from_secs(10)),
        "owner killed, group {group}"
    );
    assert_killed(orphan.wait().unwrap());
    drop(input);
    std::fs::remove_file(ready).unwrap();
    // Windows may hold the folder while the holder's job ends the sleeper
    let _ = std::fs::remove_dir(&here);
}

fn main() {
    match std::env::var(ROLE).ok().as_deref() {
        Some("ppid") => println!("{}", sol::ppid()),
        Some("args") => {
            let list = sol::args();
            if list.is_empty() {
                println!("refused");
            } else {
                list.iter().for_each(|a| println!("{a:?}"));
            }
        }
        Some("cat") => assert!(sol::copy_input() >= 0),
        // --- env list ---
        Some("environment") => {
            for (name, value) in std::env::vars_os() {
                println!("{name:?}={value:?}");
            }
        }
        Some("duplicates") => {
            // macOS libraries add this one to the environment when the program starts
            let listed: Vec<(String, String)> = sol::env_names()
                .into_iter()
                .zip(sol::env_values())
                .filter(|(n, _)| n != "__CF_USER_TEXT_ENCODING")
                .collect();
            let want = [
                (ROLE, "duplicates"),
                ("PRUV_SYS_TWICE", "1"),
                ("PRUV_SYS_LAST", "z"),
            ]
            .map(|(n, v)| (n.to_owned(), v.to_owned()));
            assert_eq!(listed, want);
            assert_eq!(sol::env_left_out(), 0);
            assert_eq!(std::env::var("PRUV_SYS_TWICE").unwrap(), "1");
        }
        Some("wait") => {
            let mut rest = Vec::new();
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut rest).unwrap();
        }
        Some(role) if role.starts_with("tie ") => {
            // the tie ends this process with status 0; it returns only when it failed
            sol::tie_and_exit(role[4..].parse().unwrap());
            std::process::exit(3)
        }
        Some(role) if role.starts_with("hold ") => {
            // the sleeper says it runs by making the file `ready`
            #[cfg(unix)]
            let script = ": > ready; exec /bin/sleep 30";
            #[cfg(windows)]
            let script = "type nul > ready & ping -n 30 127.0.0.1 > nul";
            sol::hold(role[5..].parse().unwrap(), SHELL.0, SHELL.1, script);
            std::process::exit(3)
        }
        Some(role) => {
            let code = role.strip_prefix("exit ").unwrap().parse().unwrap();
            println!("before");
            sol::leave(code);
            println!("after");
        }
        None => {
            compare();
            process();
            resident_memory();
            environment();
            uuids();
            command_line();
            streams();
            listed_environment();
            #[cfg(unix)]
            repeated_names();
            exits();
            ties();
            println!("sys ok");
        }
    }
}
