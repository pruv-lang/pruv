// Raw C call: invalid UTF-8 in `s` (field 0) and bad bool `b` (field 2): the bool phase fails before UTF-8
#[repr(C)] struct D { p: *mut u8, l: i64, c: i64 }
#[repr(C)] struct R { s: D, ot: u8, ov: u8, b: u8 }
extern "C" { fn pruv_abi_f(r: *mut R, w: *mut D) -> i64; }
fn main() {
    let bytes: &'static mut [u8] = Box::leak(vec![0xffu8].into_boxed_slice());
    let mut r = R { s: D { p: bytes.as_mut_ptr(), l: 1, c: 1 }, ot: 0, ov: 0, b: 2 };
    let mut w = D { p: std::ptr::null_mut(), l: 0, c: 0 };
    let n = unsafe { pruv_abi_f(&mut r, &mut w) };
    println!("{n}");
}
