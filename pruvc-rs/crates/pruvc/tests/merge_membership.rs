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

#[test]
fn utf8_scalar_reads_match_all_four_widths() {
    let src = r#"
pub fn first(text: str) -> u32
    requires len(text) > 0
    ensures text[0] < 128 ==> i64(result) == text[0]
    ensures len(text) == 2 && text[0] == 195 && text[1] == 169 ==> result == 233
    ensures len(text) == 3 && text[0] == 234 && text[1] == 176 && text[2] == 128 ==> result == 44032
    ensures len(text) == 4 && text[0] == 240 && text[1] == 159 && text[2] == 152 && text[3] == 128 ==> result == 128512
{
    for c in text.chars()
        invariant index(c) == 0
    {
        return u32(c);
    }
    return 0;
}
"#;
    check(src, None);
    check(&src.replace("text[2] == 128", "text[2] == 129"), Some("ensures"));
    check(&src.replace("128512", "128513"), Some("ensures"));
}

#[test]
fn quotes_count_only_the_matching_lead_byte() {
    let src = r#"
pub fn shell_quote(s: str) -> String ! alloc
    requires len(s) <= 274877906942
    ensures len(result) == len(s) + 2 + 3 * count(k in 0..len(s): s[k] == 39)
    ensures len(s) + 2 <= len(result) && len(result) <= 4 * len(s) + 2
    ensures len(result) >= 2 && result[0] == 39 && result[len(result) - 1] == 39
{
    let mut out: String = string_new();
    out = string_push_char(move out, '\'');
    for c in s.chars()
        invariant len(out) == index(c) + 1 + 3 * count(k in 0..index(c): s[k] == 39)
        invariant 1 + index(c) <= len(out)
        invariant 1 <= len(out) && len(out) <= 1 + 4 * index(c) && out[0] == 39
    {
        if c == '\'' {
            out = string_push_str(move out, "'\\''");
        } else {
            out = string_push_char(move out, c);
        }
    }
    out = string_push_char(move out, '\'');
    return move out;
}
"#;
    check(src, None);
    check(&src.replace("s[k] == 39", "s[k] == 169"), Some("invariant_preserved"));
}

#[test]
fn split_counts_are_monotone() {
    let src = r#"
pub fn prefix(text: str, end: i64) -> bool
    requires 0 <= end && end <= len(text)
    ensures count(k in 0..end: text[k] == 44) <= count(k in 0..len(text): text[k] == 44)
    ensures end < len(text) && text[end] == 44 ==> count(k in end..len(text): text[k] == 44) > 0
{ return true; }
"#;
    check(src, None);
    check(&src.replace("text[end] == 44", "text[end] == 45"), Some("ensures"));
}

#[test]
fn nested_count_binders_keep_their_scopes() {
    let src = r#"
pub fn same(a: [i64], b: [i64]) -> bool
    ensures count(i in 0..len(a): exists j in 0..len(b): a[i] == b[j]) ==
            count(x in 0..len(a): exists y in 0..len(b): a[x] == b[y])
{ return true; }
"#;
    check(src, None);
    check(&src.replace("exists y", "forall y"), Some("ensures"));
    check(&src.replace("a[x] == b[y]", "a[x] != b[y]"), Some("ensures"));
}

#[test]
fn one_utf16_push_reserves_the_pending_low_unit() {
    let src = r#"
// A path is borrowed and its complete slug is returned as an owned String.
pub fn transform(path: str) -> String ! alloc
  requires len(path) <= 549755813888
  ensures len(result) <= len(path)
{
  let mut slug: String = string_with_capacity(len(path));
  for unit in path.encode_utf16()
    invariant len(slug) + pending_low(unit) <= index(unit)
  {
    if (65 <= unit && unit <= 90) || (97 <= unit && unit <= 122) || (48 <= unit && unit <= 57) {
      slug = string_push_char(move slug, u8(unit));
    } else {
      slug = string_push_char(move slug, '-');
    }
  }
  return move slug;
}
"#;
    check(src, None);
    check(&src.replace(" + pending_low(unit)", ""), Some("invariant_preserved"));
}

