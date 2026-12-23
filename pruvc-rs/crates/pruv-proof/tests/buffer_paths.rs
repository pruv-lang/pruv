//! Long builders should share the continuation without losing branch or byte facts.
use pruv_proof::{obligation::Trace, verify_program};

fn verify(src: &str, ok: bool) -> Trace {
    let mut prog = pruv_core::parse(src).expect("parse");
    let tt = pruv_core::check::check(&mut prog).expect("check");
    let mut trace = Trace::adapter();
    let errors = verify_program(&prog, &tt, Some(&mut trace)).expect("verify");
    assert_eq!(errors.is_empty(), ok, "{errors:?}");
    assert!(errors.iter().all(|e| e.code == "ensures"), "{errors:?}");
    trace
}

#[test]
fn independent_pushes_have_one_continuation() {
    let mut args = Vec::new();
    let mut body = String::new();
    for i in 0..64 {
        args.push(format!("b{i}: bool"));
        body.push_str(&format!(
            "if b{i} {{ s = string_push_str(move s, \"x\"); }}\n"
        ));
    }
    let trace = verify(
        &format!(
            "fn build({}) -> String ! alloc
           ensures len(result) <= 64
         {{
           let mut s: String = string_new();
           {body}
           return move s;
         }}",
            args.join(", ")
        ),
        true,
    );
    assert_eq!(trace.obligations.len(), 65);

    let false_bound = format!(
        "fn build({}) -> String ! alloc
           ensures len(result) <= 63
         {{
           let mut s: String = string_new();
           {body}
           return move s;
         }}",
        args.join(", ")
    );
    let mut prog = pruv_core::parse(&false_bound).unwrap();
    let tt = pruv_core::check::check(&mut prog).unwrap();
    let errors = verify_program(&prog, &tt, None).unwrap();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, "ensures");
    use pruv_core::pyjson::Json;
    let Some(Json::Obj(fields)) = &errors[0].counterexample else {
        panic!("{errors:?}")
    };
    for i in 0..64 {
        assert!(fields.contains(&(format!("b{i}"), Json::Bool(true))));
    }

    // A Vec has the same optional literal growth without quantified byte
    // axioms, so a false bound must produce an actual counterexample.
    let pushes = body
        .replace("string_push_str", "vec_push::<i64>")
        .replace("\"x\"", "1");
    verify(
        &format!(
            "fn build({}) -> Vec<i64> ! alloc
           ensures len(result) <= 63
         {{
           let mut s: Vec<i64> = vec_new::<i64>();
           {pushes}
           return move s;
         }}",
            args.join(", ")
        ),
        false,
    );
}

#[test]
fn byte_proof_can_still_use_the_full_prefix() {
    let src = format!(
        "fn build() -> String ! alloc
           ensures len(result) == 16 && result[15] == 120
         {{
           let mut s: String = string_new();
           {}
           return move s;
         }}",
        "s = string_push_str(move s, \"x\");\n".repeat(16)
    );
    let trace = verify(&src, true);
    assert!(trace.obligations.iter().any(|o| o.attempts.len() > 1));
    verify(&src.replace("== 120", "== 121"), false);
}

#[test]
fn match_and_if_keep_the_selected_bytes_and_scalar() {
    let src = r#"
fn build(x: Option<i64>, b: bool) -> String ! alloc
  ensures len(result) == 2
  ensures b ==> result[0] == 97
  ensures !b ==> result[0] == 98
  ensures is_some(x) ==> result[1] == 99
  ensures !is_some(x) ==> result[1] == 100
{
  let mut s: String = string_new();
  let mut some: bool = false;
  if b { s = string_push_str(move s, "a"); }
  if !b { s = string_push_str(move s, "b"); }
  match x {
    Some(n) => { some = true; s = string_push_str(move s, "c"); },
    None => {},
  }
  if !some { s = string_push_str(move s, "d"); }
  return move s;
}
"#;
    let trace = verify(src, true);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "call_requires")
            .count(),
        4
    );
    verify(&src.replace("== 100", "== 99"), false);
}

#[test]
fn slice_offsets_use_the_destination_index() {
    let src = r#"
fn append(take a: String, t: str, lo: i64, hi: i64) -> String ! alloc
  requires 0 <= lo && lo <= hi && hi <= len(t)
  requires is_char_boundary(t, lo) && is_char_boundary(t, hi)
  requires len(a) + hi <= 1099511627776
  ensures len(result) == len(a) + hi - lo
  ensures forall i in len(a)..len(result): result[i] == t[lo + i - len(a)]
{
  return string_push_str(move a, subview(t, lo, hi));
}
"#;
    verify(src, true);
    verify(&src.replace("t[lo + i - len(a)]", "0"), false);
}

