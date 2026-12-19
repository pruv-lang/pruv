use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

struct Counting;
static LARGE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
#[global_allocator]
static ALLOC: Counting = Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() && layout.size() >= 1048576 {
            LARGE.fetch_add(1, SeqCst);
            PEAK.fetch_max(layout.size(), SeqCst);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        if layout.size() >= 1048576 { LARGE.fetch_sub(1, SeqCst); }
        System.dealloc(p, layout);
    }
}

#[cfg(target_os = "linux")]
fn resources() -> (usize, usize) {
    let count = |dir| std::fs::read_dir(dir).unwrap().count();
    (count("/proc/self/fd"), count("/proc/self/task"))
}

#[cfg(target_os = "macos")]
fn resources() -> (usize, usize) {
    extern "C" {
        fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: *mut u64, size: i32) -> i32;
    }
    let mut threads = [0u64; 128];
    let n = unsafe { proc_pidinfo(std::process::id() as i32, 6, 0, threads.as_mut_ptr(), 1024) };
    assert!(n > 0);
    (std::fs::read_dir("/dev/fd").unwrap().count(), n as usize / 8)
}

static STREAM_CHECK: std::sync::Once = std::sync::Once::new();
static BULK: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];

fn bulk_hit(width: usize) {
    BULK[width - 1].fetch_add(1, SeqCst);
}

// Run the generated decoder with exact pipe boundaries on both backends.
// ASCII goes through str::from_utf8, widths 2..=4 through uniform.
fn check_stream(decode: impl Fn(&[&[u8]]) -> String) {
    STREAM_CHECK.call_once(|| {
        let check_hits = |reads: &[&[u8]], width: usize, count: usize| {
            let all = reads.concat();
            let expected = String::from_utf8_lossy(&all);
            assert_eq!(decode(reads), expected);
            for (i, hits) in BULK.iter().enumerate() {
                assert_eq!(hits.swap(0, SeqCst), count * usize::from(i + 1 == width),
                           "width {}, input length {}", i + 1, all.len());
            }
        };
        let check = |reads: &[&[u8]], width: usize| check_hits(reads, width, 1);
        check(&["aé中😀".as_bytes()], 1);
        check(&["中é😀a".as_bytes()], 3);
        check(&[b"a\x80"], 0);
        check(&[b"a\xf0\x8f\xbf\xbf"], 0);
        check(&[b"a\xc3"], 0);
        // Complete the tail and immediately start another non-ASCII scalar.
        assert_eq!(decode(&[b"a\xc3", b"\xa9\xe4\xb8\xadb"]), "aé中b");
        for (i, hits) in BULK.iter().enumerate() {
            assert_eq!(hits.swap(0, SeqCst), usize::from(i == 1 || i == 2));
        }
        check(&[b"a\xed\xa0\x80"], 0);
        check(&[b"a\xf4\x90\x80\x80"], 0);
        check(&[b"a\xe0\x9f\xbf"], 0);
        check(&[&[b'a'; 127]], 0);
        check(&[&[b'a'; 128]], 1);
        check(&["é".repeat(63).as_bytes()], 2);
        check(&["é".repeat(64).as_bytes()], 2);
        check(&["中".repeat(43).as_bytes()], 3);
        check(&["😀".repeat(32).as_bytes()], 4);

        for ch in ["é", "中", "😀"] {
            let width = ch.len();
            let run = ch.repeat(128).into_bytes();
            let at = 80 * width;
            for pos in 1..width {
                let mut bad = run.clone();
                bad[at + pos] = b'A';
                check(&[&bad], 0);
            }
            let mut mixed = run.clone();
            mixed[at..at + width].fill(b'a');
            check(&[&mixed], 0);
            // Leave an invalid byte beyond the last full lane. The suffix
            // scanner must not remove it as an incomplete character.
            let mut uneven = run.clone();
            uneven.push(0xff);
            check(&[&uneven], 0);
            for split in 1..width {
                check_hits(&[&run[..split], &run[split..]], width, 2);
            }
        }
        for (ch, bad) in [("é", 0xc0), ("é", 0xc1)].into_iter()
            .chain((0xf5..=0xff).map(|b| ("😀", b)))
        {
            let mut run = ch.repeat(128).into_bytes();
            run[80 * ch.len()] = bad;
            check(&[&run], 0);
        }
        let mut surrogate = "中".repeat(128).into_bytes();
        surrogate[240..242].copy_from_slice(&[0xed, 0xa0]);
        check(&[&surrogate], 0);
    });
}

