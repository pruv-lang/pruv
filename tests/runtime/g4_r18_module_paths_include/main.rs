// The generated Rust is included at the crate root next to the host's own `alloc` and `x`.
extern crate alloc;
include!("@GEN@");

mod x {
    pub fn host() -> i64 {
        40
    }
}

fn main() {
    let v: alloc::vec::Vec<i64> = alloc::vec![1, 2];
    let b: pruv_paths::alloc::Block = block(3);
    let s: pruv_paths::x::Spot = spot(4);
    let e: catalog::Entry = entry(5);
    println!("{}", v.len() as i64 + b.n);
    println!("{}", x::host() + s.s);
    println!("{}", e.e);
}
