//! A contract literal must not exempt the next code literal from alloc.
#[test]
fn contract_literals_leave_the_code_effect_check_intact() {
    for method in ["starts_with", "ends_with"] {
        let src = format!(
            r#"fn f(s: str) -> i64 {{
            assert s.{method}("");
            if is_char_boundary("x", 0) {{ return 1; }}
            return 0;
        }}"#
        );
        let mut prog = pruv_core::parse(&src).unwrap();
        let err = pruv_core::check::check(&mut prog)
            .err()
            .expect("missing alloc");
        assert_eq!(err.code, "missing_effect");
        let mut prog = pruv_core::parse(&src.replace("-> i64", "-> i64 ! alloc")).unwrap();
        pruv_core::check::check(&mut prog).unwrap();
    }
}
