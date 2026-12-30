//! Catalog signatures of the list operations on Copy records: hand Rust `v.resize(n, x)` and `vec![x; n]`.

use super::*;

pub(super) fn catalog(name: &str, t: GType) -> Option<CatFn> {
    let (params, ret) = match name {
        // Declared like vec_reserve: the checker requires the `inout` marker for a statement operation
        "vec_resize" => (
            vec![
                p("v", vec_of(t.clone()), false),
                p("n", GType::i64(), false),
                p("x", t, false),
            ],
            GType::unit(),
        ),
        "vec_from_elem" => (
            vec![p("n", GType::i64(), false), p("x", t.clone(), false)],
            vec_of(t),
        ),
        _ => return None,
    };
    Some(CatFn {
        requires: vec![],
        ensures: vec![],
        params,
        ret,
        effects: vec!["alloc".to_string()],
        tparams: vec![tp("T", None)],
    })
}