// Send raw bytes through the same process fixture on both backends.
// Keep every invalid sequence inside the read, away from the EOF tail.
fn dense_utf8(case: usize) -> Vec<u8> {
    let (ch, invalid): (char, &[u8]) = match case {
        0 => ('é', &[0xc1, 0x80]),
        1 => ('한', &[0xed, 0xa0, 0x80]),
        2 => ('中', &[0xe0, 0x9f, 0x80]),
        3 => ('😀', &[0xf0, 0x8f, 0xbf, 0xbf]),
        4 => ('\u{10ffff}', &[0xf4, 0x90, 0x80, 0x80]),
        _ => ('😀', &[0xf0, 0x90, 0x7f, 0x80]),
    };
    let mut bytes = ch.to_string().repeat(256).into_bytes();
    if case < 6 {
        let start = 200 * invalid.len();
        bytes[start..start + invalid.len()].copy_from_slice(invalid);
    }
    bytes
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("dense-utf8") {
        use std::io::Write;
        let case = std::env::args().nth(2).unwrap().parse().unwrap();
        std::io::stdout().write_all(&dense_utf8(case)).unwrap();
        return;
    }
    if std::env::args_os().len() > 1 {
        let expected = ["x", "12345678", "123456789", "é", "中", "😀"];
        assert!(std::env::args_os().skip(1).eq(expected.map(std::ffi::OsString::from)));
        for (i, value) in expected.iter().enumerate() {
            assert_eq!(std::env::var_os(format!("PRUV_TEST_{i}")).unwrap(), *value);
        }
        assert_eq!(std::env::var_os("LC_ALL").unwrap(), "C");
        return;
    }
    let this = std::env::current_exe().unwrap();
    assert_eq!(sol::literal_bytes(this.to_str().unwrap()), 0);
    for case in 0..7 {
        let args = vec!["dense-utf8".to_owned(), case.to_string()];
        let expected = String::from_utf8_lossy(&dense_utf8(case)).into_owned();
        let cap = expected.len() as i64;
        assert_eq!(sol::capture(this.to_str().unwrap(), &args, cap, &expected), 0);
        assert_eq!(sol::capture(this.to_str().unwrap(), &args, cap - 1, ""), 8);
    }
    assert!(STREAM_CHECK.is_completed(), "missing bulk test hook");
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    let args = vec!["args".to_owned(), "a b".to_owned(), "한".to_owned()];
    assert_eq!(sol::host_args(&file, &args), 1);
    let run = |a, b, c, ms, cap| sol::run(&file, a, b, c, "", ms, cap);
    assert_eq!(run("env", "LC_ALL", "LC_ALL", 3000, 18), 10);
    // At the maximum timeout the Darwin test hook reaps this small writer
    // before NOTE_EXIT registration. ESRCH must still leave both pipes armed.
    #[cfg(target_os = "macos")]
    {
        assert_eq!(run("split_utf8", "", "", 1 << 40, 7), 14);
        // Only stderr exceeds the cap. Dropping it would report success.
        assert_eq!(run("ascii", "5", "1", 1 << 40, 4), 8);
    }
    assert_eq!(run("env", "LC_ALL", "LC_ALL", 3000, 17), 8);
    assert_eq!(run("ascii", "65536", "65536", 3000, 65536), 0);
    // The child can be exiting but not yet waitable when the cap is observed.
    for _ in 0..8 {
        assert_eq!(run("ascii", "65536", "65536", 3000, 65535), 8);
    }
    assert_eq!(run("ascii", "5", "0", 3000, 4), 8);
    const CAP: i64 = 2 * 1024 * 1024;
    let capture = |mode: &str, n: i64, cap, expected: &str| {
        let args = vec![mode.to_owned(), "0".to_owned(), n.to_string()];
        sol::capture(&file, &args, cap, expected)
    };
    for n in [131071, 131072, 131073, 524287, 524288, 524289, CAP] {
        assert_eq!(capture("ascii", n, CAP, &"x".repeat(n as usize)), 0, "size {n}");
    }
    assert_eq!(capture("ascii", CAP + 1, CAP, ""), 8);
    assert_eq!(capture("ascii", CAP + 1, CAP + 1, &"x".repeat(CAP as usize + 1)), 0);
    // Only two bytes remain for the final three-byte replacement.
    assert_eq!(capture("invalid", CAP / 3, CAP, &"�".repeat((CAP / 3) as usize)), 0);
    assert_eq!(capture("invalid", CAP / 3 + 1, CAP, ""), 8);
    // The child's args mode writes the argument and LF in a single block.
    let split = "x".repeat(16383) + "😀";
    let args = vec!["args".to_owned(), split.clone()];
    assert_eq!(sol::capture(&file, &args, CAP, &(split + "\n")), 0);
    // execFile counts UTF-8 bytes after replacement, independently per pipe.
    assert_eq!(run("invalid", "800000", "0", 3000, 2097152), 8);
    assert_eq!(run("invalid", "699050", "1", 3000, 2097152), 0);
    assert_eq!(run("invalid", "1", "1", 3000, 3), 0);
    assert_eq!(run("invalid", "0", "1", 3000, 2), 8);
    assert_eq!(run("split_utf8", "", "", 3000, 7), 14);
    assert_eq!(run("split_utf8", "", "", 3000, 6), 8);
    assert_eq!(run("split_deadline", "", "", 750, 0), 7);
    assert_eq!(run("close_both", "", "", 150, 0), 7);
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        let before = resources();
        for _ in 0..8 {
            assert_eq!(run("close_both", "", "", 60, 0), 7);
            assert_eq!(run("quick", "", "", 3000, 0), 0);
        }
        assert_eq!(resources(), before, "open descriptors or threads changed");
    }
    assert_eq!(run("close_both", "", "", 3000, 0), 0);
    // The child exits after A. A descendant writes B at 200 ms.
    assert_eq!(run("late", "out", "", 95, 2097152), 13);
    assert_eq!(run("late", "out", "partial", 95, 1), 13);
    // If the descendant holds only stderr, stdout EOF flushes the suffix.
    assert_eq!(run("late", "err", "partial", 95, 1), 8);
    assert_eq!(run("orphan", "1000", "", 300, 1), 9);
    assert_eq!(run("late", "out", "", 3000, 2), 12);
    assert_eq!(run("late", "out", "", 3000, 1), 8);
    assert_eq!(run("late", "err", "", 3000, 1), 8);
    assert_eq!(run("echo", "", "", 3000, 0), 0);
    assert_eq!(sol::open_input(&file), 7);
    // A descendant that inherited stdin writes B only after stdin EOF. The
    // parent closes its write end once the direct child has exited.
    let started = std::time::Instant::now();
    assert_eq!(sol::late_input(&file), 12);
    let elapsed = started.elapsed().as_millis();
    assert!(elapsed < 2500, "stdin EOF waited for the deadline: {elapsed} ms");
    for (n, mode, ms, cap, expected) in [
        ("200", "normal", 3000, 512, 11),
        // The leader writes "ok" and exits. On timeout or overflow the
        // 8 s leaf must disappear within 2 s even after the leader exits.
        ("8000", "normal", 1000, 512, 11),
        ("8000", "normal", 3000, 1, 8),
        ("0", "hold", 1000, 512, 7),
        ("1024", "hold", 4000, 512, 8),
    ] {
        let started = std::time::Instant::now();
        assert_eq!(run("pipe_holder", n, mode, ms, cap), expected);
        if expected == 11 {
            // Return on EOF for the short writer, or at the deadline for the
            // 8 s writer. Waiting for its natural exit must not pass.
            let elapsed = started.elapsed().as_millis();
            if n == "200" { assert!(elapsed < 2500, "late EOF return: {elapsed} ms"); }
            else { assert!((900..5000).contains(&elapsed), "deadline return: {elapsed} ms"); }
        }
        let pid = std::fs::read_to_string("leaf.pid").unwrap().parse::<i64>().unwrap();
        std::fs::remove_file("leaf.pid").unwrap();
        assert!(pid > 1);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while sol::alive(pid) {
            assert!(std::time::Instant::now() < until, "grandchild {pid} still holds stdout");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    #[cfg(unix)]
    {
        PEAK.store(0, SeqCst);
        assert_eq!(run("ascii", "0", "1048576", 3000, 1048576), 0);
        assert!(PEAK.load(SeqCst) >= 1048576);
        assert_eq!(LARGE.load(SeqCst), 0, "stdout retained after return");
    }
    // The final byte must not double the owned capture past the decoded limit.
    PEAK.store(0, SeqCst);
    assert_eq!(run("ascii", "0", "1048577", 3000, 1048577), 15);
    assert_eq!(PEAK.load(SeqCst), 1048577);
    assert_eq!(LARGE.load(SeqCst), 0);
    assert_eq!(run("sleep", "", "", 100, 0), 7);
    assert_eq!(run("exit", "1", "", 3000, 0), 9);
    assert_eq!(run("exit", "0", "", 3000, 0), 0);
    assert_eq!(run("quick", "", "", 0, 0), 1);
    assert_eq!(run("quick", "", "", 3000, -1), 1);
    assert_eq!(sol::run(&file, "quick", "", "", "missing-dir", 3000, 0), 2);
}
