fn main() {
    for text in ["", "🦀", "🦀🦀", "🦀a🦀b🦀", "🦀é", "x🦀🦀", "  "] {
        let got = sol::trim_crabs(text);
        let hand = text.trim_matches('🦀');
        assert_eq!(got, hand);
        if !hand.is_empty() {
            assert_eq!(got.as_ptr(), hand.as_ptr());
        }
    }
    println!("ok");
}
