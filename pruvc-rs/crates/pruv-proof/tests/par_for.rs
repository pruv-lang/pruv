//! Keep parallel loop contract queries in a separate process from resource-sensitive solver tests.

#[test]
fn par_for_contracts() {
    let check = |source: &str, expected: Option<&str>| {
        let mut program = pruv_core::parse(source).unwrap();
        let tt = pruv_core::check::check(&mut program).unwrap();
        let errors = pruv_proof::verify_program(&program, &tt, None).unwrap();
        match expected {
            None => assert!(errors.is_empty(), "{source}: {errors:?}"),
            Some(code) => assert!(
                errors.iter().any(|e| e.code == code),
                "{source}: {errors:?}"
            ),
        }
    };
    let slots = r#"
        fn id(i:i64)->i64 requires i>=0 ensures result==i { return i; }
        fn run(inout dst:[i64], ws:[i64])->() requires len(dst)>=3 requires len(ws)>=2
         ensures dst[0]==0 && dst[1]==1 && dst[2]==old(dst)[2] {
         par for i in 0..2 workers 2 budget 1 weight ws { dst[i]=id(i); }
        }
    "#;
    check(slots, None);
    for bad in ["workers 0", "workers 257"] {
        check(&slots.replace("workers 2", bad), Some("parallel_bounds"));
    }
    check(
        &slots.replace("budget 1", "budget 0"),
        Some("parallel_bounds"),
    );
    check(
        &slots.replace("len(ws)>=2", "len(ws)>=1"),
        Some("parallel_bounds"),
    );
    check(&slots.replace("i>=0", "i>0"), Some("call_requires"));
    check(&slots.replace("dst[1]==1", "dst[1]==0"), Some("ensures"));
    let scratch = r#"
        fn init()->[i64] ! alloc ensures len(result)==1 && result[0]==0 { return alloc(1,0); }
        fn work(i:i64,inout x:[i64])->() requires len(x)==1 ensures x[0]==0 { x[0]=0; }
        fn run()->() ! alloc { par for i in 0..2 workers 2 scratch x:[i64]=init() { work(i,inout x); } }
    "#;
    check(scratch, None);
    check(
        &scratch.replace("ensures x[0]==0", ""),
        Some("parallel_scratch"),
    );
    let propagation = r#"
        fn fail(i:i64)->Result<i64> ensures !is_ok(result) && err_val(result)==5 { return Err(5); }
        fn run(inout dst:[i64])->Result<i64> requires len(dst)>=1 ensures !is_ok(result) ==> err_val(result)==5 {
         par for i in 0..1 workers 2 { dst[i]=fail(i)?; } return Ok(1);
        }
    "#;
    check(propagation, None);
    check(
        &propagation.replace("==> err_val(result)==5", "==> err_val(result)==6"),
        Some("ensures"),
    );
}
