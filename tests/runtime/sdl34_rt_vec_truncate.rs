fn main() {
    let mut x = Vec::new();
    x.reverse();
    x.push(1_i64);
    x.reverse();
    x.extend([2, 3, 4]);
    x.truncate(8);
    x.reverse();
    x.truncate(3);
    x.reverse();
    x.truncate(3);
    let digits = 100 * x[0] + 10 * x[1] + x[2];
    x.truncate(0);

    let mut words = ["A", "B", "C"].map(String::from).to_vec();
    words.truncate(5);
    words.reverse();
    words.truncate(2);
    words.truncate(2);
    let bytes = 10 * i64::from(words[0].as_bytes()[0]) + i64::from(words[1].as_bytes()[0]);
    words.truncate(0);
    let expected = digits + bytes + (words.len() + x.len()) as i64;
    let result = sol::probe();
    assert_eq!(result, expected);
    println!("{result}");
}
