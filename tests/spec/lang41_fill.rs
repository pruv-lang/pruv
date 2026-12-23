fn main() {
    for value in [0_u16, 0x1234, u16::MAX] {
        let mut units = [0; 5];
        units.fill(value);
        assert_eq!(sol::last_unit(i64::from(value)), i64::from(units[4]));
    }
    for value in [0.0_f64, -0.0, f64::INFINITY, f64::NAN] {
        let mut floats = [1.25; 3];
        floats.fill(value);
        assert_eq!(sol::last_float(value).to_bits(), floats[2].to_bits());
    }
    for len in [0, 1, 13] {
        let mut bytes = vec![0x55; len];
        for value in [0, 255, 73] {
            let mut expected = bytes.clone();
            expected.fill(value);
            sol::paint(&mut bytes, i64::from(value));
            assert_eq!(bytes, expected);
        }
        let mut words = vec![0; len];
        let mut expected = words.clone();
        expected.fill(-0x102030405);
        sol::set_words(&mut words, -0x102030405);
        assert_eq!(words, expected);
        let mut flags = vec![false; len];
        for value in [true, false] {
            let mut expected = flags.clone();
            expected.fill(value);
            sol::set_flags(&mut flags, value);
            assert_eq!(flags, expected);
        }

        let mut expected_words = words.clone();
        let mut expected_flags = flags.clone();
        expected_words.fill(i64::MIN);
        expected_flags.fill(true);
        sol::fill_generic(&mut words, &mut flags, i64::MIN, true);
        assert_eq!(words, expected_words);
        assert_eq!(flags, expected_flags);
    }
}
