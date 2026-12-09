// C calls of pruv_abi_f: valid arguments run the body; a bad Vec descriptor (len > cap) with a bad length of `a` reports the length
#[repr(C)]
struct Raw { data: *mut f64, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(x: f64, v: *mut Raw, a: *const f64, an: i64) -> f64; }
fn main() {
    let mut d = [2.0f64];
    let a = [3.0f64];
    unsafe {
        let mut v = Raw { data: d.as_mut_ptr(), len: 1, cap: 1 };
        println!("{}", pruv_abi_f(1.0, &mut v, a.as_ptr(), 1));
        let mut w = Raw { data: d.as_mut_ptr(), len: 2, cap: 1 };
        println!("{}", pruv_abi_f(1.0, &mut w, ::std::ptr::null(), -1));
    }
}
