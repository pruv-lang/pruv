// Raw C calls: valid arguments run the body; a bad bool byte in `x` with len > cap for `y` reports the descriptor
#[repr(C)]
struct Desc { data: *mut u8, len: i64, cap: i64 }
extern "C" { fn pruv_abi_f(tag: i64, x: *const Desc, y: *const Desc) -> i64; }
fn main() {
    let mut good = [1u8, 0];
    let mut bad = [2u8];
    let mut ys = [5i64, 6, 7];
    let g = Desc { data: good.as_mut_ptr(), len: 2, cap: 2 };
    let b = Desc { data: bad.as_mut_ptr(), len: 1, cap: 1 };
    let y = Desc { data: ys.as_mut_ptr() as *mut u8, len: 3, cap: 3 };
    let yb = Desc { data: ys.as_mut_ptr() as *mut u8, len: 2, cap: 1 };
    unsafe {
        println!("{}", pruv_abi_f(1, &g, &y));
        println!("{}", pruv_abi_f(1, &b, &yb));
    }
}
