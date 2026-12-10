// a read-only anonymous mapping that is never touched: the String's buffer is valid memory, so its length can be > 2^40
fn reserve(bytes: usize) -> *mut u8 {
    extern "C" { fn mmap(a: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8; }
    #[cfg(target_os = "macos")]
    const FLAGS: i32 = 0x1000 | 0x2 | 0x40; // MAP_ANON | MAP_PRIVATE | MAP_NORESERVE
    #[cfg(not(target_os = "macos"))]
    const FLAGS: i32 = 0x20 | 0x2 | 0x4000; // MAP_ANONYMOUS | MAP_PRIVATE | MAP_NORESERVE
    let p = unsafe { mmap(std::ptr::null_mut(), bytes, 1, FLAGS, -1, 0) };
    // abort, not panic: unwinding would drop an earlier mapping through the global allocator
    if p as isize == -1 { eprintln!("mmap failed"); std::process::abort(); }
    p
}

fn main() {
    let n = (1usize << 40) + 1;
    // never dropped (the mappings are not heap blocks)
    let huge = || unsafe { String::from_raw_parts(reserve(n), n, n) };
    let q = std::mem::ManuallyDrop::new(vec![
        sol::Q { id: "a".to_string(), tag: huge(), subs: vec![sol::S { name: huge() }] },
        sol::Q { id: "bb".to_string(), tag: "x".to_string(), subs: vec![sol::S { name: huge() }] },
    ]);
    println!("{}", sol::find_id_len(&q, "x"));
    println!("{}", sol::find_id_len(&q, "y"));
}
