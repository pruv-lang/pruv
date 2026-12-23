// Raw C call: bad bool `b` (field 0) and bad Option tag `o` (field 1): the tag phase fails first
#[repr(C)] struct D { p: *mut u8, l: i64, c: i64 }
#[repr(C)] struct R { b: u8, ot: u8, ov: u8, s: D }
extern "C" { fn pruv_abi_f(r: *mut R, w: *mut D) -> i64; }
fn main() {
    let mut r = R { b: 2, ot: 5, ov: 0, s: D { p: std::ptr::null_mut(), l: 0, c: 0 } };
    let mut w = D { p: std::ptr::null_mut(), l: 0, c: 0 };
    let n = unsafe { pruv_abi_f(&mut r, &mut w) };
    println!("{n}");
}
