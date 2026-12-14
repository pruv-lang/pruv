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

#[test]
fn pending_low_uses_the_last_two_payload_bytes() {
    let src = r#"
pub fn last(text: str) -> u16
    requires len(text) == 4 && text[0] == 240 && text[1] == 159 && text[2] == 152 && text[3] == 128
    ensures result == 56832
{
    for unit in text.encode_utf16()
        invariant index(unit) == 0 || (index(unit) == 4 && pending_low(unit) == 1)
    {
        if unit >= 56320 { return unit; }
    }
    return 0;
}
"#;
    check(src, None);
    check(&src.replace("56832", "56833"), Some("ensures"));
    check(&src.replace("text[3] == 128", "text[3] == 129"), Some("ensures"));
}

#[test]
fn literal_arithmetic_uses_the_expected_width() {
    let src = r#"
pub fn timeout() -> usize
  ensures result == 65000
{ return 60000 + 5000; }

fn id(x: u8) -> u8 { return x; }
fn half() -> u8 { return 6 / 2; }
fn remainder() -> u8 { return 8 % 3; }
fn signed() -> i8 { return (0 - 7) / 2; }
fn checked() -> u8
  ensures result == half() + remainder() && signed() == (0 - 3)
{ return id(2 + 3); }

fn narrow() -> u8
  ensures result == 42
{ return (6 * 8 - 6) / 1; }
"#;
    check(src, None);
    check(&src.replace("6 * 8", "36 * 8"), Some("overflow"));
    check(&src.replace("6 * 8", "256 * 8"), Some("int_range"));
    check(&src.replace("6 * 8", "i64(6) * 8"), Some("type_mismatch"));
    check(&src.replace("/ 1", "/ 0"), Some("div"));
}

#[test]
fn equal_visible_keys_select_every_matching_row() {
    let src = r#"
pub enum Who { User, Agent }
pub struct Visit { id: String, who: Who, at: i64 }
pub fn remove_by_ids(rows: Vec<Visit>, wanted: Vec<String>) -> Vec<usize> ! alloc
  requires len(wanted) < 1073741824 && len(rows) < 1099511627776
  ensures len(result) <= len(rows)
  ensures forall j in 0..len(result): result[j] < usize(len(rows))
  ensures forall r in 0..len(rows): (exists w in 0..len(wanted): string_eq(rows[r].id, wanted[w])) ==> (exists q in 0..len(result): result[q] == usize(r))
{
    let mut set: HashSet<ref str> = set_new::<ref str>();
    let mut i: usize = 0;
    while i < usize(len(wanted))
      invariant i <= usize(len(wanted)) && usize(len(set)) <= i
      invariant forall w in 0..i64(i): set_contains::<ref str>(set, wanted[w])
      decreases usize(len(wanted)) - i
    {
        let _fresh: bool = set_insert::<ref str>(inout set, vec_get::<String>(wanted, i64(i)));
        i = i + 1;
    }
    let mut out: Vec<usize> = vec_new::<usize>();
    i = 0;
    while i < usize(len(rows))
      invariant i <= usize(len(rows)) && usize(len(out)) <= i
      invariant forall j in 0..len(out): out[j] < i
      invariant forall r in 0..i64(i): (exists w in 0..len(wanted): string_eq(rows[r].id, wanted[w])) ==> (exists q in 0..len(out): out[q] == usize(r))
      decreases usize(len(rows)) - i
    {
        let row: ref Visit = vec_get::<Visit>(rows, i64(i));
        if set_contains::<ref str>(set, row.id) {
            out = vec_push::<usize>(move out, i);
        }
        i = i + 1;
    }
    return move out;
}

fn lookup(a: str, b: str) -> bool ! alloc
  requires string_eq(a, b)
  ensures result
{
  let mut ids: HashSet<ref str> = set_new::<ref str>();
  let fresh: bool = set_insert::<ref str>(inout ids, a);
  return set_contains::<ref str>(ids, b);
}
"#;
    check(src, None);
    check(&src.replace("requires string_eq(a, b)", "requires len(a) == len(b)"), Some("ensures"));
}

