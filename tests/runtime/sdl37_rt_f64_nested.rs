fn main() {
    for bits in [0x8000_0000_0000_0000u64, 0x7ff8_0000_0000_4321] {
        let x = f64::from_bits(bits);
        assert_eq!(sol::record(x, 1).to_bits(), bits);
        assert_eq!(sol::record(x, 2), 7.0);
        let w = sol::Wrapped { turn: sol::Turn { valid: true, x }, n: 4 };
        assert_eq!(sol::read(w).to_bits(), bits);
        let m = sol::make(x, 9);
        assert!(m.turn.valid && m.n == 9 && m.turn.x.to_bits() == bits);
        let mut b = sol::Wrapped { turn: sol::Turn { valid: false, x: 1.0 }, n: 4 };
        sol::bump(&mut b, x);
        assert!(b.turn.valid && b.n == 5 && b.turn.x.to_bits() == bits);
    }
    println!("nested f64 ok");
}
