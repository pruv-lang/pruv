use pruv_collate::{root, root_base, root_numeric, root_numeric_base};

// Intl.Collator("en", { numeric, sensitivity }) in Node 26.4.0.
#[test]
fn node_vectors() {
    for (a, b, plain, numeric, base, numeric_base) in [
        ("a", "A", -1, -1, 0, 0),
        ("Ⅳ", "IV", 1, 1, 0, 0),
        ("ß", "ss", 1, 1, 0, 0),
        ("Å", "A\u{30a}", 0, 0, 0, 0),
        ("가", "가", 0, 0, 0, 0),
        ("file2", "file10", 1, -1, 1, -1),
        ("file01", "file1", -1, 0, -1, 0),
        ("２", "2", 1, 0, 0, 0),
        ("a\0", "a", 0, 0, 0, 0),
        ("💜", "a", -1, -1, -1, -1),
        ("｡", "。", 1, 1, 0, 0),
        ("가", "a", 1, 1, 1, 1),
        ("ﬁ", "fi", 1, 1, 0, 0),
        ("a", "á", -1, -1, 0, 0),
        ("a", " a", 1, 1, 1, 1),
    ] {
        assert_eq!(root(a, b), plain, "{a:?}, {b:?}");
        assert_eq!(root(b, a), -plain);
        assert_eq!(root_numeric(a, b), numeric, "{a:?}, {b:?}");
        assert_eq!(root_numeric(b, a), -numeric);
        assert_eq!(root_base(a, b), base, "{a:?}, {b:?}");
        assert_eq!(root_base(b, a), -base);
        assert_eq!(root_numeric_base(a, b), numeric_base, "{a:?}, {b:?}");
        assert_eq!(root_numeric_base(b, a), -numeric_base);
    }
}
