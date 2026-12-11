fn main() {
    for present in [false, true] {
        assert_eq!(sol::optional_coordinate(present),
                   lg1_2_host::maybe_pt(present).map_or(0, |p| p.x));
        assert_eq!(sol::point_count(present), lg1_2_host::points(present).len() as i64);
    }
    assert_eq!(sol::coordinate(&lg1_2_host::Pt { x: -7, ok: false }), -7);
    println!("{}", sol::run(0));
    println!("{}", sol::run(5));
}
