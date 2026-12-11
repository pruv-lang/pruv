enum Signal { Off, Count(i64) }

fn main() {
    assert_eq!(sol::eval_order(), 7);
    let n = 13;
    assert_eq!(sol::eager_inout(n), 13);
    assert_eq!(sol::whole_input(n), n);
    assert_eq!(sol::statement_order(n), n);
    assert_eq!(sol::whole_value(n), n);
    for left in [false, true] {
        for right in [false, true] {
            for y in ["shared", "different"] {
                let expected = left.then_some("shared") == right.then_some(y);
                assert_eq!(sol::compare_turns(left, right, "shared", y), expected);
            }
        }
    }
    for a in [false, true] {
        for b in [false, true] {
            for n in [-1, 0, 1, 9, i64::MIN] {
                assert_eq!(sol::nested(a, n), a || n == 2);
                let expected = match (a, b, n) {
                    (true, true, _) => 1,
                    (_, _, -1) => 2,
                    (false, _, v) => v,
                    (_, _, _) => 3,
                };
                assert_eq!(sol::classify(a, b, n), expected);
                let s = if a { Signal::Count(n) } else { Signal::Off };
                let expected = match (s, b) {
                    (Signal::Count(0), true) => 4,
                    (Signal::Count(k), true) => k,
                    (Signal::Off, true) => 5,
                    (_, false) => 6,
                };
                assert_eq!(sol::signal(a, n, b), expected);
            }
        }
    }
}
