fn main() {
    use sol::pruv_c::*;
    let h = floatmix__pruv_handle_new(1);
    assert!(!h.is_null());
    unsafe {
        let (mut ret, mut v) = (-1i64, -1i64);
        let s = "h\u{e9}llo";
        let (mut flags, mut out) = ([1u8, 0], [0i64]);
        assert_eq!(floatmix__pruv_h_mix(h, 9, 2.5, 1, flags.as_mut_ptr(), 2, s.as_ptr(), s.len() as i64, out.as_mut_ptr(), 1, &mut ret), 0);
        assert_eq!((ret, flags, out), (1, [0, 0], [9]));
        flags = [1, 0];
        let nan = f64::from_bits(0x7ff8_0000_0000_0001);
        assert_eq!(floatmix__pruv_h_mix(h, 4, nan, 1, flags.as_mut_ptr(), 2, s.as_ptr(), s.len() as i64, out.as_mut_ptr(), 1, &mut ret), 0);
        assert_eq!((ret, flags, out), (0, [0, 0], [4]));
        let bad = [0xffu8];
        flags = [2, 0];
        assert_eq!(floatmix__pruv_h_mix(h, 1, 1.0, 1, flags.as_mut_ptr(), 2, s.as_ptr(), s.len() as i64, out.as_mut_ptr(), 1, &mut ret), PRUV_BAD_ARGS);
        flags = [1, 0];
        assert_eq!(floatmix__pruv_h_mix(h, 1, 1.0, 1, flags.as_mut_ptr(), 2, bad.as_ptr(), 1, out.as_mut_ptr(), 1, &mut ret), PRUV_BAD_ARGS);
        assert_eq!(floatmix__pruv_h_mix(h, 1, 1.0, 2, flags.as_mut_ptr(), 2, s.as_ptr(), s.len() as i64, out.as_mut_ptr(), 1, &mut ret), PRUV_BAD_ARGS);
        assert_eq!(floatmix__pruv_h_peek(h, &mut v), 0);
        assert_eq!(v, 4);
        assert_eq!(floatmix__pruv_h_touch(h, -0.0), 0);
        assert_eq!(floatmix__pruv_h_peek(h, &mut v), 0);
        assert_eq!(v, 4);
        assert_eq!(floatmix__pruv_h_touch(h, -1.0), 0);
        assert_eq!(floatmix__pruv_h_peek(h, &mut v), 0);
        assert_eq!(v, -1);
        assert_eq!(floatmix__pruv_h_acc(h, 3, -0.0, 1, &mut ret), 0);
        assert_eq!(ret, 1);
        let (ks, xs, bs) = ([5i64, 7, 8], [1.5f64, nan, 3.0], [1i64, 1, 1]);
        let (mut rets, mut done) = ([-1i64; 3], -1i64);
        assert_eq!(floatmix__pruv_hb_acc(h, 3, ks.as_ptr(), xs.as_ptr(), bs.as_ptr(), rets.as_mut_ptr(), &mut done), 0);
        assert_eq!((done, rets), (2, [0, 1, -1]));
        assert_eq!(floatmix__pruv_h_peek(h, &mut v), 0);
        assert_eq!(v, 5);
        let mut fr = 1.0f64;
        assert_eq!(floatmix__pruv_h_root(h, -0.0, &mut fr), 0);
        assert_eq!(fr.to_bits(), (-0.0f64).to_bits());
        // root(nan) breaks `requires x >= 0.0`: on LLVM the entry check exits the process (101), as for i64 entries
        assert_eq!(floatmix__pruv_handle_poisoned(h), 0);
        floatmix__pruv_handle_free(h);
    }
    println!("ok");
}
