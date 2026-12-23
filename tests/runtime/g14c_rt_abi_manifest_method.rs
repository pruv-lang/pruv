extern "C" { fn pruv_abi_f(k: i64) -> i64; }
fn main() { println!("{}", unsafe { pruv_abi_f(7) }); }
