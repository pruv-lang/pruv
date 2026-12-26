use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};

struct Count;
static LIVE: AtomicIsize = AtomicIsize::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(1, SeqCst);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(1, SeqCst);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static COUNT: Count = Count;

fn main() {
    sol::run(); // the first run also fills the process-wide caches
    let before = LIVE.load(SeqCst);
    sol::run();
    // a joined worker may still be releasing its thread handle
    for _ in 0..1000 {
        if LIVE.load(SeqCst) <= before {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    eprintln!("live change {}", LIVE.load(SeqCst) - before);
}