#[test]
fn filtered_items_keep_their_rank_including_duplicates() {
    let src = r#"
pub fn want_children(children: [i64], overlay_free: [bool], top: i64) -> Vec<i64> ! alloc
    requires len(children) == len(overlay_free)
    ensures forall q in 0..len(result): (exists k in 0..len(children): result[q] == children[k] && children[k] != top && !overlay_free[k])
    ensures forall k in 0..len(children): children[k] != top && !overlay_free[k] ==> (exists q in 0..len(result): result[q] == children[k])
    ensures len(result) == count(t in 0..len(children): children[t] != top && !overlay_free[t])
    ensures forall k in 0..len(children): children[k] != top && !overlay_free[k] ==> (exists q in 0..len(result): q == count(t in 0..k: children[t] != top && !overlay_free[t]) && result[q] == children[k])
{
    let mut out: Vec<i64> = vec_new::<i64>();
    let mut i: i64 = 0;
    while i < len(children)
        invariant 0 <= i && i <= len(children) && len(out) <= i
        invariant forall q in 0..len(out): (exists k in 0..i: out[q] == children[k] && children[k] != top && !overlay_free[k])
        invariant forall k in 0..i: children[k] != top && !overlay_free[k] ==> (exists q in 0..len(out): out[q] == children[k])
    invariant len(out) == count(t in 0..i: children[t] != top && !overlay_free[t])
    invariant forall k in 0..i: children[k] != top && !overlay_free[k] ==> (exists q in 0..len(out): q == count(t in 0..k: children[t] != top && !overlay_free[t]) && out[q] == children[k])
        decreases len(children) - i
    {
        let id: i64 = children[i];
        if id != top && !overlay_free[i] {
            out = vec_push::<i64>(move out, id);
        }
        i = i + 1;
    }
    return move out;
}
"#;
    check(src, None);
    check(&src.replace("if id != top && !overlay_free[i]", "if i > 0 && id != top && !overlay_free[i]"), Some("invariant_preserved"));
}

#[test]
fn engine_mask_tracks_every_bit() {
    let src = r#"
fn contains(engines: [i64], engine: i64) -> bool
    ensures result == !(forall k in 0..len(engines): engines[k] != engine)
{
    let mut i: usize = 0;
    while i < usize(len(engines))
        invariant i <= len(engines)
        invariant forall k in 0..i64(i): engines[k] != engine
        decreases len(engines) - i64(i)
    {
        if engines[i] == engine { return true; }
        i = i + 1;
    }
    return false;
}

pub fn engine_mask(engines: [i64]) -> i64
    ensures ((result / 1) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 0)
    ensures ((result / 2) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 1)
    ensures ((result / 4) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 2)
    ensures ((result / 8) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 3)
    ensures ((result / 16) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 4)
    ensures ((result / 32) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 5)
    ensures ((result / 64) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 6)
    ensures ((result / 128) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 7)
    ensures ((result / 256) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 8)
    ensures ((result / 512) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 9)
    ensures 0 <= result && result < 1024
    ensures len(engines) == 0 ==> result == 0
    ensures len(engines) == 1 && engines[0] == 0 ==> result == 1
    ensures len(engines) == 1 && engines[0] == 9 ==> result == 512
{
    let mut engine: i64 = 0;
    let mut bit: i64 = 1;
    let mut mask: i64 = 0;
    while engine < 10
        invariant 0 <= engine && engine <= 10 && 0 <= mask && mask < bit
        invariant (engine == 0 && bit == 1) ||
                  (engine == 1 && bit == 2) ||
                  (engine == 2 && bit == 4) ||
                  (engine == 3 && bit == 8) ||
                  (engine == 4 && bit == 16) ||
                  (engine == 5 && bit == 32) ||
                  (engine == 6 && bit == 64) ||
                  (engine == 7 && bit == 128) ||
                  (engine == 8 && bit == 256) ||
                  (engine == 9 && bit == 512) ||
                  (engine == 10 && bit == 1024)
        invariant len(engines) == 0 ==> mask == 0
        invariant len(engines) == 1 && engines[0] == 0 ==> (engine == 0 ==> mask == 0) && (engine > 0 ==> mask == 1)
        invariant len(engines) == 1 && engines[0] == 9 ==> (engine < 10 ==> mask == 0) && (engine == 10 ==> mask == 512)
        invariant engine > 0 ==> ((mask / 1) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 0)
        invariant engine > 1 ==> ((mask / 2) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 1)
        invariant engine > 2 ==> ((mask / 4) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 2)
        invariant engine > 3 ==> ((mask / 8) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 3)
        invariant engine > 4 ==> ((mask / 16) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 4)
        invariant engine > 5 ==> ((mask / 32) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 5)
        invariant engine > 6 ==> ((mask / 64) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 6)
        invariant engine > 7 ==> ((mask / 128) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 7)
        invariant engine > 8 ==> ((mask / 256) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 8)
        invariant engine > 9 ==> ((mask / 512) % 2 == 1) == (exists k in 0..len(engines): engines[k] == 9)
        decreases 10 - engine
    {
        if contains(engines, engine) { mask = mask + bit; }
        bit = bit * 2;
        engine = engine + 1;
    }
    return mask;
}
"#;
    check(src, None);
    check(&src.replace("mask = mask + bit", "mask = mask + 0"), Some("invariant_preserved"));
}

