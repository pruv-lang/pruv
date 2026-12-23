// C calls of pruv_abi_f: separate storage runs the body; Vec data equal to the inout record stops (exit 101)
#[repr(C)]
struct R { x: f64 }
#[repr(C)]
struct Raw { data: *mut f64, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(r: *mut R, v: *mut Raw) -> f64; }
fn main() {
    let mut r = R { x: 5.0 };
    let mut d = [7.0f64];
    unsafe {
        let mut v = Raw { data: d.as_mut_ptr(), len: 1, cap: 1 };
        let y = pruv_abi_f(&mut r, &mut v);
        println!("{} {}", y, r.x);
        let mut w = Raw { data: &mut r.x, len: 1, cap: 1 };
        println!("{}", pruv_abi_f(&mut r, &mut w));
    }
}
