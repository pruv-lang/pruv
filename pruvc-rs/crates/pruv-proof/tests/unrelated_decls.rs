//! SD-LANG-21 (SD25-G3): declaring a type a function does not use must not change that function's queries. A sort
//! used to carry the type's position among all of the program's declarations (`m1t13!` became `m1t14!` when a struct
//! was declared earlier), and a generic instance a program-wide first-use number; z3's search depends on symbol names,
//! so one more borrowing struct in another package turned a proved postcondition into `verify_unknown`.

use pruv_proof::model::reset_model_seq;
use pruv_proof::obligation::Trace;
use pruv_proof::sys::Sat;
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

const UNRELATED: &str =
    "struct Units { bytes: ref [u8], pos: i64, stop: i64, json: bool, low: Option<u16> }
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
    assert!(
        errs.is_empty(),
        "verification failed: {:?}",
        errs.iter().map(|e| e.to_string()).collect::<Vec<_>>()
    );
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
        assert_eq!(
            alone.len(),
            with.len(),
            "unrelated declarations {what} f changed the query count"
        );
        for (a, b) in alone.iter().zip(&with) {
            assert_eq!(a, b, "unrelated declarations {what} f changed a query");
        }
    }
}

/// Two instances of one generic type in one query: their sorts and constructors (`None` of each) have distinct names,
/// so the printed text reads back in a fresh context, which the capped retry does (R-8-2 audit).
const TWO_INSTANCES: &str =
    "fn h(a: Option<bool>, b: Option<Option<bool>>, c: Option<(i64, i64)>, x: i64) -> i64
  requires a == None && b == None && c == None
  ensures result >= x
{
  match b {
    Some(v) => { if v == None { return x + 1; } return x + 2; }
    None => { return x; }
  }
}
";

#[test]
fn two_instances_of_a_generic_type_read_back() {
    let qs = queries(TWO_INSTANCES, "h");
    for q in &qs {
        assert!(
            q.contains("option<option<bool>>"),
            "both instances in the query:\n{q}"
        );
        assert!(
            pruv_proof::sys::smt2_reads_back(q),
            "query text does not read back:\n{q}"
        );
    }
}

/// The R-8-3 retry names its `let` terms by their place in the function's list, not by a context-wide term id, so
/// the retried query text is also the same with unrelated declarations before the function (R-8-2 audit).
const LET_RETRY: &str = include_str!("../../../../tests/spec/r8_3_let_trigger.pruv");

/// `queries`, loading the source as a file the way pruvc does (a single-file program checked with its entry rules).
fn file_queries(src: &str, file: &str, name: &str) -> Vec<String> {
    let (qs, errs) = rejected_file_queries(src, file, name);
    assert!(errs.is_empty(), "verification failed: {errs:?}");
    qs
}

#[test]
fn let_retry_queries_ignore_unrelated_declarations() {
    let alone = file_queries(LET_RETRY, "r83_alone.pruv", "field");
    assert!(
        alone.iter().any(|q| q.contains("!let")),
        "the retry with the named let is recorded ({} queries)",
        alone.len()
    );
    let with = file_queries(
        &format!("{UNRELATED}\n{LET_RETRY}"),
        "r83_with.pruv",
        "field",
    );
    assert_eq!(
        alone, with,
        "unrelated declarations changed a query of field"
    );
}

/// The obligations of `name` and the rejection messages of the program loaded as a file.
fn file_obligations(
    src: &str,
    file: &str,
    name: &str,
) -> (Vec<pruv_proof::obligation::Obligation>, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(file);
    std::fs::write(&path, src).expect("write");
    reset_model_seq();
    let loaded = pruv_core::modules::load_program_with_libs(&path, &[])
        .unwrap_or_else(|_| panic!("load {file}"));
    let _ = std::fs::remove_file(&path);
    let mut prog = loaded.prog;
    let mut g4 = loaded.g4;
    let tt = match g4.as_mut() {
        Some(g) => pruv_core::check::check_explicit(&mut prog, g, &[]),
        None => pruv_core::check::check_with_externs(&mut prog, &[]),
    }
    .expect("check");
    let mut trace = Trace::adapter();
    let errs = verify_program(&prog, &tt, Some(&mut trace)).expect("verify");
    let obs = trace
        .obligations
        .into_iter()
        .filter(|o| o.fn_name == name || o.fn_name.ends_with(&format!("::{name}")))
        .collect();
    (obs, errs.iter().map(|e| e.to_string()).collect())
}

