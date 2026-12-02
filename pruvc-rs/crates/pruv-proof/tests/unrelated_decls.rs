//! SD-LANG-21 (SD25-G3): declaring a type a function does not use must not change that function's queries. A sort
//! used to carry the type's position among all of the program's declarations (`m1t13!` became `m1t14!` when a struct
//! was declared earlier), and a generic instance a program-wide first-use number; z3's search depends on symbol names,
//! so one more borrowing struct in another package turned a proved postcondition into `verify_unknown`.

use pruv_proof::model::reset_model_seq;
use pruv_proof::obligation::Trace;
use pruv_proof::verify_program;

const F: &str = "struct Doc { a: i64, low: Option<i64> }
enum Kind { Plain, Pair(x: i64, y: i64) }

fn f(d: Doc, k: Kind) -> i64
  requires d.a >= 0
  ensures result >= 0
{
  match k {
    Kind::Pair(x, y) => { if x > 0 { return x; } }
    Kind::Plain => {}
  }
  match d.low {
    Some(v) => { if v > d.a { return v; } return d.a; }
    None => { return d.a; }
  }
}
";

const UNRELATED: &str = "struct Units { bytes: ref [u8], pos: i64, stop: i64, json: bool, low: Option<u16> }
enum Mode { Off, On(n: Option<i64>) }
struct Pairs { left: Option<bool>, right: i64 }
";

/// (fn name, SMT-LIB text of every attempt) of the verified program; every obligation must be proved.
fn queries(src: &str, name: &str) -> Vec<String> {
    reset_model_seq();
    let mut prog = pruv_core::parse(src).expect("parse");
    let tt = pruv_core::check::check(&mut prog).expect("check");
    let mut trace = Trace::adapter();
    let errs = verify_program(&prog, &tt, Some(&mut trace)).expect("verify");
    assert!(errs.is_empty(), "verification failed: {:?}", errs.iter().map(|e| e.to_string()).collect::<Vec<_>>());
    let out: Vec<String> = trace
        .obligations
        .iter()
        .filter(|o| o.fn_name == name)
        .flat_map(|o| o.attempts.iter().map(|a| a.smt2.clone()))
        .collect();
    assert!(!out.is_empty(), "no queries recorded for {name}");
    out
}

#[test]
fn unrelated_declarations_leave_queries_unchanged() {
    let alone = queries(F, "f");
    for (what, src) in [
        ("before", format!("{UNRELATED}\n{F}")),
        ("after", format!("{F}\n{UNRELATED}")),
    ] {
        let with = queries(&src, "f");
        assert_eq!(alone.len(), with.len(), "unrelated declarations {what} f changed the query count");
        for (a, b) in alone.iter().zip(&with) {
            assert_eq!(a, b, "unrelated declarations {what} f changed a query");
        }
    }
}
