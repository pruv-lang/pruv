fn main() {
    assert!(sol::check(201, 60001, -70000, 4294967297, true, "BLUE"));
    assert!(sol::check(200, 60001, -70000, 4294967297, false, "red"));
}
