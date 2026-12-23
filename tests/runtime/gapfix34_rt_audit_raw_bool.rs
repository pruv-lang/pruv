// Raw C calls on an inout `S { flag: Option<bool> }` (tag byte, payload byte): good values reach the body;
// Some with the bool byte 5 stops the process (exit 101) before the body
extern "C" { fn pruv_abi_flip(s: *mut [u8; 2]); }
fn main() {
    unsafe {
        let mut a = [0u8, 0u8];
        pruv_abi_flip(&mut a);
        let mut b = [1u8, 1u8];
        pruv_abi_flip(&mut b);
        println!("{:?} {:?}", a, b);
        let mut bad = [1u8, 5u8];
        pruv_abi_flip(&mut bad);
        println!("body ran {:?}", bad);
    }
}