#[test]
fn one_record_uses_both_field_domains() {
    let src = r#"
pub struct Column {
    left: i64,
    right: i64,
}

pub fn visible_columns(columns: [Column], scroll_left: f64, client_width: i64) -> usize
    requires f64_is_finite(scroll_left) && 0 <= client_width && client_width <= 2147483647
    ensures result <= len(columns)
    ensures len(columns) == 0 ==> result == 0
    ensures len(columns) == 1 ==> ((result == 1) ==
        (f64(columns[0].right) <= scroll_left + f64(client_width) + 2.0 &&
         f64(columns[0].left) >= scroll_left - 2.0))
{
    let mut seen: usize = 0;
    for column in columns
        invariant seen <= index(column)
        invariant len(columns) == 1 && index(column) == 1 ==> ((seen == 1) ==
            (f64(columns[0].right) <= scroll_left + f64(client_width) + 2.0 &&
             f64(columns[0].left) >= scroll_left - 2.0))
    {
        if f64(column.right) <= scroll_left + f64(client_width) + 2.0 &&
           f64(column.left) >= scroll_left - 2.0
        {
            seen = seen + 1;
        }
    }
    return seen;
}
"#;
    check(src, None);
}

#[test]
fn filter_keeps_each_positive_index() {
    let src = r#"
pub fn kept_groups(sizes: [i64]) -> Vec<i64> ! alloc
    ensures forall k in 0..len(sizes): sizes[k] > 0 ==> (exists j in 0..len(result): result[j] == k)
    ensures len(result) <= len(sizes)
    ensures (len(result) > 0) == (exists j in 0..len(sizes): sizes[j] > 0)
    ensures forall j in 0..len(result): 0 <= result[j] && result[j] < len(sizes) && sizes[result[j]] > 0
    ensures forall j in 1..len(result): result[j - 1] < result[j]
{
    let mut out: Vec<i64> = vec_new::<i64>();
    vec_reserve::<i64>(inout out, len(sizes));
    let mut i: usize = 0;
    while i < len(sizes)
        invariant forall k in 0..i64(i): sizes[k] > 0 ==> (exists j in 0..len(out): out[j] == k)
        invariant i <= len(sizes) && len(out) <= i
        invariant (len(out) > 0) == (exists j in 0..i64(i): sizes[j] > 0)
        invariant forall j in 0..len(out): 0 <= out[j] && out[j] < i && sizes[out[j]] > 0
        invariant forall j in 1..len(out): out[j - 1] < out[j]
        decreases len(sizes) - i
    {
        if sizes[i] > 0 { out = vec_push::<i64>(move out, i64(i)); }
        i = i + 1;
    }
    return move out;
}
"#;
    check(src, None);
    check(&src.replace("sizes[i] > 0", "sizes[i] > 1"), Some("invariant_preserved"));
}

#[test]
fn lowercase_keeps_unchanged_runs() {
    let src = r#"
pub fn ascii_lower(text: str) -> String ! alloc
  requires len(text) <= 1048576
  ensures len(result) == len(text)
  ensures forall k in 0..len(text): (65 <= text[k] && text[k] <= 90 ==> result[k] == text[k] + 32) && ((text[k] < 65 || text[k] > 90) ==> result[k] == text[k])
{
  let bytes: ref [u8] = str_bytes(text);
  let n: usize = usize(len(bytes));
  let mut out: String = string_with_capacity(len(text));
  let mut run: usize = 0;
  let mut i: usize = 0;
  while i < n
    invariant run <= i && i <= n && n == len(text) && n == len(bytes)
    invariant len(out) == run && is_char_boundary(text, i64(run))
    invariant forall k in 0..i64(run): (65 <= text[k] && text[k] <= 90 ==> out[k] == text[k] + 32) && ((text[k] < 65 || text[k] > 90) ==> out[k] == text[k])
    invariant forall k in i64(run)..i64(i): text[k] < 65 || text[k] > 90
    decreases n - i
  {
    let byte: u8 = bytes[i];
    if 65 <= byte && byte <= 90 {
      out = string_push_str(move out, subview(text, i64(run), i64(i)));
      out = string_push_char(move out, byte + 32);
      run = i + 1;
    }
    i = i + 1;
  }
  out = string_push_str(move out, subview(text, i64(run), i64(n)));
  return move out;
}
"#;
    check(src, None);
    check(&src.replace("byte + 32", "byte + 31"), Some("invariant_preserved"));
}