#[test]
fn early_return_does_not_reach_the_shared_tail() {
    let src = r#"
fn build(a: bool, b: bool, c: bool, d: bool) -> Vec<i64> ! alloc
  ensures len(result) <= 4
  ensures a && b ==> len(result) == 0
  ensures a && !b ==> len(result) > 0 && result[0] == 1
{
  let mut v: Vec<i64> = vec_new::<i64>();
  if a {
    if b { return move v; }
    v = vec_push::<i64>(move v, 1);
  }
  if b { v = vec_push::<i64>(move v, 2); }
  if c { v = vec_push::<i64>(move v, 3); }
  if d { v = vec_push::<i64>(move v, 4); }
  return move v;
}
"#;
    verify(src, true);
    verify(&src.replace("len(result) <= 4", "len(result) <= 2"), false);
}

#[test]
fn view_lists_keep_their_prefix_sums() {
    let src = r#"
fn run(a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc {
  let mut v: Vec<ref str> = vec_new::<ref str>();
  if a { vec_push::<ref str>(inout v, "é"); }
  if b { vec_push::<ref str>(inout v, "x"); }
  if c { vec_push::<ref str>(inout v, "x"); }
  if d { vec_push::<ref str>(inout v, "x"); }
  assert a ==> vec_views_len::<ref str>(v, 1) == 2;
  assert a ==> vec_views_len::<ref str>(v, len(v)) == len(v) + 1;
  if a && b {
    vec_pop::<ref str>(inout v);
    assert vec_views_len::<ref str>(v, len(v)) == len(v) + 1;
  }
  return len(v);
}
"#;
    let trace = verify(src, true);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "assert")
            .count(),
        3
    );
}

#[test]
fn opaque_calls_and_maps_share_the_tail() {
    let src = r#"
opaque pred fn positive(x: i64) -> bool { return x > 0; }
fn run(m: HashMap<i64, bool>, a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
  ensures result <= 4
{
  let mut s: String = string_new();
  if a { assert positive(1) || !positive(1); s = string_push_str(move s, "a"); }
  if b { assert positive(2) || !positive(2); s = string_push_str(move s, "b"); }
  if c { assert positive(3) || !positive(3); s = string_push_str(move s, "c"); }
  if d { assert positive(4) || !positive(4); s = string_push_str(move s, "d"); }
  reveal positive;
  assert positive(1);
  return len(s);
}
"#;
    let trace = verify(src, true);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "ensures")
            .count(),
        1
    );
    verify(&src.replace("result <= 4", "result <= 3"), false);
}

#[test]
fn variable_growth_is_not_a_literal() {
    let src = r#"
fn build(t: str, a: bool, b: bool, c: bool, d: bool) -> String ! alloc
  requires len(t) <= 8
  ensures len(result) <= 11
{
  let mut s: String = string_new();
  if a { s = string_push_str(move s, t); }
  if b { s = string_push_str(move s, "b"); }
  if c { s = string_push_str(move s, "c"); }
  if d { s = string_push_str(move s, "d"); }
  return move s;
}
"#;
    verify(src, true);
    verify(&src.replace("<= 11", "<= 4"), false);
}

#[test]
fn selected_scoped_equations_expire() {
    let src = r#"
opaque pred fn positive(x: i64) -> bool { return x > 0; }
fn run(f: File, a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
  ensures a ==> positive(1)
{
  let mut s: String = string_new();
  reveal positive in {
    if a { assert positive(1) || !positive(1); s = string_push_str(move s, "a"); }
    if b { s = string_push_str(move s, "b"); }
    if c { s = string_push_str(move s, "c"); }
    if d { s = string_push_str(move s, "d"); }
  }
  return len(s);
}
"#;
    let trace = verify(src, false);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "ensures")
            .count(),
        1
    );
    verify(
        &src.replace("positive(1) || !positive(1)", "positive(1) == (1 > 0)"),
        true,
    );
    verify(
        &src.replace("return len(s);", "reveal positive; return len(s);"),
        true,
    );
}

