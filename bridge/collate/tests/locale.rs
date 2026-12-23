use pruv_collate::{locale_compare, locale_keys};

// Intl.Collator(locale, { numeric, sensitivity }) in Node 26.4.0: plain, numeric, base, numeric+base.
#[test]
fn node_locale_vectors() {
    for (loc, a, b, want) in [
        ("ko", "가", "a", [-1, -1, -1, -1]),
        ("ko-KR", "漢", "a", [-1, -1, -1, -1]),
        ("ko", "file2", "file10", [1, -1, 1, -1]),
        ("cs", "ch", "h", [1, 1, 1, 1]),
        ("da", "a", "A", [1, 1, 0, 0]),
        ("da", "aa", "z", [1, 1, 1, 1]),
        ("ja", "가", "漢", [1, 1, 1, 1]),
        ("en", "가", "a", [1, 1, 1, 1]),
        ("", "가", "a", [1, 1, 1, 1]),
        ("bogus-!!", "가", "a", [1, 1, 1, 1]),
    ] {
        for (k, (numeric, base)) in [(false, false), (true, false), (false, true), (true, true)].into_iter().enumerate() {
            assert_eq!(locale_compare(loc, a, b, numeric, base).signum(), want[k], "{loc} {a:?} {b:?} {k}");
            assert_eq!(locale_compare(loc, b, a, numeric, base).signum(), -want[k], "{loc} {b:?} {a:?} {k}");
            let mut ends = Vec::new();
            let keys = locale_keys(loc, &format!("{a}\0{b}\0"), numeric, base, 2, &mut ends);
            let (x, y) = (&keys[..ends[0] as usize], &keys[ends[0] as usize..ends[1] as usize]);
            assert_eq!((ends.len(), ends[1] as usize), (2, keys.len()));
            assert_eq!(x.cmp(y) as i64, want[k], "key {loc} {a:?} {b:?} {k}");
        }
    }
}

// Split across workers, keys keep input order and match one-thread keys.
#[test]
fn keys_keep_order_across_workers() {
    let names: String = (0..1000).map(|i| format!("사진{}/file{i}\0", i % 7)).collect();
    let (mut one, mut many) = (Vec::new(), Vec::new());
    let a = locale_keys("ko", &names, true, true, 1, &mut one);
    let b = locale_keys("ko", &names, true, true, 5, &mut many);
    assert_eq!((a, one.len()), (b, many.len()));
    assert_eq!(one, many);
    assert_eq!(one.len(), 1000);
    for list in ["a\0\0b\0", "\0\0\0\0\0", "a\0\0", "long name here\0b\0"] {
        let (mut one, mut many) = (Vec::new(), Vec::new());
        let a = locale_keys("en", list, false, false, 1, &mut one);
        let b = locale_keys("en", list, false, false, 3, &mut many);
        assert_eq!((a, one.len()), (b, many.len()), "{list:?}");
        assert_eq!((one.clone(), one.len()), (many, list.matches('\0').count()), "{list:?}");
    }
    let mut none = vec![9];
    assert!(locale_keys("ko", "", false, false, 4, &mut none).is_empty() && none.is_empty());
}
