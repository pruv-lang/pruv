// a read-only anonymous mapping that is never touched: its bytes are valid memory, so a length can be > 2^40
fn reserve(bytes: usize) -> *mut u8 {
    extern "C" { fn mmap(a: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8; }
    #[cfg(target_os = "macos")]
    const FLAGS: i32 = 0x1000 | 0x2 | 0x40; // MAP_ANON | MAP_PRIVATE | MAP_NORESERVE
    #[cfg(not(target_os = "macos"))]
    const FLAGS: i32 = 0x20 | 0x2 | 0x4000; // MAP_ANONYMOUS | MAP_PRIVATE | MAP_NORESERVE
    let p = unsafe { mmap(std::ptr::null_mut(), bytes, 1, FLAGS, -1, 0) };
    // abort, not panic: unwinding would drop the mapping through the global allocator
    if p as isize == -1 { eprintln!("mmap failed"); std::process::abort(); }
    p
}

fn main() {
    let n = (1usize << 40) + 1;
    let rows = std::mem::ManuallyDrop::new(vec![vec!["ab".to_string(), unsafe { String::from_raw_parts(reserve(n), n, n) }]]);
    println!("{}", sol::cell_len(&rows, 0, 0));
    println!("{}", sol::cell_len(&rows, 0, 1));
}
