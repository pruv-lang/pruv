fn main() {
    use sol::{Code::*, Countdown::*, Facts, Flags, Info};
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
