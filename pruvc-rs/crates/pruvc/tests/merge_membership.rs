//! Regression tests for quantified collection contracts and their callees.
#![cfg(feature = "llvm")]

fn check(src: &str, error: Option<&str>) {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("test.pruv");
    std::fs::write(&input, src).unwrap();
    for (backend, ext) in [("rust", "rs"), ("llvm", "ll")] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_pruvc"))
            .arg(&input)
            .args(["--backend", backend, "--emit", ext, "-o"])
            .arg(dir.path().join(format!("test.{ext}")))
            .output().unwrap();
        let diag = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert_eq!(output.status.success(), error.is_none(), "{backend}: {diag}");
        if let Some(code) = error {
            assert!(diag.contains(&format!("\"code\": \"{code}\"")), "{backend}: {diag}");
        }
    }
}

#[test]
fn merge_preserves_membership_and_order_together() {
    check(include_str!("merge_membership.pruv"), None);
}

#[test]
fn uncovered_boundary_still_needs_a_proof() {
    let src = r#"
fn check(a: [i64]) -> bool
  requires len(a) == 3
  requires forall k in 0..1: a[k] == 7
  requires forall k in 2..3: a[k] == 7
  requires forall k in 0..3: exists j in 0..3: a[k] == a[j]
  ensures forall k in 0..3: a[k] == 7
{ return true; }
"#;
    check(src, Some("ensures"));
    check(&src.replace("2..3", "1..3"), None);
}

#[test]
fn iterator_tests_use_the_item_and_current_captures() {
    let src = r#"
pub fn same(a: [u16], needle: u16) -> bool
  ensures result == (forall i in 0..len(a): a[i] == i64(needle))
{ return a.iter().all(|x: u16| -> bool { return x == needle; }); }
pub fn found(a: [bool]) -> bool
  ensures result == (exists i in 0..len(a): a[i])
{ return a.iter().any(|x: bool| -> bool { return x; }); }
pub fn three(a: [u16]) -> bool
  requires len(a) == 3 && a[0] == 45 && a[1] == 45 && a[2] == 45
  ensures result
{ return a.iter().all(|x: u16| -> bool { return x == 45; }); }
"#;
    check(src, None);
    check(&src.replace("a[2] == 45", "a[2] == 46"), Some("ensures"));
    check(&src.replace("x == needle", "x != needle"), Some("ensures"));
}

#[test]
fn split_push_checks_progress_even_on_empty_text() {
    let src = r#"
pub fn pieces(text: str) -> Vec<String> ! alloc
  requires len(text) <= 4096
  ensures len(result) > 0 && len(result) <= len(text) + 2
{
  let mut out: Vec<String> = vec_new::<String>();
  for piece in text.split('\n') {
    out = vec_push::<String>(move out, string_from(piece));
  }
  return move out;
}
"#;
    check(src, None);
    check(&src.replace("split('\\n')", "lines()"), Some("ensures"));
    check(&src.replace("out = vec_push", "if len(piece) == 0 { continue; } out = vec_push"), Some("ensures"));
}

#[test]
fn costed_helper_leaves_only_the_wrappers_contract() {
    let src = r#"
pub fn helper(x: i64) -> i64 ensures result == x cost 0 { return x; }
pub fn wrap(x: i64) -> i64 ensures result == x { return helper(x); }
pub fn test(x: i64) -> i64 ensures result == wrap(x) { return x; }
"#;
    check(src, None);
    check(&src.replace("ensures result == x {", "{"), Some("ensures"));
    check(&src.replace("== wrap(x)", "== helper(x)"), Some("call_in_contract"));
}

#[test]
fn empty_collections_cannot_contain_keys() {
    let src = r#"
fn lookup(m: HashMap<i64, i64>, key: i64) -> bool
  requires len(m) == 0
  ensures !result
{
  match map_get::<i64, i64>(m, key) {
    Some(v) => { return true; }
    None => { return false; }
  }
}
fn insert(take initial: HashSet<i64>, key: i64) -> bool ! alloc
  requires len(initial) == 0
  ensures result
{
  let mut s: HashSet<i64> = move initial;
  let fresh: bool = set_insert::<i64>(inout s, key);
  return fresh && len(s) == 1;
}
"#;
    check(src, None);
    check(&src.replace("len(m) == 0", "len(m) == 1"), Some("ensures"));
    check(&src.replace("len(initial) == 0", "len(initial) == 1"), Some("ensures"));
}

#[test]
fn quantified_mask_still_checks_indices_and_arithmetic() {
    let src = r#"
fn low_bit(a: [i64]) -> bool
  ensures forall i in 0..len(a): a[i] & 1 >= 0
{ return true; }
"#;
    check(src, None);
    check(&src.replace("a[i]", "a[i + 1]"), Some("contract_domain"));
    check(&src.replace("a[i]", "(a[i] + 1)"), Some("contract_domain"));
    check(&src.replace("a[i] & 1", "1 & (a[i] + 1)"), Some("contract_domain"));
    check(&src.replace("a[i] & 1", "1 >> a[i]"), Some("contract_domain"));
}
