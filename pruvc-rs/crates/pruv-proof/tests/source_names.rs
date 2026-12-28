//! A formula with an existential drops the serial of its binder names, so two copies of one source formula are one
//! term. Binders then share names across nesting depths: the printed query the capped retry reads back (R-8-2) must
//! still bind every occurrence to its own binder.

use pruv_proof::sys::{smt2_reads_back, Sat, Solver, Z3};

#[test]
fn nested_binders_of_one_name_keep_their_meaning_through_the_printed_query() {
    let z = Z3::new();
    let (outer, inner) = (z.int_const("x!q1"), z.int_const("x!q2"));
    // forall x. exists x'. x < x' is true; an inner binder that captured the outer use would read exists x. x < x
    let above = z.exists(std::slice::from_ref(&inner), &outer.lt(&inner), &[]);
    let fact = z
        .forall(std::slice::from_ref(&outer), &above, &[])
        .source_named();
    let mut s = Solver::with_options(&z, 60_000, Some(20_000_000), None);
    // a first check that cannot finish sends the query through its text
    s.set_shared_first_rlimit(1);
    s.add(&fact.not());
    let text = s.to_smt2();
    assert!(!text.contains("!q"), "{}", text);
    assert_eq!(s.check(), Sat::Unsat, "{}", text);
}

/// The printer's `let` aliases are `a!N`: a binder called `a` must not be printed as one of them.
#[test]
fn a_binder_called_a_does_not_meet_the_printers_let_aliases() {
    let z = Z3::new();
    let (outer, inner) = (z.int_const("a!q1"), z.int_const("a!q2"));
    // a shared subterm over both binders, so the printer names it with a `let`
    let sum = outer.add(&inner);
    let body = z.and(&[outer.lt(&inner), sum.lt(&sum.add(&z.int(1))), sum.ge(&sum)]);
    let above = z.exists(std::slice::from_ref(&inner), &body, &[]);
    let fact = z
        .forall(std::slice::from_ref(&outer), &above, &[])
        .source_named();
    let mut s = Solver::with_options(&z, 60_000, Some(20_000_000), None);
    s.set_shared_first_rlimit(1);
    s.add(&fact.not());
    let text = s.to_smt2();
    assert!(smt2_reads_back(&text), "{}", text);
    assert!(text.contains("a!s1"), "{}", text);
    assert_eq!(s.check(), Sat::Unsat, "{}", text);
}

/// The proof cache key prints nested binders of one name as they are, so two formulas that differ only in which binder
/// an occurrence means must not get one name for both.
#[test]
fn nested_binders_get_names_apart_in_the_cache_key() {
    let z = Z3::new();
    let (outer, inner) = (z.int_const("x!q1"), z.int_const("x!q2"));
    let key = |body: &pruv_proof::sys::Ast| {
        let above = z.exists(std::slice::from_ref(&inner), body, &[]);
        z.forall(std::slice::from_ref(&outer), &above, &[])
            .source_named()
            .benchmark()
    };
    assert_ne!(key(&outer.lt(&inner)), key(&inner.lt(&inner)));
}
