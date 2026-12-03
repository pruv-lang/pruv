fn main() {
    let mut x = vec![true, false, false];
    x.reverse();
    let mut r = 0_i64;
    if !x[0] { r += 1; }
    if !x[1] { r += 10; }
    if x[2] { r += 100; }
    x.truncate(1);
    x.reverse();
    let expected = r + 1000 * x.len() as i64;
    let result = sol::probe();
    assert_eq!(result, expected);
    println!("{result}");
}
