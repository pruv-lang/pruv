// Exercise the same host hooks as the external-string wrapper, without Node.
include!("@GEN@");

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::{Barrier, atomic::{AtomicUsize, Ordering::SeqCst}};
use std::time::{Duration, Instant};
use pruv_impl::pruv_proc_output::{enter, spare, Alarm};

// Track just the two competing allocations, including the one the slot rejects.
const RACE_CAP: usize = 640 * 1024 + 3;
static LIVE: AtomicUsize = AtomicUsize::new(0);
// GlobalAlloc's default realloc goes through alloc as well.
#[cfg(windows)]
static INTERMEDIATE: AtomicUsize = AtomicUsize::new(0);
struct Counting;
#[global_allocator]
static ALLOC: Counting = Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() && layout.size() == RACE_CAP { LIVE.fetch_add(1, SeqCst); }
        #[cfg(windows)]
        if matches!(layout.size(), 262_144 | 524_288) { INTERMEDIATE.fetch_add(1, SeqCst); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        if layout.size() == RACE_CAP { LIVE.fetch_sub(1, SeqCst); }
        System.dealloc(p, layout);
    }
}

fn main() {
    let child = std::env::var("PRUV_PROC_CHILD").unwrap();
    let capture = |n: usize, cap: usize| {
        let args = vec!["ascii".to_owned(), "0".to_owned(), n.to_string()];
        let text = output(&child, &args, cap as i64).unwrap();
        assert_eq!(text.len(), n);
        assert!(text.bytes().all(|b| b == b'x'));
        text
    };
    let scope = enter();
    const SMALL: usize = 128 * 1024;
    for n in [SMALL - 1, SMALL] {
        let short = capture(n, n);
        assert_eq!(short.capacity(), n);
        assert!(scope.recycler(&short).is_none());
    }
    // No spare yet. Windows must skip both intermediate buffers at the
    // ceiling without promoting small results or changing other targets.
    const LIMIT: usize = 2 << 20;
    assert_eq!(capture(512, LIMIT).capacity(), 512);
    assert_eq!(capture(SMALL, LIMIT).capacity(), SMALL);
    let medium = capture(SMALL + 1, LIMIT);
    assert_eq!(medium.capacity(), if cfg!(windows) { SMALL + 1 } else { 2 * SMALL });
    assert!(scope.recycler(&medium).is_none());
    drop(medium);
    assert_eq!(capture(4 * SMALL, LIMIT).capacity(), 4 * SMALL);
    assert_eq!(capture(4 * SMALL + 1, LIMIT).capacity(), LIMIT);
    #[cfg(windows)]
    {
        let before = INTERMEDIATE.load(SeqCst);
        assert_eq!(capture(1536 * 1024, LIMIT).capacity(), LIMIT);
        assert_eq!(INTERMEDIATE.load(SeqCst), before);
    }
    // Smaller caps should not trigger a speculative full reservation.
    assert_eq!(capture(272 * 1024, 1 << 20).capacity(), 512 * 1024);
    assert_eq!(capture(528 * 1024, 1536 * 1024).capacity(), 1 << 20);
    let cap = 768 * 1024 + 1;
    let first = capture(cap, cap);
    let recycle = scope.recycler(&first).unwrap();
    let address = first.as_ptr() as usize;
    recycle(first.into_bytes());

    // An unmatched request must leave the slot intact. Keep this result live.
    let other = capture(512 * 1024, 512 * 1024);
    assert_ne!(other.as_ptr() as usize, address);
    // Cross the reuse threshold before the full-reserve threshold. Plain
    // growth would give 256 KiB even if the allocator reused the address.
    let next = capture(128 * 1024 + 1, cap);
    assert_eq!(next.capacity(), cap);
    assert_eq!(next.as_ptr() as usize, address);
    assert!(scope.recycler(&next).is_some());
    assert_eq!(other.len(), 512 * 1024);

    // A failed command must clear the previous success even while it is live.
    let args = vec!["ascii".to_owned(), "0".to_owned(), "1".to_owned()];
    assert!(output(&child, &args, 0).is_none());
    assert!(scope.recycler(&next).is_none());

    // Return callbacks may outlive the command that supplied them.
    recycle(next.into_bytes());
    let replacement = capture(other.len(), other.len());
    let replaced = replacement.as_ptr();
    scope.recycler(&replacement).unwrap()(replacement.into_bytes());
    assert_eq!(spare().as_ref().unwrap().1.as_ptr(), replaced);
    // Bypass recycler's size gate with a previously obtained callback.
    recycle(Vec::with_capacity((2 << 20) + 1));
    assert_eq!(spare().as_ref().unwrap().1.as_ptr(), replaced);

    // Equal capacity keeps the vacant buffer but renews its lease.
    spare().as_mut().unwrap().0 = Instant::now() - Duration::from_secs(2);
    let before = Instant::now();
    recycle(other.into_bytes());
    {
        let slot = spare();
        let (at, bytes) = slot.as_ref().unwrap();
        assert!(*at >= before);
        assert_eq!(bytes.as_ptr(), replaced);
    }

    // Inject an old return time without sleeping or shortening the production TTL.
    spare().as_mut().unwrap().0 = Instant::now() - Duration::from_secs(5);
    let expired = capture(SMALL + 1, 512 * 1024);
    assert_eq!(expired.capacity(), 2 * SMALL);
    assert!(spare().is_none());

    let a = capture(RACE_CAP, RACE_CAP);
    let give_a = scope.recycler(&a).unwrap();
    let b = capture(RACE_CAP, RACE_CAP);
    let give_b = scope.recycler(&b).unwrap();
    let addresses = [a.as_ptr(), b.as_ptr()];
    assert_ne!(addresses[0], addresses[1]);
    assert_eq!(LIVE.load(SeqCst), 2);
    let start = Barrier::new(2);
    std::thread::scope(|s| {
        for (give, bytes) in [(give_a, a.into_bytes()), (give_b, b.into_bytes())] {
            let start = &start;
            s.spawn(move || { start.wait(); give(bytes); });
        }
    });
    assert_eq!(LIVE.load(SeqCst), 1);
    let winner = spare().as_ref().unwrap().1.as_ptr();
    assert!(addresses.contains(&winner));
    let taken = capture(SMALL + 1, RACE_CAP);
    assert_eq!(taken.as_ptr(), winner);
    assert_eq!(taken.capacity(), RACE_CAP);
    assert!(spare().is_none());
    drop(taken);
    assert_eq!(LIVE.load(SeqCst), 0);

    // Same capacity as the preceding result, but a different decoded limit.
    let full = capture(2 << 20, 2 << 20);
    assert!(scope.recycler(&full).is_some());
    drop(full);
    let partial = capture(1536 * 1024, 4 << 20);
    assert_eq!(partial.capacity(), 2 << 20);
    assert!(scope.recycler(&partial).is_none());

    // The host can opt in after unmanaged use. Claim only one alarm,
    // simulate its ticks and verify that renewal moves the next deadline.
    let alarm = Alarm::claim().unwrap();
    assert!(Alarm::claim().is_none());
    assert_eq!(Alarm::delay(), Duration::from_secs(5));
    assert!(alarm.remaining().is_none());
    recycle(Vec::with_capacity(RACE_CAP));
    assert_eq!(LIVE.load(SeqCst), 1);
    spare().as_mut().unwrap().0 = Instant::now() - Duration::from_secs(2);
    let left = alarm.remaining().unwrap();
    assert!(left <= Duration::from_secs(3));
    recycle(Vec::with_capacity(RACE_CAP));
    assert!(alarm.remaining().unwrap() > left);
    assert_eq!(LIVE.load(SeqCst), 1);
    spare().as_mut().unwrap().0 = Instant::now() - Alarm::delay();
    assert!(alarm.remaining().is_none());
    assert_eq!(LIVE.load(SeqCst), 0);
    recycle(Vec::with_capacity(RACE_CAP));
    drop(alarm);
    assert_eq!(LIVE.load(SeqCst), 0);
    // A late finalizer may run after host teardown.
    recycle(Vec::with_capacity(RACE_CAP));
    assert!(spare().is_none());
    assert_eq!(LIVE.load(SeqCst), 0);
    // A racing return must never outlive the alarm, in either lock order.
    let next = Alarm::claim().unwrap();
    recycle(Vec::with_capacity(RACE_CAP));
    assert_eq!(LIVE.load(SeqCst), 1);
    let start = Barrier::new(2);
    std::thread::scope(|s| {
        s.spawn(|| { start.wait(); recycle(Vec::with_capacity(RACE_CAP)); });
        start.wait();
        drop(next);
    });
    assert!(spare().is_none());
    assert_eq!(LIVE.load(SeqCst), 0);
    drop(Alarm::claim().unwrap());
}
