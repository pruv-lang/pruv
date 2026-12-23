use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
// live heap bytes and their peak, to see whether received bytes are queued on the way to the caller's buffer
struct Counting;
static LIVE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);
#[global_allocator]
static ALLOC: Counting = Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() { let n = LIVE.fetch_add(layout.size() as isize, SeqCst) + layout.size() as isize; PEAK.fetch_max(n, SeqCst); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) { LIVE.fetch_sub(layout.size() as isize, SeqCst); System.dealloc(p, layout); }
}
fn main(){
 let child=std::env::var("PRUV_PROC_CHILD").unwrap();
 let _=std::process::Command::new(&child).args(["exit","0"]).status();
 for _ in 0..3 {
  let base=LIVE.load(SeqCst); PEAK.store(base,SeqCst);
  // 2 x 4 MiB read until a 100 ms wait passes with nothing more (the child still runs, waiting for stdin end)
  assert_eq!(sol::read_until_deadline(&child,"4194304",100),8<<20);
  // only where the runtime reads pipes directly (a claimed O_NONBLOCK, R-6l-5e); other targets keep the reader threads
  #[cfg(any(target_os="linux",target_os="android",target_os="macos",target_os="ios",target_os="tvos",target_os="watchos",target_os="visionos",target_os="freebsd",target_os="netbsd",target_os="openbsd",target_os="dragonfly",target_os="solaris",target_os="illumos"))] {
    let grown=PEAK.load(SeqCst)-base;
    // the caller's 64 KiB chunk and small loop state; reader threads add a 64 KiB buffer per stream and queued chunks
    assert!(grown < 112<<10, "received bytes were queued: peak grew by {} bytes", grown);
    eprintln!("peak growth {}", grown);
  }
  assert!(LIVE.load(SeqCst)-base < 1<<16, "bytes left alive after the call: {}", LIVE.load(SeqCst)-base);
  assert_eq!(sol::PRUV_ASYNC_THREADS.load(SeqCst),0);
 }
 println!("async runtime ok");
}
