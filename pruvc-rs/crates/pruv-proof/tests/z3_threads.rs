use pruv_proof::{
    model::reset_model_seq,
    obligation::{adapter_obligations_json, Trace},
    verify_program,
};

#[test]
fn independent_contexts() {
    let run = || {
        reset_model_seq();
        let mut p =
            pruv_core::parse("fn f(x: i64) -> i64 ensures result > 0 { return x; }").unwrap();
        let t = pruv_core::check::check(&mut p).unwrap();
        let mut trace = Trace::adapter();
        let errors = verify_program(&p, &t, Some(&mut trace)).unwrap();
        assert_eq!(errors.len(), 1);
        format!("{:?} {:?}", errors, adapter_obligations_json(&trace))
    };
    let expected = run();
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..8).map(|_| s.spawn(run)).collect();
        for worker in workers {
            assert_eq!(worker.join().unwrap(), expected);
        }
    });
}
