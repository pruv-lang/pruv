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
const LIMIT: usize = 2 << 20;
static FULL_ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FULL_LIVE: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static INTERMEDIATE: AtomicUsize = AtomicUsize::new(0);
struct Counting;
#[global_allocator]
static ALLOC: Counting = Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = System.alloc(layout);
        if !p.is_null() && layout.size() == RACE_CAP { LIVE.fetch_add(1, SeqCst); }
        if !p.is_null() && layout.size() == LIMIT {
            FULL_ALLOCS.fetch_add(1, SeqCst);
            FULL_LIVE.fetch_add(1, SeqCst);
        }
        #[cfg(windows)]
        if matches!(layout.size(), 262_144 | 524_288) { INTERMEDIATE.fetch_add(1, SeqCst); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        if layout.size() == RACE_CAP { LIVE.fetch_sub(1, SeqCst); }
        if layout.size() == LIMIT { FULL_LIVE.fetch_sub(1, SeqCst); }
        System.dealloc(p, layout);
    }
}

fn main() {
    // Dense UTF-8 at the beginning, middle and end hides expanding ASCII
    // between those regions. Four-byte scalars each need two UTF-16 units.
    let uneven = || {
        let dense = "\u{d55c}\u{1f600}".repeat(2048);
        (dense.clone() + &"x".repeat(120000)).repeat(2) + &dense
    };
    if let Some(mode) = std::env::args().nth(1) {
        use std::io::Write;
        // Produce a medium string that expands in UTF-16, or keep the pipe
        // open after writing enough to force the spare to be taken.
        if mode == "uneven" {
            std::io::stdout().write_all(uneven().as_bytes()).unwrap();
            return;
        }
        if mode == "latin" {
            std::io::stdout().write_all("\u{e9}abc".repeat(61440).as_bytes()).unwrap();
            return;
        }
        std::io::stdout().write_all("\u{d55c}abc".repeat(51200).as_bytes()).unwrap();
        if mode == "hold" { std::thread::sleep(Duration::from_secs(15)); }
        return;
    }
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
    let initial = FULL_ALLOCS.load(SeqCst);
    assert_eq!(capture(512, LIMIT).capacity(), 512);
    assert_eq!(capture(SMALL, LIMIT).capacity(), SMALL);
    assert_eq!(FULL_ALLOCS.load(SeqCst), initial);
    let medium = capture(SMALL + 1, LIMIT);
    assert_eq!(FULL_ALLOCS.load(SeqCst), initial + usize::from(cfg!(windows)));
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

    // No callback has returned the first result yet. A separate medium
    // capture must neither displace it nor claim its full-capacity callback.
    let full = capture(LIMIT, LIMIT);
    let give_full = scope.recycler(&full).unwrap();
    let original = full.as_ptr();
    let this = std::env::current_exe().unwrap();
    let this = this.to_str().unwrap();
    let mixed = || {
        let text = output(this, &vec!["mixed".into()], LIMIT as i64).unwrap();
        assert_eq!(text, "\u{d55c}abc".repeat(51200));
        #[cfg(windows)]
        assert_eq!(text.capacity(), text.encode_utf16().count() * 2);
        assert!(scope.recycler(&text).is_none());
    };
    mixed();
    assert!(spare().is_none());
    assert_eq!(full.as_ptr(), original);
    assert_eq!(FULL_LIVE.load(SeqCst), 1);
    give_full(full.into_bytes());
    #[cfg(windows)]
    {
        let before = FULL_ALLOCS.load(SeqCst);
        let latin = output(this, &vec!["latin".into()], LIMIT as i64).unwrap();
        assert_eq!(latin, "\u{e9}abc".repeat(61440));
        assert_eq!(latin.capacity(), latin.len());
        assert!(scope.recycler(&latin).is_none());
        let medium = capture(300 * 1024, LIMIT);
        assert_eq!(medium.capacity(), medium.len());
        assert!(scope.recycler(&medium).is_none());
        assert_eq!(spare().as_ref().unwrap().1.as_ptr(), original);
        // A later full result must not lend its eligibility to an earlier
        // compact result of the same capacity in this entry.
        let a = output(this, &vec!["mixed".into()], LIMIT as i64).unwrap();
        assert_eq!(a, "\u{d55c}abc".repeat(51200));
        assert_eq!(a.capacity(), 409600);
        let b = capture(409600, 409600);
        assert!(scope.recycler(&a).is_none());
        assert!(scope.recycler(&b).is_some());
        assert_eq!(spare().as_ref().unwrap().1.as_ptr(), original);
        let skewed = output(this, &vec!["uneven".into()], LIMIT as i64).unwrap();
        assert_eq!(skewed, uneven());
        assert_eq!(skewed.capacity(), skewed.encode_utf16().count() * 2);
        assert!(scope.recycler(&skewed).is_none());
        assert_eq!(spare().as_ref().unwrap().1.as_ptr(), original);
        let large = capture(1536 * 1024, LIMIT);
        assert_eq!(large.as_ptr(), original);
        assert_eq!(a, "\u{d55c}abc".repeat(51200));
        assert_eq!(skewed, uneven());
        assert_eq!(FULL_ALLOCS.load(SeqCst), before);
        assert!(medium.bytes().all(|b| b == b'x'));
        scope.recycler(&large).unwrap()(large.into_bytes());
    }
    // Overflow and timeout both consume the spare, then release it on error.
    // The held result of equal capacity must not inherit a stale callback.
    let mut held = String::with_capacity(LIMIT);
    held.push_str(&"x".repeat(SMALL + 1));
    for code in [8, 7] {
        if code == 7 { recycle(Vec::with_capacity(LIMIT)); }
        let before = FULL_ALLOCS.load(SeqCst);
        assert_eq!(FULL_LIVE.load(SeqCst), 2);
        let got = if code == 8 {
            failure(&child, &vec!["ascii".into(), "0".into(), (LIMIT + 1).to_string()], 5000, LIMIT as i64)
        } else {
            failure(this, &vec!["hold".into()], 1500, LIMIT as i64)
        };
        assert_eq!(got, code);
        assert!(spare().is_none());
        assert_eq!(FULL_ALLOCS.load(SeqCst), before);
        assert_eq!(FULL_LIVE.load(SeqCst), 1);
        assert!(scope.recycler(&held).is_none());
    }
    drop(held);
    assert_eq!(FULL_LIVE.load(SeqCst), 0);

    // A matching capacity alone is insufficient with a different decoded limit.
    let partial = capture(1536 * 1024, 4 << 20);
    assert_eq!(partial.capacity(), 2 << 20);
    assert!(scope.recycler(&partial).is_none());

    // The host can opt in after unmanaged use. Claim only one alarm,
    // simulate its ticks and verify that renewal moves the next deadline.
    recycle(Vec::with_capacity(RACE_CAP));
    let alarm = Alarm::claim().unwrap();
    assert!(Alarm::claim().is_none());
    assert_eq!(Alarm::delay(), Duration::from_secs(5));
    assert!(alarm.remaining().is_some());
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
    // Empty tick, close, then a late return. Once a new owner is watching,
    // even the previous owner's callback can populate the monitored slot.
    let first = Alarm::claim().unwrap();
    let old = capture(RACE_CAP, RACE_CAP);
    let late = scope.recycler(&old).unwrap();
    assert!(first.remaining().is_none());
    drop(first);
    recycle(Vec::with_capacity(RACE_CAP));
    assert!(spare().is_none());
    let second = Alarm::claim().unwrap();
    late(old.into_bytes());
    assert!(second.remaining().is_some());
    drop(second);
    assert_eq!(LIVE.load(SeqCst), 0);

    // Rendezvous before releasing either claim. Force each ordering of
    // teardown and return, then let them race without ordering.
    for round in 0..24 {
        let start = Barrier::new(2);
        let (a, b) = std::thread::scope(|s| {
            let peer = s.spawn(|| { start.wait(); Alarm::claim() });
            start.wait();
            (Alarm::claim(), peer.join().unwrap())
        });
        assert_ne!(a.is_some(), b.is_some());
        let owner = a.or(b).unwrap();
        let give = || recycle(Vec::with_capacity(RACE_CAP));
        std::thread::scope(|s| {
            match round % 3 {
                0 => { s.spawn(give).join().unwrap(); assert!(owner.remaining().is_some()); drop(owner); }
                1 => { drop(owner); s.spawn(give).join().unwrap(); }
                _ => { s.spawn(|| { start.wait(); give(); }); start.wait(); drop(owner); }
            }
        });
        assert!(spare().is_none());
        assert_eq!(LIVE.load(SeqCst), 0);
    }
}
