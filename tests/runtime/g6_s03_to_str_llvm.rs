extern "C" {
    fn pruv_free_v2(data: *mut u8, cap: i64, size: i64, align: i64);
}

fn main() {
    for text in ["hello", "héllo wörld", ""] {
        // The generated binding owns the returned allocation. Release it through
        // the counted runtime allocator so the host-side free is observable.
        let s = std::mem::ManuallyDrop::new(sol::roundtrip(text));
        if s.is_empty() {
            println!("[] 0");
        } else {
            println!("{} {}", s.as_str(), s.len());
            unsafe { pruv_free_v2(s.as_ptr() as *mut u8, s.capacity() as i64, 1, 1) };
        }
    }
    println!("{}", sol::twice_len("日本"));
    println!("{}", sol::twice_len("ab"));
}
