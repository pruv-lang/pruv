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
        body.push_str(&format!("if b{i} {{ s = string_push_str(move s, \"x\"); }}\n"));
    }
    let trace = verify(&format!(
        "fn build({}) -> String ! alloc
           ensures len(result) <= 64
         {{
           let mut s: String = string_new();
           {body}
           return move s;
         }}", args.join(", ")), true);
    assert_eq!(trace.obligations.len(), 65);

    // A Vec has the same optional literal growth without quantified byte
    // axioms, so a false bound must produce an actual counterexample.
    let pushes = body.replace("string_push_str", "vec_push::<i64>").replace("\"x\"", "1");
    verify(&format!(
        "fn build({}) -> Vec<i64> ! alloc
           ensures len(result) <= 63
         {{
           let mut s: Vec<i64> = vec_new::<i64>();
           {pushes}
           return move s;
         }}", args.join(", ")), false);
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
         }}", "s = string_push_str(move s, \"x\");\n".repeat(16));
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
    assert_eq!(trace.obligations.iter().filter(|o| o.code == "call_requires").count(), 4);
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
  if a { vec_push::<ref str>(inout v, "x"); }
  if b { vec_push::<ref str>(inout v, "x"); }
  if c { vec_push::<ref str>(inout v, "x"); }
  if d { vec_push::<ref str>(inout v, "x"); }
  assert vec_views_len::<ref str>(v, len(v)) == len(v);
  return len(v);
}
"#;
    verify(src, true);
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
