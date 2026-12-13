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
fn pruv_g6_string_new() -> ::std::string::String {
    let pruv_r: ::std::string::String = ::std::string::String::new();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_into_str(s: ::std::string::String) -> ::std::string::String {
    s
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn number_ranges__pruv_body(numbers: &[i64]) -> ::std::string::String {
    let mut full: ::std::string::String = pruv_g6_string_new();
    let mut keep: i64 = 0i64;
    let mut i: i64 = 0i64;
    while (i < (numbers.len() as i64)) {
        let mut j: i64 = i;
        while ((((j + 1i64) < (numbers.len() as i64)) && ((unsafe { *numbers.get_unchecked((j) as usize) }) < 9223372036854775807i64)) && ((unsafe { *numbers.get_unchecked(((j + 1i64)) as usize) }) == ((unsafe { *numbers.get_unchecked((j) as usize) }) + 1i64))) {
            j = (j + 1i64);
        }
        if (i > 0i64) {
            full.push_str(", ");
        }
        { let pruv_x: i64 = (unsafe { *numbers.get_unchecked((i) as usize) }); let mut pruv_v: u64 = pruv_x.unsigned_abs(); let mut pruv_b: [u8; 20] = [b'0'; 20]; let mut pruv_k: usize = 20; loop { pruv_k -= 1; pruv_b[pruv_k] = b'0' + (pruv_v % 10) as u8; pruv_v /= 10; if pruv_v == 0 { break; } } if pruv_x < 0 { full.push('-'); } full.push_str(unsafe { ::std::str::from_utf8_unchecked(&pruv_b[pruv_k..]) }); }
        if (j > i) {
            full.push_str("-");
            { let pruv_x: i64 = (unsafe { *numbers.get_unchecked((j) as usize) }); let mut pruv_v: u64 = pruv_x.unsigned_abs(); let mut pruv_b: [u8; 20] = [b'0'; 20]; let mut pruv_k: usize = 20; loop { pruv_k -= 1; pruv_b[pruv_k] = b'0' + (pruv_v % 10) as u8; pruv_v /= 10; if pruv_v == 0 { break; } } if pruv_x < 0 { full.push('-'); } full.push_str(unsafe { ::std::str::from_utf8_unchecked(&pruv_b[pruv_k..]) }); }
        }
        if ((full.len() as i64) <= 397i64) {
            keep = (full.len() as i64);
        }
        if ((full.len() as i64) > 400i64) {
            full.truncate((keep) as usize);
            full.push_str(", \u{2026}");
            return pruv_g6_string_into_str(full);
        }
        i = (j + 1i64);
    }
    return pruv_g6_string_into_str(full);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn number_ranges(numbers: &[i64]) -> ::std::string::String {
    let pruv_big_0 = (numbers.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(numbers: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", numbers) }
    if pruv_big_0 { pruv_len_slow(numbers.len()) }
    number_ranges__pruv_body(numbers)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