#[test]
fn first_eligible_desktop_command_populates_a_table() {
    let src = r#"
pub struct Tables { found: Vec<i64>, menu: Vec<i64> }

fn valid_offsets(offs: [i64], size: i64) -> bool
    ensures (forall k in 0..len(offs): 0 <= offs[k] && offs[k] <= size && (k == 0 || offs[k - 1] <= offs[k])) ==> result
    ensures result ==> forall k in 0..len(offs): 0 <= offs[k] && offs[k] <= size && (k == 0 || offs[k - 1] <= offs[k])
{
    let mut previous: i64 = 0;
    let mut offset: usize = 0;
    while offset < usize(len(offs))
        invariant offset <= usize(len(offs))
        invariant offset == 0 ==> previous == 0
        invariant 0 <= previous && (offset == 0 || previous == offs[offset - 1])
        invariant forall k in 0..i64(offset): 0 <= offs[k] && offs[k] <= size && (k == 0 || offs[k - 1] <= offs[k])
        decreases usize(len(offs)) - offset
    {
        let current: i64 = offs[offset];
        if current < previous || current > size { return false; }
        previous = current;
        offset = offset + 1;
    }
    return true;
}

fn concrete_key(text: str, mac: bool) -> String ! alloc { return string_from(text); }
fn menu_takes_key(text: str) -> bool { return len(text) > 0; }
fn web_key_class(text: str, mac: bool) -> i64 { return 1; }

pub fn build_table(flags: [i64], offs: [i64], keys: Vec<String>, web: bool, mac: bool) -> Tables ! alloc
    requires len(flags) <= 4096 && len(offs) <= 4097 && len(keys) <= 16384
    ensures len(offs) != len(flags) + 1 ==> len(result.found) == 0 && len(result.menu) == 0
    ensures len(result.found) <= len(keys) && len(result.menu) <= len(keys)
    ensures web ==> len(result.menu) == 0
    ensures len(offs) == len(flags) + 1 && len(flags) > 0 && (forall k in 0..len(offs): 0 <= offs[k] && offs[k] <= len(keys) && (k == 0 || offs[k - 1] <= offs[k])) && offs[0] < offs[1] && flags[0] & 1 == 0 && flags[0] & 4 != 0 && !web ==> len(result.found) + len(result.menu) > 0
{
    let mut found: Vec<i64> = vec_new::<i64>();
    let mut menu: Vec<i64> = vec_new::<i64>();
    if len(offs) != len(flags) + 1 || !valid_offsets(offs, len(keys)) {
        return Tables { found: move found, menu: move menu };
    }
    let mut seen_found: HashSet<String> = set_new::<String>();
    let mut seen_menu: HashSet<String> = set_new::<String>();
    let mut c: usize = 0;
    while c < usize(len(flags))
        invariant c <= usize(len(flags))
        invariant len(found) <= offs[c] && len(menu) <= offs[c]
        invariant len(seen_found) <= len(found) && len(seen_menu) <= len(menu)
        invariant web ==> len(menu) == 0
        invariant c > 0 && len(offs) == len(flags) + 1 && len(flags) > 0 && (forall k in 0..len(offs): 0 <= offs[k] && offs[k] <= len(keys) && (k == 0 || offs[k - 1] <= offs[k])) && offs[0] < offs[1] && flags[0] & 1 == 0 && flags[0] & 4 != 0 && !web ==> len(found) + len(menu) > 0
        decreases usize(len(flags)) - c
    {
        let flag: i64 = flags[c];
        if flag & 1 == 0 && (!web || flag & 2 != 0) && flag & 4 != 0 {
            let start: usize = usize(offs[c]);
            let end: usize = usize(offs[c + 1]);
            let mut i: usize = start;
            while i < end
                invariant start <= i && i <= end && end <= usize(len(keys))
                invariant len(found) <= i64(i) && len(menu) <= i64(i)
                invariant len(seen_found) <= len(found) && len(seen_menu) <= len(menu)
                invariant web ==> len(menu) == 0
                invariant (c > 0 || i > start) && len(offs) == len(flags) + 1 && len(flags) > 0 && (forall k in 0..len(offs): 0 <= offs[k] && offs[k] <= len(keys) && (k == 0 || offs[k - 1] <= offs[k])) && offs[0] < offs[1] && flags[0] & 1 == 0 && flags[0] & 4 != 0 && !web ==> len(found) + len(menu) > 0
                decreases end - i
            {
                let key_index: usize = i;
                let key: ref str = vec_get::<String>(keys, i64(key_index));
                if key_index == start && !web && flag & 8 != 0 && menu_takes_key(key) && flag & 16 == 0 {
                    let value: String = concrete_key(key, mac);
                    if set_insert::<String>(inout seen_menu, move value) {
                        menu = vec_push::<i64>(move menu, i64(key_index));
                    }
                } else if !web || web_key_class(key, mac) != 1 {
                    let value: String = concrete_key(key, mac);
                    if set_insert::<String>(inout seen_found, move value) {
                        found = vec_push::<i64>(move found, i64(key_index));
                    }
                }
                i = i + 1;
            }
        }
        c = c + 1;
    }
    return Tables { found: move found, menu: move menu };
}
"#;
    check(src, None);
    check(&src.replace("if flag & 1 == 0", "if c > 0 && flag & 1 == 0"), Some("invariant_preserved"));
}

