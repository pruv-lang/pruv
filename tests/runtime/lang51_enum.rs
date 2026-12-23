fn main() {
    use sol::{Sites, Trigger};
    assert!(matches!(sol::trigger(0, ""), Trigger::Idle));
    assert!(matches!(sol::trigger(1, ""), Trigger::Script(None)));
    assert!(matches!(sol::sites(0, ""), Sites::Missing));
    assert!(matches!(sol::sites(1, ""), Sites::Found(v) if v.is_empty()));
    for s in ["", "東京\0a"] {
        assert!(matches!(sol::trigger(2, s), Trigger::Script(Some(v)) if v == s));
        let sites = sol::sites(2, s);
        assert_eq!(sol::count(&sites), 1);
        assert!(matches!(sites, Sites::Found(v) if v == vec![s]));
        let record = sol::record(s);
        assert_eq!(sol::record_count(&record), 1);
        assert_eq!(record.names, vec![s]);
    }
}
