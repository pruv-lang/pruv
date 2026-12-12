fn count<const N: usize>(_: [i64; N]) -> i64 { N as i64 }
fn main() {
    assert_eq!(sol::lengths(), count([1, 2, 3]) + count([1, 2]) + 7);
    const NUMS: [i64; 3] = [-4, 6, 9];
    const BYTES: [u8; 4] = [255; 4];
    assert_eq!(sol::table(), NUMS[0] + NUMS[1] + NUMS[2] + i64::from(BYTES[3]));
}