#[test]
fn trimmed_model_matches_with_unbounded_padding() {
    let src = r#"
fn ascii_space(byte: u8) -> bool
    ensures result == (byte == 32 || (byte >= 9 && byte <= 13))
{
    return byte == 32 || (byte >= 9 && byte <= 13);
}

fn skip_space(value: str) -> usize
    ensures result <= usize(len(value)) && is_char_boundary(value, i64(result))
    ensures forall k in 0..i64(result): value[k] == 32 || (value[k] >= 9 && value[k] <= 13)
    ensures i64(result) < len(value) ==> !(value[i64(result)] == 32 || (value[i64(result)] >= 9 && value[i64(result)] <= 13))
{
    let bytes: ref [u8] = str_bytes(value);
    let mut lo: usize = 0;
    while lo < usize(len(bytes))
        invariant lo <= usize(len(value)) && is_char_boundary(value, i64(lo))
        invariant forall k in 0..i64(lo): value[k] == 32 || (value[k] >= 9 && value[k] <= 13)
        decreases len(value) - i64(lo)
    {
        let byte: u8 = bytes[lo];
        if !ascii_space(byte) {
            break;
        }
        lo = lo + 1;
    }
    return lo;
}

fn claude_default(model: str) -> bool
    ensures result == string_eq(model, "sonnet")
{
    return string_eq(model, "sonnet");
}

fn codex_default(model: str) -> bool
    ensures result == string_eq(model, "gpt-5.6-luna")
{
    return string_eq(model, "gpt-5.6-luna");
}

pub fn default_model_swap(model: str, old_engine: i64) -> bool
    ensures old_engine == 0 ==> (result == (exists a in 0..len(model): a + 6 <= len(model) && (forall x in 0..a: model[x] == 32 || (model[x] >= 9 && model[x] <= 13)) && (forall y in a + 6..len(model): model[y] == 32 || (model[y] >= 9 && model[y] <= 13)) && (model[a + 0] == 115 && model[a + 1] == 111 && model[a + 2] == 110 && model[a + 3] == 110 && model[a + 4] == 101 && model[a + 5] == 116)))
    ensures old_engine == 1 ==> (result == (exists a in 0..len(model): a + 12 <= len(model) && (forall x in 0..a: model[x] == 32 || (model[x] >= 9 && model[x] <= 13)) && (forall y in a + 12..len(model): model[y] == 32 || (model[y] >= 9 && model[y] <= 13)) && (model[a + 0] == 103 && model[a + 1] == 112 && model[a + 2] == 116 && model[a + 3] == 45 && model[a + 4] == 53 && model[a + 5] == 46 && model[a + 6] == 54 && model[a + 7] == 45 && model[a + 8] == 108 && model[a + 9] == 117 && model[a + 10] == 110 && model[a + 11] == 97)))
    ensures old_engine != 0 && old_engine != 1 ==> !result
    ensures old_engine == 0 && len(model) < 6 ==> !result
    ensures old_engine == 1 && len(model) < 12 ==> !result
    ensures old_engine == 0 && len(model) == 6 ==> (result == string_eq(model, "sonnet"))
    ensures old_engine == 1 && len(model) == 12 ==> (result == string_eq(model, "gpt-5.6-luna"))
{
    if old_engine != 0 && old_engine != 1 {
        return false;
    }
    let bytes: ref [u8] = str_bytes(model);
    let lo: usize = skip_space(model);
    let mut hi: usize = usize(len(bytes));
    while hi > lo
        invariant lo <= hi && hi <= usize(len(model)) && is_char_boundary(model, i64(hi))
        invariant forall k in i64(hi)..len(model): model[k] == 32 || (model[k] >= 9 && model[k] <= 13)
        decreases i64(hi) - i64(lo)
    {
        let byte: u8 = bytes[hi - 1];
        if !ascii_space(byte) {
            break;
        }
        hi = hi - 1;
    }
    let trimmed: ref str = subview(model, i64(lo), i64(hi));
    if old_engine == 0 {
        return claude_default(trimmed);
    }
    return codex_default(trimmed);
}
"#;
    check(src, None);
    check(&src.replace("return claude_default(trimmed);", "if len(model) == 0 { return true; } return claude_default(trimmed);"), Some("ensures"));
}

