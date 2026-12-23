fn main() {
    assert!(sol::route("", 0).is_none());
    let route = sol::route("a☃", u16::MAX).unwrap();
    assert_eq!((route.user.as_str(), route.port), ("a☃", u16::MAX));
    let cut = sol::cut("abc", usize::MAX);
    assert_eq!((cut.body.as_str(), cut.truncated), ("abc", false));
    assert!(sol::badge(42, false, true).is_none());
    for value in [0, 1 << 63, u64::MAX] {
        for known in [true, false] {
            let b = sol::badge(value, true, known).unwrap();
            assert_eq!((b.ahead, b.unpushed), (value, known.then_some(value)));
        }
    }
    for n in [0, usize::MAX] {
        let count = sol::counter(n).unwrap();
        assert_eq!((count.n, count.last), (n, Some(n)));
        let plan = sol::file_count(n);
        assert_eq!(sol::files_over(&plan), n);
        assert!(matches!(plan.over, Some(sol::Over::Files(k)) if k == n));
    }
    let empty = sol::include("", 0, true);
    assert!(empty.files.is_empty() && matches!(empty.over, Some(sol::Over::Candidates)));
    for size in [100, u64::MAX] {
        let r = sol::include("a", size, false);
        assert_eq!(r.bytes, size);
        assert_eq!((r.files[0].path.as_str(), r.files[0].size), ("a", size));
        if size == 100 { assert!(r.over.is_none()); }
        else { assert!(matches!(r.over, Some(sol::Over::Bytes(u64::MAX)))); }
    }
    let p = sol::Point { x: f64::from_bits(0x7ff8000000000123), y: -0.0 };
    let q = sol::Point { x: -1.0, y: 1.0 };
    assert!(sol::preserve(sol::Previous { shown_at: None }).shown_at.is_none());
    for r in [sol::preserve(sol::Previous { shown_at: Some(p) }).shown_at.unwrap(),
              sol::choose(q, Some(p)), sol::choose(p, None)] {
        assert_eq!((r.x.to_bits(), r.y.to_bits()), (p.x.to_bits(), p.y.to_bits()));
    }
    let o = Some(sol::Owner { id: 23 });
    assert!(sol::has_owner(q, q, o, o));
    assert!(!sol::has_owner(q, q, o, None));
    assert!(!sol::has_owner(p, q, o, o));
    assert!(matches!(sol::plan(false, false), sol::Planned::Invalid));
    for flag in [true, false] {
        let sol::Planned::Plan(p) = sol::plan(true, flag) else { panic!() };
        assert_eq!(p.turn, [true]);
        assert_eq!(p.execution, flag.then_some(vec![false]));
        assert!(p.delivery.is_none());
    }
    println!("ok");
}
