fn main() {
    for bits in [0x8000_0000_0000_0000, 0x7ff8_0000_0000_4321] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::pick(x, &[42]).to_bits(), bits);
        assert_eq!(sol::choose(sol::Select { enabled: true }, x).to_bits(), bits);
        let mut r = sol::reading(1.0);
        assert_eq!(r.x, 1.0);
        sol::update(&mut r, x);
        assert!(r.valid);
        assert_eq!(sol::read(r).to_bits(), bits);
        assert_eq!(sol::first(&vec![x]).to_bits(), bits);
        assert_eq!(sol::first(&Vec::new()), 1.0);
        // R-6z1-7c: a borrowed input passes its length only, so spare capacity past 2^40 does not stop
        // (macOS reserves the 8 TiB lazily; other hosts may refuse the reservation)
        #[cfg(target_os = "macos")]
        assert_eq!(sol::first(&Vec::<f64>::with_capacity((1usize << 40) + 1)), 1.0);
        let mut v = Vec::with_capacity(17);
        v.push(x);
        let ptr = v.as_ptr();
        let cap = v.capacity();
        let v = sol::keep(v);
        assert_eq!(v.as_ptr(), ptr);
        assert_eq!(v.capacity(), cap);
        assert_eq!(v[0].to_bits(), bits);
        let v = sol::append(v, 2.0);
        assert_eq!(v.as_ptr(), ptr);
        assert_eq!(v[0].to_bits(), bits);
        assert_eq!(v[1], 2.0);
        let grown = sol::append(vec![3.0], x);
        assert_eq!(grown.len(), 2);
        assert_eq!(grown[0], 3.0);
        assert_eq!(grown[1].to_bits(), bits);
        assert_eq!(sol::pick(x, &[]), 1.0);
        assert_eq!(sol::pick(x, &[41]), 1.0);
    }
    for empty in [Vec::new(), Vec::with_capacity(9)] {
        let cap = empty.capacity();
        let returned = sol::keep(empty);
        assert!(returned.is_empty());
        assert_eq!(returned.capacity(), cap);
    }
    println!("byte slice ok");
}
