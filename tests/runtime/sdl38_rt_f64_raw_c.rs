fn main() {
    use sol::pruv_c::*;
    let h = floatraw__pruv_handle_new(1);
    assert!(!h.is_null());
    unsafe {
        let mut ret = 0.0;
        for bits in [(-0.0f64).to_bits(), 0x7ff8_0000_0000_1234] {
            assert_eq!(floatraw__pruv_h_pass(h, f64::from_bits(bits), &mut ret), 0);
            assert_eq!(ret.to_bits(), bits);
        }
        let misaligned = (&mut ret as *mut f64).cast::<u8>().add(1).cast();
        assert_eq!(floatraw__pruv_h_pass(h, 0.0, misaligned), PRUV_BAD_ARGS);
        let xs = [-0.0, 1.5];
        let mut values = [-1; 2];
        let mut done = -1;
        assert_eq!(floatraw__pruv_hb_count(h, 2, xs.as_ptr(), values.as_mut_ptr(), &mut done), 0);
        assert_eq!((done, values), (2, [0, 1]));
        floatraw__pruv_handle_free(h);
    }
    println!("ok");
}
