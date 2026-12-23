// Raw C calls: field bytes 0 / 1 give the body's answer; the byte 2 stops the process (exit 101) before the body
#[repr(C)]
struct Select { enabled: u8, n: i64 }
extern "C" { fn pruv_abi_choose(s: *const Select, x: f64) -> f64; }
fn main() {
    unsafe {
        let a = Select { enabled: 1, n: 0 };
        let b = Select { enabled: 0, n: 0 };
        println!("{} {}", pruv_abi_choose(&a, 9.0), pruv_abi_choose(&b, 9.0));
        let bad = Select { enabled: 2, n: 0 };
        println!("{}", pruv_abi_choose(&bad, 9.0));
    }
}
