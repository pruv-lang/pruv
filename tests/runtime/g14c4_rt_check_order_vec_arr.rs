// Raw C calls: valid arguments run the body; len > cap for `v` with a negative length for `a` reports the length
#[repr(C)]
struct Desc { data: *mut i64, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(v: *const Desc, a: *const i64, an: i64) -> i64; }
fn main() {
    let mut vs = [1i64, 2];
    let xs = [5i64, 6, 7];
    let v = Desc { data: vs.as_mut_ptr(), len: 2, cap: 2 };
    let vb = Desc { data: vs.as_mut_ptr(), len: 2, cap: 1 };
    unsafe {
        println!("{}", pruv_abi_f(&v, xs.as_ptr(), 3));
        println!("{}", pruv_abi_f(&vb, ::std::ptr::null(), -1));
    }
}
