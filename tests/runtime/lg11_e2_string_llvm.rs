extern "C" {
    fn pruv_free_v2(data: *mut u8, cap: i64, size: i64, align: i64);
}

fn main() {
    for a in [3, 0] {
        let text = std::mem::ManuallyDrop::new(sol::describe(a, 4));
        println!("{}", text.as_str());
        // Count the host release of the str returned by either Result arm.
        unsafe { pruv_free_v2(text.as_ptr() as *mut u8, text.capacity() as i64, 1, 1) };
    }
    println!("{}", sol::run_sum(3, 4));
    println!("{}", sol::run_sum(3, -1));
}