#[test]
fn utf16_budget_covers_the_remaining_suffix() {
    let src = r#"
fn step(byte: u8) -> i64
    ensures 0 <= result && result <= 2
    ensures (result == 0) == (128 <= byte && byte < 192)
    ensures 192 <= byte && byte < 240 ==> result == 1
    ensures byte < 128 ==> result == 1
    ensures byte >= 240 ==> result == 2
{
    if byte >= 240 { return 2; }
    if byte < 128 || byte >= 192 { return 1; }
    return 0;
}

pub fn clip_len(text: str, chars: i64) -> usize
    requires chars >= 0
    ensures result <= len(text)
    ensures is_char_boundary(text, i64(result))
    ensures (forall k in 0..len(text): text[k] < 128) && chars <= len(text) ==> result == chars
    ensures len(text) <= chars ==> result == len(text)
    ensures (count(k in 0..len(text): text[k] < 128 || text[k] >= 192) + count(k in 0..len(text): text[k] >= 240)) <= chars ==> result == len(text)
    ensures chars == 0 ==> result == 0
{
    if chars == 0 { return 0; }
    if chars >= len(text) { return usize(len(text)); }
    let bytes: ref [u8] = str_bytes(text);
    let mut i: usize = 0;
    let mut left: i64 = chars;
    while i < usize(len(bytes))
        invariant i <= len(bytes) && len(bytes) == len(text) && 0 <= left && left <= chars
        invariant (count(k in 0..len(text): text[k] < 128 || text[k] >= 192) + count(k in 0..len(text): text[k] >= 240)) <= chars ==> (count(k in i64(i)..len(text): text[k] < 128 || text[k] >= 192) + count(k in i64(i)..len(text): text[k] >= 240)) <= left
        invariant chars - left <= 2 * i64(i)
        invariant (forall k in 0..len(text): text[k] < 128) ==> chars - left == i64(i)
        decreases len(bytes) - i64(i)
    {
        let units: i64 = step(u8(bytes[i]));
        if units > left { return i; }
        left = left - units;
        i = i + 1;
    }
    return i;
}
"#;
    check(src, None);
}

#[test]
fn utf16_cut_spends_at_most_one_extra_unit() {
    let src = r#"
pub fn cut_offset(text: str) -> usize
  ensures result <= len(text) && is_char_boundary(text, i64(result))
  ensures result < len(text) ==> result >= 39999
{
  let mut units: usize = 0;
  let mut i: usize = 0;
  while i < len(text)
    invariant units <= i + 1 && (units > i ==> i > 0 && text[i64(i)-1] >= 240)
    invariant i <= len(text) && units <= 2 * i && units <= 40000
    decreases len(text) - i
  {
    let byte: u8 = text[i];
    if byte < 128 || byte >= 192 {
      let width: usize = if byte >= 240 { 2 } else { 1 };
      if units + width > 40000 {
        return i;
      }
      units = units + width;
    }
    i = i + 1;
  }
  return i;
}
"#;
    check(src, None);
    check(&src.replace("result >= 39999", "result >= 40000"), Some("ensures"));
}

