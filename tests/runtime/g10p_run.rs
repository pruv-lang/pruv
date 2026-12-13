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

fn main() {
    let file = std::env::var("PRUV_PROC_CHILD").unwrap();
    let args = vec!["args".to_owned(), "a b".to_owned(), "한".to_owned()];
    assert_eq!(sol::host_args(&file, &args), 1);
    let run = |a, b, c, ms, cap| sol::run(&file, a, b, c, "", ms, cap);
    assert_eq!(run("env", "LC_ALL", "LC_ALL", 3000, 18), 10);
    assert_eq!(run("env", "LC_ALL", "LC_ALL", 3000, 17), 8);
    assert_eq!(run("errout", "65536", "65536", 3000, 131072), 0);
    assert_eq!(run("errout", "65536", "65536", 3000, 131071), 8);
    assert_eq!(run("close_both", "", "", 150, 0), 7);
    // On Windows the runner cannot remove a still-running fixture executable.
    // The Node test covers inherited pipes there using the installed Node binary.
    #[cfg(unix)]
    {
        PEAK.store(0, SeqCst);
        assert_eq!(run("orphan_out", "2400", "1048576", 800, 1048576), 7);
        assert!(PEAK.load(SeqCst) >= 1048576);
        assert_eq!(LARGE.load(SeqCst), 0, "stdout retained past timeout");
    }
    assert_eq!(run("sleep", "", "", 100, 0), 7);
    assert_eq!(run("exit", "1", "", 3000, 0), 9);
    assert_eq!(run("exit", "0", "", 3000, 0), 0);
    assert_eq!(run("quick", "", "", 0, 0), 1);
    assert_eq!(run("quick", "", "", 3000, -1), 1);
    assert_eq!(sol::run(&file, "quick", "", "", "missing-dir", 3000, 0), 2);
}
