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
    assert!(!orphan.wait().unwrap().success());
    drop(input);

    kept.kill().unwrap();
    kept.wait().unwrap();
}

fn main() {
    match std::env::var(ROLE).ok().as_deref() {
        Some("ppid") => println!("{}", sol::ppid()),
        Some("wait") => {
            let mut rest = Vec::new();
            std::io::Read::read_to_end(&mut std::io::stdin(), &mut rest).unwrap();
        }
        Some(role) if role.starts_with("tie ") => {
            std::process::exit(sol::tie_and_exit(role[4..].parse().unwrap()) as i32 + 1)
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
            exits();
            ties();
            println!("sys ok");
        }
    }
}
