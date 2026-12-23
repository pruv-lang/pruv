fn main() {
    let table = [(50.0, 150000.0), (70.0, 250000.0)];
    let mixed = [(1u8, 42i64, false), (2, 17, true)];
    let sum: f64 = table.iter().map(|row| row.1).sum();
    let expected = if sum == 400000.0 && table[0].0 == 50.0 { mixed[1].1 } else { 0 };
    assert_eq!(sol::run(), expected);
    println!("{expected}");
}
