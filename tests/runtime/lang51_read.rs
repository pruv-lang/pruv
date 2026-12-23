fn main() {
    for xs in [vec![], vec![None], vec![Some(String::new()), None, Some("é".into())]] {
        assert_eq!(sol::count(&xs), xs.len() as i64);
    }
}
