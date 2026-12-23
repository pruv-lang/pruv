fn main() {
    for _ in 0..3 {
        assert!(sol::narrow(0).is_none());
        let a = sol::narrow(200).unwrap();
        assert_eq!((a.items.len(), a.items[0].text.as_str(), a.more), (1, "u", 200u8));
        assert!(sol::meta(0).is_none());
        let b = sol::meta(41).unwrap();
        assert_eq!((b.items.len(), b.items[1].text.as_str(), b.meta.n, b.meta.ok), (2, "mm", 42, true));
    }
    println!("gapfix33 audit opt ok");
}
