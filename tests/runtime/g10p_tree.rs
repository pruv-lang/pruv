#[cfg(target_os = "linux")]
mod allocations {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counting;
    #[global_allocator]
    static ALLOC: Counting = Counting;
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            System.alloc(layout)
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { System.dealloc(ptr, layout); }
    }

    pub fn count() -> usize { CALLS.load(Relaxed) }
}

fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    let pid = i64::from(std::process::id());
    assert_eq!(sol::launch_env(&file, "PRUV_LAUNCH"), 21);
    assert_eq!(sol::launch_env(&file, "x=y"), -1);
    for group in [false, true] {
        assert_eq!(sol::hangup(&file, group), if cfg!(windows) { 1 } else { -1 });
    }
    assert!(!sol::independent(""));
    assert!(sol::independent(&file));
    assert!(sol::duplex(&file, false));
    assert!(sol::duplex(&file, true));
    let input = if cfg!(windows) { "abc\r" } else { "abc\n" };
    assert_eq!(sol::terminal(&file, "", 0, false, input), -1);
    assert_eq!(sol::terminal(&file, "", 32768, false, input), -1);
    assert_eq!(sol::terminal(&file, "", 80, true, input), 92);
    assert_eq!(sol::terminal(&file, "", 80, false, input), 22);
    #[cfg(windows)]
    {
        // Use the child PATH from a different working directory, with and without .exe.
        let exe = std::path::Path::new(&file);
        let path = exe.parent().unwrap().to_str().unwrap();
        for name in [exe.file_name().unwrap(), exe.file_stem().unwrap()] {
            assert_eq!(sol::terminal(name.to_str().unwrap(), path, 80, false, input), 22);
        }
        // An empty PATH still permits Windows system commands.
        assert_eq!(sol::terminal("cmd.exe", "", 80, true, input), 92);
    }
    assert_eq!(sol::direct(&file, "direct", ".", false), 7);
    assert_eq!(sol::direct(&file, "sleep", "", true), if cfg!(windows) { 1 } else { -9 });
    assert_eq!(sol::direct("", "quick", "", false), -1);
    assert_eq!(sol::direct(&file, "quick", "no-such-directory", false), -2);
    assert!(!sol::marker(0, ""));
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
        let ticks = stat.rsplit_once(')').unwrap().1.split_whitespace().nth(19).unwrap();
        let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap();
        let full = format!("{}:{ticks}", boot.trim());
        // Field 2 can contain arbitrary bytes, including ')' and newlines.
        std::fs::write("/proc/self/comm", b"foo) (\xff\n)").unwrap();
        assert!(sol::marker(pid, ticks));
        assert!(sol::start_matches(pid, &full));
        // Allow the result and the LLVM shim's copy, but no read buffers.
        let before = allocations::count();
        assert!(sol::marker(pid, ticks));
        assert!(allocations::count() - before <= 2, "marker allocated a read buffer");
        let before = allocations::count();
        assert!(sol::start_matches(pid, &full));
        assert!(allocations::count() - before <= 2, "start ID allocated a read buffer");
    }
    #[cfg(not(target_os = "linux"))]
    assert!(sol::marker(pid, ""));
    for group in [false, true] {
        for force in [false, true] {
            assert!(sol::control(&file, group, force));
        }
    }
    assert!(sol::close_exited(&file));
    assert!(sol::close_exited(""));
    assert!(!sol::control("", true, true));
}