#[test]
fn issue_text_contracts_bound_all_three_results() {
    let src = r#"
fn units(byte: u8) -> usize
  ensures 1 <= result && result <= 2
{
  if byte >= 240 { return 2; }
  return 1;
}

fn next(s: str, i: usize) -> usize
  requires i < len(s)
  ensures i < result && result <= len(s) && is_char_boundary(s, i64(result))
{
  let mut end: usize = i + 1;
  while end < usize(len(s)) && !is_char_boundary(s, i64(end))
    invariant i < end && end <= len(s)
    decreases usize(len(s)) - end
  {
    end = end + 1;
  }
  return end;
}

fn whitespace(c: str, byte: u8) -> bool {
  if (9 <= byte && byte <= 13) || byte == 32 { return true; }
  if byte < 128 { return false; }
  if len(c) == 3 && c[0] == 226 && c[1] == 128 && 128 <= c[2] && c[2] <= 138 { return true; }
  return string_eq(c, " ") || string_eq(c, " ") || string_eq(c, " ") || string_eq(c, " ") ||
    string_eq(c, " ") || string_eq(c, " ") || string_eq(c, "　") || string_eq(c, "﻿");
}

fn clip(s: str, max: usize) -> usize
  ensures result <= len(s) && is_char_boundary(s, i64(result))
  ensures max >= 2 && len(s) > 0 ==> result > 0
  ensures max == 0 ==> result == 0
{
  let b: ref [u8] = str_bytes(s);
  let mut left: usize = max;
  let mut i: usize = 0;
  while i < usize(len(b))
    invariant i <= len(b) && is_char_boundary(s, i64(i))
    invariant max >= 2 && i == 0 ==> left == max
    invariant max == 0 ==> i == 0 && left == 0
    decreases usize(len(b)) - i
  {
    let width: usize = units(u8(b[i]));
    if width > left { return i; }
    left = left - width;
    i = next(s, i);
  }
  return i;
}

fn letter(byte: u8) -> bool
  ensures result == ((65 <= byte && byte <= 90) || (97 <= byte && byte <= 122))
{
  return (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122);
}
fn digit(byte: u8) -> bool
  ensures result == (48 <= byte && byte <= 57)
{ return 48 <= byte && byte <= 57; }

fn cloud_id_at(s: str, start: usize) -> bool
  requires start <= len(s)
  ensures len(s) - i64(start) < 8 || 64 < len(s) - i64(start) ==> !result
  ensures 8 <= len(s) - i64(start) && len(s) - i64(start) <= 64 &&
    (forall j in i64(start)..len(s): s[j] == 45) ==> result
{
  let b: ref [u8] = str_bytes(s);
  let n: usize = usize(len(b));
  let size: usize = n - start;
  if size < 8 || size > 64 { return false; }
  let mut i: usize = start;
  while i < n
    invariant n == len(b) && start <= i && i <= n
    decreases n - i
  {
    let byte: u8 = u8(b[i]);
    if !(letter(byte) || digit(byte) || byte == 45) { return false; }
    i = i + 1;
  }
  return true;
}

pub fn cloud_id_ok(s: str) -> bool
  ensures len(s) < 8 || len(s) > 64 ==> !result
  ensures 8 <= len(s) && len(s) <= 64 && (forall j in 0..len(s): s[j] == 45) ==> result
{
  return cloud_id_at(s, 0);
}

fn matches_at(s: str, needle: str, start: usize) -> bool
  requires start <= len(s)
  ensures result ==> start + usize(len(needle)) <= len(s)
{
  let b: ref [u8] = str_bytes(s);
  let n: ref [u8] = str_bytes(needle);
  if usize(len(n)) > usize(len(b)) - start { return false; }
  let mut i: usize = 0;
  while i < usize(len(n))
    invariant i <= len(n)
    decreases usize(len(n)) - i
  {
    if b[start + i] != n[i] { return false; }
    i = i + 1;
  }
  return true;
}

pub fn api_base_ok(s: str) -> bool
  ensures result ==> 42 <= len(s) && len(s) <= 98
{
  let prefix: str = "https://api.atlassian.com/ex/jira/";
  if !matches_at(s, prefix, 0) { return false; }
  return cloud_id_at(s, usize(len(prefix)));
}

pub fn email_ok(s: str) -> bool
  ensures result ==> len(s) >= 3 && (exists j in 1..len(s) - 1: s[j] == 64)
{
  let b: ref [u8] = str_bytes(s);
  let mut left: usize = 320;
  let mut at: bool = false;
  let mut i: usize = 0;
  while i < usize(len(b))
    invariant i <= len(b) && is_char_boundary(s, i64(i))
    invariant at ==> len(s) >= 3 && (exists j in 1..len(s) - 1: s[j] == 64)
    decreases usize(len(b)) - i
  {
    let byte: u8 = u8(b[i]);
    let width: usize = units(byte);
    if width > left { return false; }
    left = left - width;
    let end: usize = next(s, i);
    if whitespace(subview(s, i64(i), i64(end)), byte) { return false; }
    if byte == 64 {
      if at || i == 0 || end == usize(len(b)) { return false; }
      at = true;
    }
    i = end;
  }
  return at;
}

fn trim_start(s: str) -> usize
  ensures result <= len(s) && is_char_boundary(s, i64(result))
{
  let b: ref [u8] = str_bytes(s);
  let mut i: usize = 0;
  while i < usize(len(b))
    invariant i <= len(b) && is_char_boundary(s, i64(i))
    decreases usize(len(b)) - i
  {
    let end: usize = next(s, i);
    if !whitespace(subview(s, i64(i), i64(end)), u8(b[i])) { return i; }
    i = end;
  }
  return i;
}

fn trim_end(s: str) -> usize
  ensures result <= len(s) && is_char_boundary(s, i64(result))
{
  let b: ref [u8] = str_bytes(s);
  let mut end: usize = usize(len(b));
  while end > 0
    invariant end <= len(b) && is_char_boundary(s, i64(end))
    decreases end
  {
    let mut start: usize = end - 1;
    while start > 0 && !is_char_boundary(s, i64(start))
      invariant start < end
      decreases start
    {
      start = start - 1;
    }
    if !whitespace(subview(s, i64(start), i64(end)), u8(b[start])) { return end; }
    end = start;
  }
  return end;
}

fn query_view(s: str) -> ref str from(s)
  ensures len(result) <= len(s)
{
  let rest: ref str = subview(s, i64(trim_start(s)), len(s));
  let trimmed: ref str = subview(rest, 0, i64(trim_end(rest)));
  let clipped: ref str = subview(trimmed, 0, i64(clip(trimmed, 200)));
  return subview(clipped, 0, i64(trim_end(clipped)));
}

pub fn search_query(s: str) -> String ! alloc
  ensures len(result) <= len(s)
{
  return string_from(query_view(s));
}
"#;
    check(src, None);
    check(&src.replace("return at;", "return true;"), Some("ensures"));
}

