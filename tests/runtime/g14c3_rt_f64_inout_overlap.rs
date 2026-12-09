// Raw C calls: separate buffers run the body; one byte passed as both arguments stops the process (exit 101)
extern "C" { fn fov__pruv_abi_f(x: f64, d: *mut u8, dn: i64, a: *const u8, an: i64) -> i64; }
fn main() {
    let mut d = [0u8; 1];
    let a = [1u8];
    unsafe {
        let r = fov__pruv_abi_f(1.0, d.as_mut_ptr(), 1, a.as_ptr(), 1);
        println!("{} {}", r, d[0]);
        let mut b = 0u8;
        let p: *mut u8 = &mut b;
        println!("{}", fov__pruv_abi_f(1.0, p, 1, p, 1));
    }
}
