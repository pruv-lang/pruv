//! SD-LANG-27 (R-8-2): a z3 fresh constant never prints like a declared constant. z3 names a fresh constant
//! `prefix!N`, the verifier names a local's constants `base!k`; with a local called like a fresh prefix both printed as
//! `x!0`, and the query text the capped retry reads back (R-8-2) merged them: `x0 != x!0` read back as `x!0 != x!0`,
//! an unsat query in place of a sat one.

use pruv_proof::sys::{smt2_reads_back, Solver, Z3};

#[test]
fn fresh_and_declared_constants_print_apart() {
    let z = Z3::new();
    let fresh = z.fresh_int_const("x");
    let declared = z.int_const("x!0");
    let mut s = Solver::new(&z, 1000);
    s.add(&fresh.eq(&declared).not());
    let text = s.to_smt2();
    assert!(text.contains("(declare-fun x!0 () Int)"), "{}", text);
    assert!(
        text.contains("(declare-fun |~x!") || text.contains("(declare-fun ~x!"),
        "{}",
        text
    );
    assert!(
        !text.contains("(= x!0 x!0)"),
        "the text merged a fresh constant and a declared one:\n{}",
        text
    );
    assert_eq!(text.matches("(declare-fun ").count(), 2, "{}", text);
    assert!(smt2_reads_back(&text), "{}", text);
}