#[test]
fn remaining_sum_respects_the_drop_threshold() {
    let src = r#"
fn max_rows() -> usize ensures result == 10000 { return 10000; }
fn target_rows() -> usize ensures result == 9000 { return 9000; }
fn max_units() -> usize ensures result == 8388608 { return 8388608; }
fn target_units() -> usize ensures result == 7340032 { return 7340032; }

pub fn limit_drop(units: Vec<usize>) -> usize
  requires len(units) <= 1073741824
  requires forall k in 0..len(units): units[k] <= 4294967296
  ensures result > 0 ==> sum(k in i64(result)..len(units): i64(units[k])) <= 7340032
  ensures result == 0 ==> sum(k in 0..len(units): i64(units[k])) <= 8388608
  ensures result <= usize(len(units))
  ensures len(units) > 10000 ==> usize(len(units)) - result <= 9000
  ensures result > 0 ==> usize(len(units)) - result <= 9000
  ensures len(units) == 1 && units[0] <= 8388608 ==> result == 0
  ensures len(units) == 1 && units[0] > 8388608 ==> result == 1
{
    let n: usize = usize(len(units));
    if n == 0 { return 0; }
    let mut bytes: usize = vec_get::<usize>(units, 0);
    let mut i: usize = 1;
    while i < n
      invariant i64(bytes) == sum(k in 0..i64(i): i64(units[k]))
      invariant 1 <= i && i <= n
      invariant bytes <= i * 4294967296
      invariant n == 1 && i == 1 ==> bytes == units[0]
      decreases n - i
    {
        bytes = bytes + vec_get::<usize>(units, i64(i));
        i = i + 1;
    }
    if n <= max_rows() && bytes <= max_units() { return 0; }
    let mut drop: usize = 0;
    while drop < n
      invariant sum(k in i64(drop)..len(units): i64(units[k])) <= i64(bytes)
      invariant drop <= n
      invariant n == 1 && drop == 0 ==> bytes > 8388608
      decreases n - drop
    {
        if n - drop <= target_rows() && bytes <= target_units() { return drop; }
        if vec_get::<usize>(units, i64(drop)) <= bytes {
            bytes = bytes - vec_get::<usize>(units, i64(drop));
        } else {
            bytes = 0;
        }
        drop = drop + 1;
    }
    return drop;
}
"#;
    check(src, None);
}

#[test]
fn high_surrogate_matches_the_supplementary_scalar() {
    let src = r#"
pub fn high(text: str) -> u16
    requires len(text) == 4 && text[0] == 240 && text[1] == 159 && text[2] == 152 && text[3] == 128
    ensures result == 55357
{
    for unit in text.encode_utf16()
        invariant index(unit) == 0
    {
        return unit;
    }
    return 0;
}
"#;
    check(src, None);
    check(&src.replace("55357", "55358"), Some("ensures"));
}

#[test]
fn continuation_bytes_fit_the_preceding_unit_budget() {
    let src = r#"
pub fn utf16_units(text: str) -> usize
  ensures len(text) <= 3 * i64(result)
  ensures result <= 2 * usize(len(text))
  ensures (forall k in 0..len(text): text[k] < 128) ==> result == usize(len(text))
{
    let bytes: ref [u8] = str_bytes(text);
    let mut units: usize = 0;
    let mut i: usize = 0;
    while i < usize(len(bytes))
      invariant i <= usize(len(bytes))
      invariant i64(i) + 1 <= len(text) && 128 <= text[i64(i)] && text[i64(i)] < 192 ==> i64(i) + 1 <= 3 * i64(units)
      invariant i64(i) + 2 <= len(text) && 128 <= text[i64(i)] && text[i64(i)] < 192 && 128 <= text[i64(i) + 1] && text[i64(i) + 1] < 192 ==> i64(i) + 2 <= 3 * i64(units)
      invariant i64(i) + 3 <= len(text) && 128 <= text[i64(i)] && text[i64(i)] < 192 && 128 <= text[i64(i) + 1] && text[i64(i) + 1] < 192 && 128 <= text[i64(i) + 2] && text[i64(i) + 2] < 192 ==> i64(i) + 3 <= 3 * i64(units)
      invariant i64(i) <= 3 * i64(units)
      invariant units <= 2 * i
      invariant (forall k in 0..len(text): text[k] < 128) ==> units == i
      decreases usize(len(bytes)) - i
    {
        let byte: u8 = bytes[i];
        if byte < 128 || byte >= 192 {
            units = units + 1;
            if byte >= 240 { units = units + 1; }
        }
        i = i + 1;
    }
    return units;
}
"#;
    check(src, None);
}
