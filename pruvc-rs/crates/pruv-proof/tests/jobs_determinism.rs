//! Compare the full observable proof result, including failed checks and inference order.
use pruv_core::pyjson::{dumps_sorted, Json};
use pruv_proof::{
    model::reset_model_seq,
    obligation::{adapter_obligations_json, Trace},
    proof_cache::ProofCache,
    verify_program_opts, VerifyOptions,
};
use std::{fs, path::Path, sync::Arc};

const FAIL: &str = "fn a(x: i64) -> i64 requires x > 0 { assert x >= 1; assert x > 2; return x; }
fn b(x: i64) -> i64 ensures result > 0 { return x; }
fn c(x: i64) -> i64 ensures result == x { return x; }
fn d(x: i64) -> i64 ensures result == x { return x; }";

fn check(src: &str, infer: bool, jobs: usize, dir: Option<&Path>) -> (u64, String) {
    reset_model_seq();
    let mut p = pruv_core::parse(src).unwrap();
    let t = pruv_core::check::check(&mut p).unwrap();
    assert!(p.functions.len() > 1);
    let cache = dir.map(|d| Arc::new(ProofCache::new(d.into(), "test")));
    let opts = VerifyOptions {
        jobs: Some(jobs),
        infer,
        proof_cache: cache.clone(),
        ..Default::default()
    };
    let mut trace = Trace::adapter();
    let mut report = vec![];
    let errors = verify_program_opts(&p, &t, Some(&mut trace), &opts, Some(&mut report)).unwrap();
    assert!(!trace.obligations.is_empty());
    let stats = cache.map(|c| {
        if c.hits() > 0 {
            assert_eq!(c.reruns(), 1);
            assert_eq!(trace.reruns, 1);
        }
        let f = c.function_stats();
        [
            f.hits,
            f.misses,
            f.stores,
            c.hits(),
            c.misses(),
            c.stores(),
            c.reruns(),
        ]
    });
    (
        trace.reruns,
        format!(
            "{stats:?}{}",
            dumps_sorted(&Json::Arr(vec![
                Json::Arr(errors.iter().map(|e| e.to_json_value()).collect()),
                adapter_obligations_json(&trace),
                Json::Arr(report)
            ]))
        ),
    )
}

#[test]
fn identical_output() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests");
    let mut sources = vec![FAIL.to_owned()];
    for file in [
        "runtime/lg30_opq_guard.pruv",
        "runtime/lg31_push_frame.pruv",
        "g3/proof/p01_identity.pruv",
        "g9/proof/p25_generic_mutual.pruv",
        "inference/g3_acc_sibling_counts.pruv",
    ] {
        sources.push(fs::read_to_string(root.join(file)).unwrap());
    }
    sources.push(sources[2].replace("x: x + i", "x: x - i"));
    for src in sources {
        for infer in [false, true] {
            let expected = check(&src, infer, 1, None);
            for n in [2, 4, 8, 8, 8] {
                assert_eq!(expected, check(&src, infer, n, None));
            }
        }
    }
}

#[test]
fn snapshot_and_replay() {
    let root = std::env::temp_dir().join(format!("pruv-jobs-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let seed = root.join("seed");
    let cold = check(FAIL, false, 1, Some(&seed));
    let logs = seed.join("pruv-store-1");
    let mut warm = None;
    for n in [1, 2, 4, 8] {
        let dir = root.join(format!("copy-{n}"));
        let copy = dir.join("pruv-store-1");
        fs::create_dir_all(&copy).unwrap();
        for entry in fs::read_dir(&logs).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
        }
        let result = check(FAIL, false, n, Some(&dir));
        assert_ne!(cold, result);
        assert_eq!(result.0, 1);
        assert_eq!(warm.get_or_insert(result.clone()), &result);
        assert_eq!(
            cold,
            check(FAIL, false, n, Some(&root.join(format!("cold-{n}"))))
        );
    }
    fs::remove_dir_all(root).unwrap();
}