#[test]
fn reveal_replays_a_scoped_call_saved_in_a_local() {
    verify(
        r#"
opaque fn positive(x: i64) -> bool { return x > 0; }
fn run(f: File, a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
{
  let mut s: String = string_new();
  let mut flag: bool = false;
  reveal positive in {
    if a { flag = positive(1); s = string_push_str(move s, "a"); }
    if b { s = string_push_str(move s, "b"); }
    if c { s = string_push_str(move s, "c"); }
    if d { s = string_push_str(move s, "d"); }
  }
  reveal positive; assert a ==> flag;
  return len(s);
}
"#,
        true,
    );
}

#[test]
fn map_updates_keep_presence_and_values_together() {
    let src = r#"
fn run(a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
  ensures a ==> result == 1
  ensures !a ==> result == 0
{
  let mut m: HashMap<i64, i64> = map_new::<i64, i64>();
  if a { m = map_insert::<i64, i64>(move m, 1, 1); }
  if b { m = map_insert::<i64, i64>(move m, 2, 2); }
  if c { m = map_insert::<i64, i64>(move m, 3, 3); }
  if d { m = map_insert::<i64, i64>(move m, 4, 4); }
  assert map_contains::<i64, i64>(m, 1) == a;
  match map_get::<i64, i64>(m, 1) {
    Some(x) => { return x; }
    None => { return 0; }
  }
}
"#;
    let trace = verify(src, true);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "assert")
            .count(),
        1
    );
    verify(&src.replace("result == 1", "result == 2"), false);
}

#[test]
fn plain_reveal_stays_on_its_exit_for_later_calls() {
    let src = r#"
opaque pred fn positive(x: i64) -> bool { return x > 0; }
fn run(a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
  ensures a ==> positive(1)
{
  let mut s: String = string_new();
  if a { reveal positive; s = string_push_str(move s, "a"); }
  if b { s = string_push_str(move s, "b"); }
  if c { s = string_push_str(move s, "c"); }
  if d { s = string_push_str(move s, "d"); }
  return len(s);
}
"#;
    let trace = verify(src, true);
    assert_eq!(
        trace
            .obligations
            .iter()
            .filter(|o| o.code == "ensures")
            .count(),
        1
    );
    verify(&src.replace("a ==>", "!a ==>"), false);
}

#[test]
fn shared_quantifier_range_does_not_hide_a_changed_element() {
    let src = r#"
fn replace(take a: Vec<i64>) -> Vec<i64> ! alloc
  requires len(a) == 1
  requires forall i in 0..2: i < len(a) ==> a[i] == 1
  requires forall i in 0..len(a): exists j in 0..len(a): a[i] == a[j]
  ensures forall i in 0..2: result[i] == 1
{
  return vec_push::<i64>(move a, 2);
}
"#;
    verify(src, false);
    verify(&src.replace("move a, 2", "move a, 1"), true);
}

#[test]
fn scoped_reveal_restores_the_incoming_conditional_reveal() {
    let src = r#"
opaque fn positive(x: i64) -> bool { return x > 0; }
fn run(a: bool, b: bool, c: bool, d: bool) -> i64 ! alloc
{
  let mut s: String = string_new();
  if a { reveal positive; s = string_push_str(move s, "a"); }
  if b { s = string_push_str(move s, "b"); }
  if c { s = string_push_str(move s, "c"); }
  if d { s = string_push_str(move s, "d"); }
  let mut flag: bool = false;
  reveal positive in { flag = positive(1); }
  assert a ==> flag;
  return len(s);
}
"#;
    verify(src, true);
    let other = src.replace("assert a ==> flag;", "assert !a ==> flag;");
    let mut prog = pruv_core::parse(&other).unwrap();
    let tt = pruv_core::check::check(&mut prog).unwrap();
    let errors = verify_program(&prog, &tt, None).unwrap();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, "assert");
}

#[test]
fn empty_map_fields_and_last_removal_exclude_every_key() {
    let src = r#"
struct Bag { items: HashMap<i64, i64> }
fn field(b: Bag, key: i64) -> bool
  requires len(b.items) == 0
  ensures !result
{
  return map_contains::<i64, i64>(b.items, key);
}
fn remove(take before: HashMap<i64, i64>, key: i64, other: i64) -> bool
  requires len(before) == 1
  ensures !result
{
  let mut m: HashMap<i64, i64> = move before;
  let removed: bool = map_remove::<i64, i64>(inout m, key);
  return removed && map_contains::<i64, i64>(m, other);
}
"#;
    verify(src, true);
    verify(
        &src.replace("len(b.items) == 0", "len(b.items) == 1"),
        false,
    );
    verify(&src.replace("len(before) == 1", "len(before) == 2"), false);
}
