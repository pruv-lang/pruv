enum Signal { Off, Count(i64) }

fn main() {
    assert_eq!(sol::eval_order(), 7);
    assert_eq!(sol::recursive(), 1);
    for b in [false, true] { assert_eq!(sol::always(b), 1); }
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
            for n in [-1, 0, 1, 3, 9, i64::MIN] {
                let pair = (a.then_some(n), b);
                let expected = match pair { (Some(3), true) => 77, (Some(k), _) => k, _ => 0 };
                assert_eq!(sol::option_stmt(n, a, b), expected);
                assert_eq!(sol::option_value(n, a, b), match pair { (Some(k), true) => k, _ => 0 });
                let r = if a { Ok(n) } else { Err(n) };
                let expected = match (r, b) { (Ok(k), true) => k, (Err(e), false) => e, _ => 0 };
                assert_eq!(sol::result_stmt(n, a, b), expected);
                assert_eq!(sol::result_value(n, a, b), expected);
                assert_eq!(sol::tag_entry(n, a, b), if a { n } else { 99 });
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
