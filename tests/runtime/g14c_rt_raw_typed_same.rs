extern "C" {
    fn pruv_abi_mix(a: i64, b: i64) -> i64;
    fn pruv_abi_mix__typed(a: i64, b: i64) -> i64;
    fn pruv_abi_total(p: *const i64, n: i64) -> i64;
    fn pruv_abi_total__typed(p: *const i64, n: i64) -> i64;
    fn pruv_abi_avg(x: f64, y: f64) -> f64;
}
fn main() {
    let mut same = true;
    for (a, b) in [(0i64, 0i64), (1, -1), (i64::MAX, 5), (i64::MIN, -7), (-3, 1 << 40)] {
        let (r, t) = unsafe { (pruv_abi_mix(a, b), pruv_abi_mix__typed(a, b)) };
        same &= r == t && r == sol::mix(a, b);
    }
    for v in [vec![], vec![1i64], vec![i64::MAX, 1, 2], (0..100).collect::<Vec<i64>>()] {
        let (r, t) = unsafe { (pruv_abi_total(v.as_ptr(), v.len() as i64), pruv_abi_total__typed(v.as_ptr(), v.len() as i64)) };
        same &= r == t && r == sol::total(&v);
    }
    println!("{} {} {}", same, sol::total(&[i64::MAX, 1, 2]), unsafe { pruv_abi_avg(1.0, 2.0) });
}
