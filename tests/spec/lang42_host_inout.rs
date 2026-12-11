fn main() {
    struct Cell { value: i64 }

    for (a, b) in [(i64::MIN, i64::MAX), (0, 0), (19, -7)] {
        let (mut left, mut right) = (Cell { value: a }, Cell { value: b });
        std::mem::swap(&mut left, &mut right);
        assert_eq!(sol::swap_record(a, b), left.value);
    }

    let (mut left, mut right) = (Vec::new(), vec![13_i64]);
    std::mem::swap(&mut left, &mut right);
    assert_eq!(sol::swap_lengths(), left.len() as i64 - right.len() as i64);
}
