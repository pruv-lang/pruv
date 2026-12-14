fn input(len: usize) -> sol::Input {
    sol::Input { items: vec![sol::Item { key: "x".repeat(len) }] }
}
fn main() {
    for n in [0usize, 1, 20, 21] {
        let fallback: Vec<_> = (0..n).map(|i| input(n - i)).collect();
        let inputs: Vec<_> = (0..n).map(|i| {
            if i % 2 == 0 { sol::Input { items: vec![] } } else { input(n - i) }
        }).collect();
        let rev: Vec<_> = (0..n).rev().collect();
        assert_eq!(sol::order(&inputs, &fallback, true), rev);
        let mut expected = rev.clone();
        expected.sort_by_key(|&i| i % 2);
        assert_eq!(sol::order(&inputs, &fallback, false), expected);
    }
}
