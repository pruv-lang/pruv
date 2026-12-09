// Raw C calls: valid arguments run the body; a bad bool byte in `o` together with a bad length of `a` reports the length
#[repr(C)]
struct Desc { data: *mut u8, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(tag: i64, o: *const Desc, a: *const i64, an: i64) -> i64; }
fn main() {
    let mut good = [1u8, 0];
    let mut bad = [2u8];
    let xs = [5i64, 6, 7];
    let g = Desc { data: good.as_mut_ptr(), len: 2, cap: 2 };
    let b = Desc { data: bad.as_mut_ptr(), len: 1, cap: 1 };
    unsafe {
        println!("{}", pruv_abi_f(1, &g, xs.as_ptr(), 3));
        println!("{}", pruv_abi_f(1, &b, ::std::ptr::null(), -1));
    }
}
