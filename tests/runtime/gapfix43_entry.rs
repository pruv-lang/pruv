fn main() {
    use sol::{Code::*, Countdown::*, Facts, Flags, Info};
    let map = std::collections::HashMap::from([("key".to_string(), 1)]);
    for _ in 0..32 {
        assert_eq!(sol::consume(vec!["abc".to_string()]), B);
        assert_eq!(sol::lookup(&map), C);
    }
    assert_eq!(sol::taken(sol::Taken { tag: A, x: 7, maybe: Some(B) }), B);
    assert_eq!(sol::taken(sol::Taken { tag: C, x: -1, maybe: None }), C);
    assert_eq!(sol::counts(u64::MAX, usize::MAX), sol::Counts::Pair(u64::MAX, usize::MAX));
    let wide = sol::Wide {
        a: true, b: false, c: true, d: false, e: true, f: false, g: true, h: false,
        i: false, j: true, k: false, l: true, m: false, n: true, o: false, p: true, q: true,
    };
    assert_eq!(sol::wide(wide), wide);
    for code in [A, B, C] {
        for m in [None, Some(A), Some(B), Some(C)] {
            let i = Info { code, n: i64::MIN, m };
            assert_eq!(sol::echo(i), i);
        }
        for bits in 0..16 {
            let f = Flags { a: bits & 1 != 0, b: bits & 2 != 0, c: bits & 4 != 0, d: bits & 8 != 0 };
            assert_eq!(sol::enabled(code, f), code != C && bits == 0);
        }
        assert_eq!(sol::mode(&vec![Facts { a: true, b: false, c: true, mode: code, r: None }]), code);
        assert_eq!(sol::modes(code), vec![code]);
    }
    assert_eq!(sol::remain(None, 1), Missing);
    assert_eq!(sol::remain(Some(0), -1), Soon);
    assert_eq!(sol::remain(Some(i64::MIN), 0), Seconds(i64::MIN));
    assert_eq!(sol::remain(Some(i64::MAX), -1), MinSec(-1, i64::MAX));
}
