// Raw C calls: separate storage runs the body; an empty Vec whose descriptor is the inout record stops (exit 101)
#[repr(C)]
struct R { x: f64, y: f64, z: f64 }
extern "C" { fn pruv_abi_f(r: *mut R, v: *mut R) -> f64; }
fn main() {
    let mut r = R { x: 5.0, y: 0.0, z: 0.0 };
    let mut d = R { x: 0.0, y: 0.0, z: 0.0 }; // { null data, len 0, cap 0 } as three zero words
    unsafe {
        let y = pruv_abi_f(&mut r, &mut d);
        println!("{} {}", y, r.x);
        let mut s = R { x: 0.0, y: 0.0, z: 0.0 };
        println!("{}", pruv_abi_f(&mut s, &mut s as *mut R));
    }
}
