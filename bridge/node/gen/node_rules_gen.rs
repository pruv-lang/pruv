mod pruv_impl {
#[allow(unused_macros)]
macro_rules! assert { ($($t:tt)*) => { core::assert!($($t)*) } }
#[allow(unused_macros)]
macro_rules! eprintln { ($($t:tt)*) => { std::eprintln!($($t)*) } }
#[allow(unused_macros)]
macro_rules! format_args { ($($t:tt)*) => { core::format_args!($($t)*) } }
#[allow(unused_macros)]
macro_rules! matches { ($($t:tt)*) => { core::matches!($($t)*) } }
#[allow(unused_macros)]
macro_rules! panic { ($($t:tt)*) => { core::panic!($($t)*) } }
#[allow(unused_macros)]
macro_rules! println { ($($t:tt)*) => { std::println!($($t)*) } }
#[allow(unused_macros)]
macro_rules! unreachable { ($($t:tt)*) => { core::unreachable!($($t)*) } }
#[allow(unused_macros)]
macro_rules! vec { ($($t:tt)*) => { std::vec!($($t)*) } }
#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Debug)]
pub struct GroupText { pub first: i64, pub last: i64, pub text: ::std::string::String }


#[allow(dead_code)]
#[inline(always)]
fn pruv_str_boundary(a: &str, i: i64) -> bool { i >= 0 && (i as u64) <= (a.len() as u64) && a.is_char_boundary(i as usize) }

::std::thread_local! { static PRUV_CTX: ::std::cell::Cell<&'static str> = ::std::cell::Cell::new(""); }
#[allow(dead_code)]
struct PruvCtx;
impl ::std::ops::Drop for PruvCtx { fn drop(&mut self) { PRUV_CTX.with(|c| c.set("")); } }
#[allow(dead_code)]
fn pruv_ctx(name: &'static str) -> PruvCtx { PRUV_CTX.with(|c| c.set(name)); PruvCtx }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_ud(what: &str) -> ! {
    let c: &'static str = PRUV_CTX.with(|c| c.get());
    if c.is_empty() { panic!("pruv: requires undefined: {}", what) } else { panic!("pruv: foreign contract undefined: {}: {}", c, what) }
}
#[allow(dead_code)]
#[inline(always)]
fn pruv_cidx(a: &[i64], i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a[i as usize] as i128 } else { pruv_ud("array index out of range") } }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cadd(a: i128, b: i128) -> i128 { a.checked_add(b).unwrap_or_else(|| pruv_ud("i128 overflow in +")) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_csub(a: i128, b: i128) -> i128 { a.checked_sub(b).unwrap_or_else(|| pruv_ud("i128 overflow in -")) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cmul(a: i128, b: i128) -> i128 { a.checked_mul(b).unwrap_or_else(|| pruv_ud("i128 overflow in *")) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cneg(a: i128) -> i128 { a.checked_neg().unwrap_or_else(|| pruv_ud("i128 overflow in unary -")) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cdiv(a: i128, b: i128) -> i128 { if b == 0 { pruv_ud("division by zero in /") } a.checked_div_euclid(b).unwrap_or_else(|| pruv_ud("i128 overflow in /")) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_crem(a: i128, b: i128) -> i128 { if b == 0 { pruv_ud("division by zero in %") } if b == -1 { return 0 } a.checked_rem_euclid(b).unwrap_or_else(|| pruv_ud("i128 overflow in %")) }

#[allow(dead_code)]
#[inline(always)]
fn pruv_cidx_str(a: &str, i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a.as_bytes()[i as usize] as i128 } else { pruv_ud("array index out of range") } }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cboundary(a: &str, i: i128) -> bool { i >= 0 && i <= (a.len() as i128) && a.is_char_boundary(i as usize) }

#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[inline(always)]
fn pruv_to_c__Pruv__tup_4_bool_3_i64_3_i64(v: (bool, i64, i64)) -> (bool, i128, i128) { (v.0, (v.1 as i128), (v.2 as i128)) }

#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_req(name: &str, what: &str) -> ! { panic!("pruv: foreign requires violated: {}: {}", name, what) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_ens(name: &str, what: &str) -> ! { panic!("pruv: foreign ensures violated: {}: {}", name, what) }
#[allow(dead_code)]
#[cold]
#[inline(never)]
fn pruv_g6_repr(what: &str) -> ! { panic!("pruv: invalid representation: {}", what) }
#[allow(dead_code)]
#[inline(always)]
fn pruv_g6_charge(budget: &mut i64, n: usize) { let n: i64 = if n > (i64::MAX as usize) { i64::MAX } else { n as i64 }; *budget = budget.saturating_sub(n); if *budget < 0 { pruv_ud("budget") } }

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_with_capacity(n: i64) -> ::std::string::String {
    if !(n >= 0 && n <= (1i64 << 40)) { pruv_g6_req("string_with_capacity", "0 <= n && n <= 2^40"); }
    let pruv_r: ::std::string::String = ::std::string::String::with_capacity(if n >= 0 && n <= (1i64 << 40) { n as usize } else { pruv_g6_repr("capacity") });
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_from(text: &str) -> ::std::string::String {
    let pruv_r: ::std::string::String = text.to_string();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_bounds(x: i64, lo: i64, hi: i64) -> (bool, i64, i64) {
    return (((lo <= x) && (x <= hi)), lo, hi);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn terminal_state(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 11i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn short_text(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 4096i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn column_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 0i64, 1000000000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn column(x: i64) -> bool {
    let domain: (bool, i64, i64) = column_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn clip_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 1000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn input_size_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 0i64, 1000000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn input_size(x: i64) -> bool {
    let domain: (bool, i64, i64) = input_size_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn buffer_size_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 0i64, 1099511627776i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn buffer_size(x: i64) -> bool {
    let domain: (bool, i64, i64) = buffer_size_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn positive_limit_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 1099511627776i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn positive_limit(x: i64) -> bool {
    let domain: (bool, i64, i64) = positive_limit_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn png_kind_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 3i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn pixel_limit_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 68719476736i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn split_limit(x: i64) -> bool {
    return ((2i64 <= x) && (x <= 1099511627776i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn split_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 500000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn image_side_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 65535i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn orientation_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 8i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn decimal(x: i64) -> bool {
    return (((-1000000000000000i64) <= x) && (x <= 1000000000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn entry_count(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 10000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn small_count(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 1000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn safe_integer_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, (-9007199254740991i64), 9007199254740991i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn safe_integer(x: i64) -> bool {
    let domain: (bool, i64, i64) = safe_integer_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn vocabulary(x: i64) -> bool {
    return ((1i64 <= x) && (x <= 10000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn flag(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 1i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn timestamp(x: i64) -> bool {
    return (((-8640000000000000i64) <= x) && (x <= 8640000000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn hash_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 536870912i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn version_part(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 134217728i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn page_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 300000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn text_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 100000000000i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn tile_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 0i64, 3i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn tile_width_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 768i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn tile_height_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 432i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn coordinate_bounds(x: i64) -> (bool, i64, i64) {
    return pruv_m_f_1_6_bounds(x, 1i64, 1000000000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn coordinate(x: i64) -> bool {
    let domain: (bool, i64, i64) = coordinate_bounds(x);
    return domain.0;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn record_size(x: i64) -> bool {
    return ((0i64 <= x) && (x <= 274877906944i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn paired(a: i64, b: i64) -> bool {
    return (a == b);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn can_free(size: i64, free: i64) -> bool {
    return ((free == 0i64) || (free == size));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn token_id(id: i64, vocab: i64) -> bool {
    return ((0i64 <= id) && (id < vocab));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn initial_entries(has: i64, n: i64) -> bool {
    return ((has != 0i64) || (n == 0i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn group_number(n: i64, negative: bool) -> bool {
    return (decimal(n) && (!(negative && (n == 0i64))));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn rgba__pruv_body(n: i64, w: i64, h: i64) -> bool {
    return (n == ((4i64 * w) * h));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn rgba(n: i64, w: i64, h: i64) -> bool {
    if !(((((1i64 <= w) && (w <= 65535i64)) && (1i64 <= h)) && (h <= 65535i64))) { panic!("{}", "pruv: requires violated: crate::rgba: ((((1 <= w) && (w <= 65535)) && (1 <= h)) && (h <= 65535))"); }
    rgba__pruv_body(n, w, h)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn png_area__pruv_body(w: i64, h: i64) -> bool {
    return (w <= (1099511627776i64 / h));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn png_area(w: i64, h: i64) -> bool {
    if !(((((1i64 <= w) && (w <= 1099511627776i64)) && (1i64 <= h)) && (h <= 1099511627776i64))) { panic!("{}", "pruv: requires violated: crate::png_area: ((((1 <= w) && (w <= 1099511627776)) && (1 <= h)) && (h <= 1099511627776))"); }
    png_area__pruv_body(w, h)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn unit_count__pruv_body(s: &str) -> usize {
    return (s).encode_utf16().count();
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn unit_count(s: &str) -> usize {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", s) }
    if pruv_big_0 { pruv_len_slow(s.len()) }
    unit_count__pruv_body(s)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_4_pack__pruv_body(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64], sep: &str, limit: i64) -> ::std::option::Option<::std::string::String> {
    let mut total: i64 = 0i64;
    for i in 0i64..(texts.len() as i64) {
        if (i > 0i64) {
            total = (total + (sep.len() as i64));
        }
        total = (total + ((match (unsafe { (texts).get_unchecked((i) as usize) }.as_str()) { pruv_e => { if (pruv_e.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (str length)", pruv_e.len()); } pruv_e } }).len() as i64));
        if (total > limit) {
            return None::<::std::string::String>;
        }
        { let pruv_i: i64 = i; let pruv_x: i64 = total; unsafe { *ends.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
    }
    let mut s: ::std::string::String = pruv_g6_string_with_capacity(total);
    for j in 0i64..(texts.len() as i64) {
        if (j > 0i64) {
            s.push_str(sep);
        }
        if (((s.len() as i64) + ((match (unsafe { (texts).get_unchecked((j) as usize) }.as_str()) { pruv_e => { if (pruv_e.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (str length)", pruv_e.len()); } pruv_e } }).len() as i64)) > total) {
            return None::<::std::string::String>;
        }
        s.push_str((match (unsafe { (texts).get_unchecked((j) as usize) }.as_str()) { pruv_e => { if (pruv_e.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (str length)", pruv_e.len()); } pruv_e } }));
    }
    return Some::<::std::string::String>(s);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn group_input__pruv_body(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    return pruv_m_f_1_4_pack__pruv_body(texts, &mut *ends, "\u{a}", 250000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn group_input(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    let pruv_big_0 = (ends.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(ends: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", ends) }
    if pruv_big_0 { pruv_len_slow(ends.len()) }
    if ends.len() != texts.len() {
        if (texts.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", texts.len()); }
        panic!("{}", "pruv: requires violated: crate::group_input: (len(ends) == len(texts))");
    }
    group_input__pruv_body(texts, &mut *ends)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn row_input__pruv_body(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    return pruv_m_f_1_4_pack__pruv_body(texts, &mut *ends, "\u{a}", 180000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn row_input(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    let pruv_big_0 = (ends.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(ends: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", ends) }
    if pruv_big_0 { pruv_len_slow(ends.len()) }
    if ends.len() != texts.len() {
        if (texts.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", texts.len()); }
        panic!("{}", "pruv: requires violated: crate::row_input: (len(ends) == len(texts))");
    }
    row_input__pruv_body(texts, &mut *ends)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn range_input__pruv_body(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    return pruv_m_f_1_4_pack__pruv_body(texts, &mut *ends, "", 1000000000000i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn range_input(texts: &::std::vec::Vec<::std::string::String>, ends: &mut [i64]) -> ::std::option::Option<::std::string::String> {
    let pruv_big_0 = (ends.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(ends: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", ends) }
    if pruv_big_0 { pruv_len_slow(ends.len()) }
    if ends.len() != texts.len() {
        if (texts.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", texts.len()); }
        panic!("{}", "pruv: requires violated: crate::range_input: (len(ends) == len(texts))");
    }
    range_input__pruv_body(texts, &mut *ends)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn render_groups__pruv_body(s: &str, plan: &[i64]) -> ::std::option::Option<::std::vec::Vec<GroupText>> {
    if (((plan.len() as i64) % 4i64) != 0i64) {
        return None::<::std::vec::Vec<GroupText>>;
    }
    let mut out: ::std::vec::Vec<GroupText> = ::std::vec::Vec::<GroupText>::with_capacity((((plan.len() as i64) / 4i64) as usize));
    for i in 0i64..((plan.len() as i64) / 4i64) {
        let k: i64 = (i * 4i64);
        let a: i64 = (unsafe { *plan.get_unchecked(((k + 2i64)) as usize) });
        let b: i64 = (unsafe { *plan.get_unchecked(((k + 3i64)) as usize) });
        if (((((a < 0i64) || (b < a)) || (b > (s.len() as i64))) || (!pruv_str_boundary(s, a))) || (!pruv_str_boundary(s, b))) {
            return None::<::std::vec::Vec<GroupText>>;
        }
        out.push((GroupText { first: (unsafe { *plan.get_unchecked((k) as usize) }), last: (unsafe { *plan.get_unchecked(((k + 1i64)) as usize) }), text: pruv_g6_string_from(unsafe { (s).get_unchecked(((a) as usize)..((b) as usize)) }) }));
    }
    return Some::<::std::vec::Vec<GroupText>>(out);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn render_groups(s: &str, plan: &[i64]) -> ::std::option::Option<::std::vec::Vec<GroupText>> {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (plan.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize, pruv_big_0: bool, plan: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", s) } panic!("pruv: invalid representation: {} (array length)", plan) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(s.len(), pruv_big_0, plan.len()) }
    render_groups__pruv_body(s, plan)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
