use p12h_count::live;

fn main() {
    drop(sol::returned(0));
    let before = live();
    for n in 0..=2 {
        let v = sol::returned(n);
        assert_eq!(v.as_slice(), if n == 0 { &[][..] } else { std::slice::from_ref(&n) });
        assert_eq!(v.capacity(), [0, 1, 32][n as usize]);
    }
    for n in 0..=2 {
        let s = sol::returned_text(n);
        assert_eq!(s.len(), if n == 0 { 0 } else { 1 });
        assert_eq!(s.capacity(), [0, 1, 32][n as usize]);
    }
    assert_eq!(live(), before);
}
