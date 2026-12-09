// LLVM host driver: the --rust-bindings wrapper returns the record in the native layout (`pruv_elements`);
// g16_rt_deep_entry_result.rs is hand Rust.
fn main() {
    let o = sol::make();
    println!("{} {} {} {} {}", o.child.child.name.as_str(), o.child.child.n, o.child.flag, o.tail.as_str(), sol::total(&o));
}
