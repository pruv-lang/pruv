// Raw C calls: separate storage runs the body; `a` overlapping `v`'s data with len > cap for `v` reports the descriptor
#[repr(C)]
struct Desc { data: *mut i64, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(a: *mut i64, an: i64, v: *const Desc, u: *const u16, un: i64); }
fn main() {
    let mut a = [0i64];
    let mut vs = [1i64, 2];
    let us = [9u16];
    let v = Desc { data: vs.as_mut_ptr(), len: 2, cap: 2 };
    unsafe {
        pruv_abi_f(a.as_mut_ptr(), 1, &v, us.as_ptr(), 1);
        println!("{}", a[0]);
        let vb = Desc { data: a.as_mut_ptr(), len: 2, cap: 1 };
        pruv_abi_f(a.as_mut_ptr(), 1, &vb, us.as_ptr(), 0);
        println!("{}", a[0]);
    }
}