#[test]
fn append_transports_visible_byte_counts() {
    let src = r#"
pub fn append(take acc: String, s: str, a: i64, b: i64, limit: i64) -> String ! alloc
  requires 0 <= a && a <= b && b <= len(s) && is_char_boundary(s, a) && is_char_boundary(s, b)
  requires len(acc) + b - a <= 1099511627776
  requires (count(k in 0..len(acc): acc[k] < 128 || acc[k] >= 192) + count(k in 0..len(acc): acc[k] >= 240)) + (count(k in a..b: s[k] < 128 || s[k] >= 192) + count(k in a..b: s[k] >= 240)) == limit
  ensures (count(k in 0..len(result): result[k] < 128 || result[k] >= 192) + count(k in 0..len(result): result[k] >= 240)) == limit
{
  return string_push_str(move acc, subview(s, a, b));
}
"#;
    check(src, None);
    check(&src.replace("ensures (count", "ensures 1 + (count"), Some("ensures"));
}

#[test]
fn short_helper_step_counts_each_byte() {
    let src = r#"
fn advance(w: i64) -> i64
  requires 0 < w && w <= 5
  ensures result == w
{ return w; }

pub fn tally(s: str, i: i64, w: i64) -> i64
  requires 0 <= i && 0 < w && w <= 4 && i + w <= len(s)
  requires forall j in i..i + w: s[j] == 65
  requires count(k in 0..i: s[k] == 65) == 0
  ensures count(k in 0..result: s[k] == 65) == w
{ return i + advance(w); }
"#;
    check(src, None);
    check(&src.replace("s[j] == 65", "s[j] == 66"), Some("ensures"));
}

