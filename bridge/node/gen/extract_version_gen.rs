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
fn pruv_cidx_u8(a: &[u8], i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a[i as usize] as i128 } else { pruv_ud("array index out of range") } }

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
fn pruv_g6_string_with_capacity(n: i64) -> ::std::string::String {
    if !(n >= 0 && n <= (1i64 << 40)) { pruv_g6_req("string_with_capacity", "0 <= n && n <= 2^40"); }
    let pruv_r: ::std::string::String = ::std::string::String::with_capacity(if n >= 0 && n <= (1i64 << 40) { n as usize } else { pruv_g6_repr("capacity") });
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_into_str(s: ::std::string::String) -> ::std::string::String {
    s
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_hex_digit__pruv_body(n: i64) -> i64 {
    if (n < 10i64) {
        return (48i64 + n);
    }
    return (87i64 + n);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn sha256_hex__pruv_body(s: &str) -> ::std::string::String {
    let hash: ::std::vec::Vec<u8> = <::sha2::Sha256 as ::sha2::Digest>::digest((s).as_bytes()).to_vec();
    let mut out: ::std::string::String = pruv_g6_string_with_capacity(64i64);
    for i in 0i64..32i64 {
        out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body((((unsafe { *hash.get_unchecked((i) as usize) }) as i64) / 16i64))) as u32) });
        out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body((((unsafe { *hash.get_unchecked((i) as usize) }) as i64) % 16i64))) as u32) });
    }
    return pruv_g6_string_into_str(out);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn sha256_hex(s: &str) -> ::std::string::String {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", s) }
    if pruv_big_0 { pruv_len_slow(s.len()) }
    if !(((s.len() as i64) <= 536870912i64)) { panic!("{}", "pruv: requires violated: crate::sha256_hex: (len(s) <= 536870912)"); }
    sha256_hex__pruv_body(s)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn extract_version_of__pruv_body(source: &str, kind: &str, variant: &str) -> ::std::string::String {
    let mut m: ::std::string::String = pruv_g6_string_with_capacity(((((source.len() as i64) + (kind.len() as i64)) + (variant.len() as i64)) + 128i64));
    m.push_str(source);
    m.push_str("\u{a}");
    m.push_str(kind);
    m.push_str("\u{a}");
    m.push_str(variant);
    m.push_str("\u{a}");
    m.push_str("rev2;pdfjs6.3.289;tesseract7.0.0;kor+eng 4.0.0_best_int;mammoth1.13.0;rxl9.3.10;papaparse5.7.0;chunk1500;scan100");
    return sha256_hex__pruv_body(m.as_str());
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn extract_version_of(source: &str, kind: &str, variant: &str) -> ::std::string::String {
    let pruv_big_0 = (source.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (kind.len() as u64) > (1u64 << 40);
    let pruv_big_2 = (variant.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(source: usize, pruv_big_0: bool, kind: usize, pruv_big_1: bool, variant: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", source) } if pruv_big_1 { panic!("pruv: invalid representation: {} (str length)", kind) } panic!("pruv: invalid representation: {} (str length)", variant) }
    if pruv_big_0 | pruv_big_1 | pruv_big_2 { pruv_len_slow(source.len(), pruv_big_0, kind.len(), pruv_big_1, variant.len()) }
    if !(((((source.len() as i64) <= 134217728i64) && ((kind.len() as i64) <= 134217728i64)) && ((variant.len() as i64) <= 134217728i64))) { panic!("{}", "pruv: requires violated: crate::extract_version_of: (((len(source) <= 134217728) && (len(kind) <= 134217728)) && (len(variant) <= 134217728))"); }
    extract_version_of__pruv_body(source, kind, variant)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
