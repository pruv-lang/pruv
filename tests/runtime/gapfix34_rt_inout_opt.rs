fn main() {
    let mut s = sol::Scan { offset: 0, start: None, end: None, delta: None, seen: None, last: None,
                            name: "doc".to_string(), n: 0 };
    sol::scan_block(&mut s, b"ab\ncd\nef");
    assert_eq!((s.offset, s.start, s.end, s.delta, s.seen, s.last, s.n), (8, Some(2), Some(5), Some(-5), Some(true), Some(b'f'), 9));
    assert_eq!(s.name, "doc");
    sol::scan_block(&mut s, b"x");
    assert_eq!((s.offset, s.start, s.end, s.delta, s.seen, s.last), (9, Some(2), Some(5), None, Some(false), Some(b'x')));
    let mut t = 0usize;
    for k in 0..1000usize {
        let mut q = sol::Scan { offset: k, start: Some(1), end: None, delta: Some(3), seen: None, last: None, name: String::new(), n: 1 };
        sol::scan_block(&mut q, b"\n\n");
        t += q.offset + q.end.unwrap() + q.start.unwrap();
    }
    let mut ty = sol::Tally { count: 0, best: None, odd: None };
    for x in [4i64, 9, 2] { sol::tally(&mut ty, x); }
    assert_eq!((ty.count, ty.best, ty.odd), (3, Some(9), Some(false)));
    let mut f = sol::fresh_tally(10);
    assert_eq!(sol::tally_best(sol::Tally { count: 0, best: None, odd: None }), -1);
    sol::tally(&mut f, 3);
    assert_eq!((f.count, f.best, f.odd), (11, Some(3), Some(true)));
    assert_eq!(sol::tally_best(f), 3);
    println!("gapfix34 inout ok {t}");
}