/// The queries of `name` and the rejection messages of the program loaded as a file.
fn rejected_file_queries(src: &str, file: &str, name: &str) -> (Vec<String>, Vec<String>) {
    let (obs, errs) = file_obligations(src, file, name);
    (
        obs.iter()
            .flat_map(|o| o.attempts.iter().map(|a| a.smt2.clone()))
            .collect(),
        errs,
    )
}

/// SD-LANG-22 (19.43): a rejected program whose first check gives up with no model reaches the R-8-3 retry, and the
/// retried query names the let whose term is in the goal (SD-LANG-28: not the other let of the path); its verdict is
/// not unsat, so the program stays rejected.
const TWO_LETS_RETRY_REJECT: &str =
    include_str!("../../../../tests/spec/r8_3_two_lets_retry_reject.pruv");

#[test]
fn two_lets_reject_reaches_the_retry() {
    let (obs, errs) = file_obligations(TWO_LETS_RETRY_REJECT, "r83_two_lets_reject.pruv", "field");
    assert!(
        errs.iter().any(|e| e.contains("loop invariant preserved")),
        "the invariant at line 18 is rejected: {errs:?}"
    );
    // the rejected obligation itself (the invariant `j <= stop` kept by the body, line 18): its first attempt gives up,
    // and a later attempt names the goal's let and is not unsat (a model or another give-up), so the first verdict stands
    let ob = obs
        .iter()
        .find(|o| {
            o.line == 18
                && o.attempts.first().is_some_and(|a| a.result == Sat::Unknown)
                && o.attempts.len() > 1
        })
        .unwrap_or_else(|| {
            panic!(
                "no line-18 obligation that gave up and was retried ({} obligations)",
                obs.len()
            )
        });
    // SD-LANG-28 (R-8-3 scope): only `v` (its term `j + 1` is in the goal `tape[6 * (j + 1) + 3] <= stop`) is named;
    // `w` (its term reaches no goal, only `found`) stays expanded
    let retry = ob.attempts[1..]
        .iter()
        .find(|a| a.smt2.contains("v!let"))
        .expect("the retry of the line-18 obligation names the let in its goal");
    assert!(
        !ob.attempts.iter().any(|a| a.smt2.contains("w!let")),
        "a let outside the goal is not named"
    );
    assert_ne!(
        retry.result,
        Sat::Unsat,
        "the retry of a false invariant is not unsat"
    );
}

/// SD-LANG-28 (R-8-3 scope): a let whose term reaches the goal only through a loop havoc (an inner loop's invariant)
/// is not named by the retry; the let in the goal is.
const LOOP_HAVOC_LET_REJECT: &str =
    include_str!("../../../../tests/spec/r8_3_loop_havoc_let_reject.pruv");

#[test]
fn loop_havoc_let_is_not_named() {
    let (obs, errs) = file_obligations(LOOP_HAVOC_LET_REJECT, "r83_loop_havoc_let.pruv", "field");
    assert!(
        errs.iter().any(|e| e.contains("loop invariant preserved")),
        "the invariant at line 17 is rejected: {errs:?}"
    );
    let ob = obs
        .iter()
        .find(|o| {
            o.line == 17
                && o.attempts.first().is_some_and(|a| a.result == Sat::Unknown)
                && o.attempts.len() > 1
        })
        .unwrap_or_else(|| {
            panic!(
                "no line-17 obligation that gave up and was retried ({} obligations)",
                obs.len()
            )
        });
    let retry = ob.attempts[1..]
        .iter()
        .find(|a| a.smt2.contains("v!let"))
        .expect("the retry names the let in its goal");
    assert_ne!(
        retry.result,
        Sat::Unsat,
        "the retry of a false invariant is not unsat"
    );
    assert!(
        !obs.iter()
            .any(|o| o.attempts.iter().any(|a| a.smt2.contains("w!let"))),
        "a let reaching the goal only through a loop havoc is not named"
    );
}

#[test]
fn packed_pixel_offset_with_an_unrelated_declaration() {
    let src = "fn pixel(w: i64, h: i64, x: i64, y: i64) -> i64 {
  if w < 1 || w > 104857600 || h < 1 || h > 104857600/w { return 0; }
  let row: i64 = (w+7)/8;
  if row < 1 || row > 1099511627776/h { return 0; }
  if x < 0 || x >= w || y < 0 || y >= h { return 0; }
  return y*row+x/8;
}";
    assert_eq!(
        queries(src, "pixel"),
        queries(&format!("{UNRELATED}\n{src}"), "pixel")
    );
}