#[test]
fn absolute_index_predicate_does_not_restart_at_append() {
    check(r#"
fn shifted(take a: String) -> String ! alloc
  requires len(a) == 1
  requires count(k in 0..len(a): a[k] == 65 && k == 0) == 1
  ensures count(k in 0..len(result): result[k] == 65 && k == 0) == 2
{
  return string_push_str(move a, "A");
}
"#, Some("ensures"));
}

#[test]
fn text_comparisons_borrow_guarded_contract_slices() {
    let src = r#"
pub fn same(s: str, lo: i64, hi: i64) -> bool
  requires 0 <= lo && lo <= hi && hi <= len(s)
  requires is_char_boundary(s, lo) && is_char_boundary(s, hi)
  requires string_eq(subview(s, lo, hi), "é")
  ensures result && str_cmp("é", subview(s, lo, hi)) == 0
{ return string_eq(subview(s, lo, hi), "é"); }
pub fn full(s: str) -> bool
  ensures forall j in 0..len(s): is_char_boundary(s, j) ==> string_eq(subview(s, j, j), "")
  ensures result == string_eq(subview(s, 0, len(s)), "")
{ return len(s) == 0; }
"#;
    check(src, None);
    check(&src.replace("return len(s) == 0", "return true"), Some("ensures"));
    check(&src.replace("is_char_boundary(s, j) ==> ", ""), Some("contract_domain"));
    check(&src.replace("0, len(s)", "0, len(s) + 1"), Some("contract_domain"));
    let cuts = r#"
pub fn cuts(s: str) -> bool
  requires string_eq(s, "é")
  ensures !is_char_boundary(s, 1) || string_eq(subview(s, 1, 2), "")
  ensures string_eq(subview(s, 0, 2), "é")
{ return true; }
"#;
    check(cuts, None);
    check(&cuts.replace("s, 0, 2", "s, 1, 2"), Some("contract_domain"));
    check(&cuts.replace("s, 0, 2", "s, 0, 1"), Some("contract_domain"));
    check("fn bad(a: [u8]) -> bool ensures string_eq(subview(a, 0, 0), \"\") { return true; }", Some("type_mismatch"));
}

#[test]
fn length_budget_covers_the_next_piece() {
    let src = r#"
pub fn join(items: Vec<String>) -> String ! alloc
  requires sum(k in 0..len(items): len(items[k]) + 1) <= 1099511627776
{
    let mut out: String = string_new();
    let mut i: i64 = 0;
    while i < len(items)
      invariant 0 <= i && i <= len(items)
      invariant len(out) <= sum(k in 0..i: len(items[k]) + 1)
      decreases len(items) - i
    {
        let item: ref str = vec_get::<String>(items, i);
        out = string_push_str(move out, item);
        out = string_push_str(move out, "\n");
        i = i + 1;
    }
    return move out;
}
"#;
    check(src, None);
    // A negative suffix can cancel an earlier item.
    check(r#"
fn signed(items: Vec<String>) -> bool
  requires len(items) == 2 && len(items[0]) == 2 && len(items[1]) == 0
  ensures sum(k in 0..1: len(items[k]) + (-1)) <= sum(k in 0..len(items): len(items[k]) + (-1))
{ return true; }
"#, Some("ensures"));
}

#[test]
fn group_lengths_bound_distinct_insertions() {
    check(r#"
pub struct Group { urls: Vec<String> }
pub fn unique(groups: Vec<Group>) -> i64 ! alloc
  requires sum(k in 0..len(groups): len(groups[k].urls)) <= 1099511627776
  ensures result <= sum(k in 0..len(groups): len(groups[k].urls))
{
    let mut seen: HashSet<ref str> = set_new::<ref str>();
    let mut g: i64 = 0;
    while g < len(groups)
      invariant 0 <= g && g <= len(groups)
      invariant len(seen) <= sum(k in 0..g: len(groups[k].urls))
      decreases len(groups) - g
    {
        let group: ref Group = vec_get::<Group>(groups, g);
        let n: i64 = len(group.urls);
        let mut i: i64 = 0;
        while i < n
          invariant 0 <= i && i <= n
          invariant len(seen) <= sum(k in 0..g: len(groups[k].urls)) + i
          decreases n - i
        {
            let url: ref str = vec_get::<String>(group.urls, i);
            let added: bool = set_insert::<ref str>(inout seen, url);
            i = i + 1;
        }
        g = g + 1;
    }
    return len(seen);
}
"#, None);
}

#[test]
fn nested_group_indices_reuse_each_index_guard() {
    let index = (0..20).fold("k".to_owned(), |i, _| format!("len(groups[{i}].urls)"));
    let src = format!(r#"
pub struct Group {{ urls: Vec<String> }}
pub fn nested(groups: Vec<Group>) -> bool
  requires len(groups) == 1 && len(groups[0].urls) == 0
  ensures forall k in 0..1: {index} >= 0
{{ return true; }}
"#);
    check(&src, None);
    check(&src.replace(&index, "len(groups[k + 1].urls)"), Some("contract_domain"));
}

#[test]
fn nonnegative_half_up_rounding_error_is_asymmetric() {
    let src = r#"
pub fn confidence_round(confidence: f64) -> usize
    requires confidence >= 0.0 && confidence <= 100.0
    ensures f64(i64(result)) - confidence <= 0.5 && confidence - f64(i64(result)) < 0.5
{
    let whole: f64 = f64_floor(confidence);
    return usize(i64(if confidence - whole >= 0.5 { whole + 1.0 } else { whole }));
}
"#;
    check(src, None);
    let tie = src.replace("confidence <= 100.0", "confidence == 0.5");
    check(&tie.replace("whole >= 0.5", "whole > 0.5"), Some("ensures"));
    check(&tie.replace("confidence <= 0.5", "confidence < 0.5"), Some("ensures"));
}

#[test]
fn moved_input_length_is_still_an_entry_fact_in_a_loop() {
    let src = r#"
pub fn append(take initial: String, n: usize) -> String ! alloc
  requires n <= 100 && len(initial) <= 100
  ensures len(result) == len(initial) + n
{
    let mut out: String = move initial;
    let mut i: usize = 0;
    while i < n
      invariant i <= n && len(out) == len(initial) + i
      decreases n - i
    {
        out = string_push_str(move out, "!");
        i = i + 1;
    }
    return move out;
}
"#;
    check(src, None);
    check(&src.replace("return move out", "return move initial"), Some("foreign_move"));
}

#[test]
fn enum_payload_preserves_the_computed_float_bits() {
    let src = r#"
pub enum Verdict { Snap(target: f64), Ease(target: f64) }
pub fn scroll(top: f64, height: f64, client: f64) -> Verdict
  requires f64_is_finite(top) && f64_is_finite(height) && f64_is_finite(client)
  ensures !(height - client - top < 1.0) ==>
    (is_variant(result, Verdict::Ease) &&
     f64_to_bits(variant_field(result, Verdict::Ease, target)) ==
       f64_to_bits(top + f64_max((height - client - top) * 0.18, 1.0)))
{
    let gap: f64 = height - client - top;
    if gap < 1.0 { return Verdict::Snap(height); }
    return Verdict::Ease(top + f64_max(gap * 0.18, 1.0));
}
"#;
    check(src, None);
}

#[test]
fn midpoint_has_a_finite_integer_conversion() {
    check(r#"
pub fn time(from: f64, to: f64, frames: i64, index: i64) -> i64
  requires 0.0 <= from && from < to && to <= 9007199254740991.0
  requires 1 <= frames && frames <= 8 && 0 <= index && index < frames
{
    assert from <= 9007199254740992.0;
    let step: f64 = (to - from) / f64(frames);
    assert 0.0 <= step && step <= 9007199254740992.0;
    assert 0.0 <= f64(index) && f64(index) <= 7.0;
    assert f64(index) + 0.5 <= 8.0;
    assert step * (f64(index) + 0.5) <= 72057594037927936.0;
    let midpoint: f64 = from + step * (f64(index) + 0.5);
    assert 0.0 <= midpoint && midpoint <= 144115188075855872.0;
    let lower: f64 = f64_floor(midpoint);
    assert 0.0 <= lower && lower <= 144115188075855872.0;
    let rounded: f64 = if midpoint - lower >= 0.5 { lower + 1.0 } else { lower };
    assert 0.0 <= rounded && rounded <= 288230376151711744.0;
    return i64(rounded);
}
"#, None);
}

#[test]
fn saved_pin_position_is_the_filtered_prefix_length() {
    check(r#"
pub fn save_pins(agent: [bool], web: [bool], pinned: [bool]) -> Vec<i64> ! alloc
    requires len(agent) == len(web) && len(agent) == len(pinned)
    ensures forall k in 0..len(agent): !agent[k] && web[k] && pinned[k] ==> count(j in 0..k: !agent[j] && web[j] && pinned[j]) < len(result) && result[count(j in 0..k: !agent[j] && web[j] && pinned[j])] == count(j in 0..k: !agent[j] && web[j])
    ensures len(result) == count(k in 0..len(agent): !agent[k] && web[k] && pinned[k])
    ensures forall k in 0..len(result): 0 <= result[k] && result[k] < count(j in 0..len(agent): !agent[j] && web[j])
    ensures forall k in 1..len(result): result[k - 1] < result[k]
{
    let mut out: Vec<i64> = vec_new::<i64>();
    vec_reserve::<i64>(inout out, len(agent));
    let mut kept: i64 = 0;
    let mut i: usize = 0;
    while i < len(agent)
        invariant 0 <= i && i <= len(agent) && 0 <= kept && kept <= i
        invariant kept == count(k in 0..i64(i): !agent[k] && web[k])
        invariant len(out) == count(k in 0..i64(i): !agent[k] && web[k] && pinned[k])
        invariant forall k in 0..len(out): 0 <= out[k] && out[k] < kept
        invariant forall k in 1..len(out): out[k - 1] < out[k]
        invariant forall k in 0..i64(i): !agent[k] && web[k] && pinned[k] ==> count(j in 0..k: !agent[j] && web[j] && pinned[j]) < len(out) && out[count(j in 0..k: !agent[j] && web[j] && pinned[j])] == count(j in 0..k: !agent[j] && web[j])
        decreases len(agent) - i
    {
        if !agent[i] && web[i] {
            if pinned[i] { out = vec_push::<i64>(move out, kept); }
            kept = kept + 1;
        }
        i = i + 1;
    }
    return move out;
}

"#, None);
}
