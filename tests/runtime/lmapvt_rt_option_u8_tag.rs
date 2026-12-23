// Raw C call with tag byte 2 (payload 7): the entry stops before reading the payload
extern "C" { fn pruv_abi_unit(o: *const [u8; 2]) -> i64; }
fn main() {
    let o: [u8; 2] = [2, 7];
    let n = unsafe { pruv_abi_unit(&o) };
    println!("{n}");
}
