use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
// live heap bytes and their peak, to see whether the runtime copies the request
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
 let big:Vec<u8>=(0..(8u32<<20)).map(|i|(i%251) as u8).collect();
 for _ in 0..3 {
  let base=LIVE.load(SeqCst); PEAK.store(base,SeqCst);
  let t0=std::time::Instant::now();
  // the 30 ms deadline passes with 8 MiB left unread; stdin is half-closed, the child exits 5, the slot is freed
  assert_eq!(sol::write_then_wait(&child,"1500",&big),5);
  #[cfg(any(unix,windows))] {
    let grown=PEAK.load(SeqCst)-base;
    // a copy of the request (the writer thread's `data.to_vec()`) would add 8 MiB; the pipe write itself adds nothing
    assert!(grown < 1<<20, "the request was copied: peak grew by {} bytes", grown);
    assert!(LIVE.load(SeqCst)-base < 1<<16, "bytes left alive after the call: {}", LIVE.load(SeqCst)-base);
    // no thread holds the request after the deadline
    assert_eq!(sol::PRUV_ASYNC_THREADS.load(SeqCst),0);
    // windows: the grandchild also inherits the child's stdout handle (std spawns with inheritable handles), so the
    // slot ends only when it exits; the write itself is bounded the same way (the memory and thread checks above)
    #[cfg(unix)] assert!(t0.elapsed()<std::time::Duration::from_millis(1000));
    #[cfg(windows)] let _=t0;
  }
  #[cfg(not(any(unix,windows)))] let _=t0; // off unix and windows the writer thread copies the request (R-6l-5b), so only the result is checked
 }
 println!("async runtime ok");
}
