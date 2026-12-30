//! R-7-9d: a napi state entry keeps its O(1) lease when trusted assumptions keep growth checked.
#[test]
fn napi_state_lease_survives_trusted_assumptions() {
    let src = r#"
        trusted rust fn same(x: i64) -> i64 ensures result == x = "::std::convert::identity";
        pub struct State { ids: HashMap<String, i64>, msgs: Vec<String>, n: i64 }
        pub fn start() -> State ! alloc {
            return State { ids: map_new::<String, i64>(), msgs: vec_new::<String>(), n: 0 };
        }
        pub fn feed(inout s: State, k: i64) -> () {
            s.n = same(k);
        }
    "#;
    let mut unit = pruv_core::modules::load_source(std::path::Path::new("main.pruv"), src)
        .unwrap_or_else(|_| panic!("load"));
    let states = vec!["State".to_string()];
    pruv_core::check::check_explicit_target(
        &mut unit.prog,
        unit.g4.as_mut().unwrap(),
        &[],
        Some(&states),
    )
    .unwrap();
    let p = pruv_core::mono::specialize_g4(&unit.prog, unit.g4.as_ref())
        .unwrap()
        .program;
    let (source, _, _) = pruv_core::codegen::gen_rust_napi_states(
        &p,
        true,
        100,
        "requires",
        &[],
        &std::collections::HashSet::new(),
        (&states, &[]),
    )
    .unwrap();
    let body = |header: &str| {
        let start = source.find(header).unwrap_or_else(|| panic!("{header}"));
        let end = start + source[start..].find("\n}\n").unwrap();
        source[start..end].to_string()
    };
    let lease = body("pub(super) unsafe fn pruv_napi_lease_feed(");
    assert!(
        !lease.contains("for ") && !lease.contains("s.ids.len()"),
        "{lease}"
    );
    let checked = body("pub fn feed(");
    assert!(
        checked.contains("for (pruv_key, pruv_value) in s.ids.iter()"),
        "{checked}"
    );
    assert!(
        checked.contains("for pruv_elem in s.msgs.iter()"),
        "{checked}"
    );
    // Under `off` a growth bound may rest on the unchecked trusted ensures.
    let (off, _, _) = pruv_core::codegen::gen_rust_napi_states(
        &p,
        true,
        100,
        "off",
        &[],
        &std::collections::HashSet::new(),
        (&states, &[]),
    )
    .unwrap();
    assert!(!off.contains("pruv_napi_lease_"));
}
