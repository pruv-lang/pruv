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
fn pruv_m_f_1_10_utf8_lossy(data: &[u8], from: i64) -> ::std::string::String {
    let pruv_g = pruv_ctx("crate::utf8_lossy");
    let mut pruv_budget: i64 = 1_073_741_824;
    if !(((0i128 <= (from as i128)) && ((from as i128) <= (data.len() as i128)))) { pruv_g6_req("crate::utf8_lossy", "((0 <= from) && (from <= len(data)))"); }
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::utf8_lossy\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::pruv_decode::utf8_lossy(data, from);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::utf8_lossy: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_utf16(data: &[u8], from: i64, big: bool) -> ::std::string::String {
    let pruv_g = pruv_ctx("crate::utf16");
    let mut pruv_budget: i64 = 1_073_741_824;
    if !(((0i128 <= (from as i128)) && ((from as i128) <= (data.len() as i128)))) { pruv_g6_req("crate::utf16", "((0 <= from) && (from <= len(data)))"); }
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::utf16\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::pruv_decode::utf16(data, from, big);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::utf16: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_str_into_string(s: ::std::string::String) -> ::std::string::String {
    if !((s.len() as u64) <= (1u64 << 40)) { pruv_g6_req("str_into_string", "len(v) <= 2^40"); }
    s
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_euc_kr(data: &[u8]) -> ::std::string::String {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::euc_kr\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::pruv_decode::euc_kr(data);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::euc_kr: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_8_bom_kind__pruv_body(data: &[u8]) -> i64 {
    if (((((data.len() as i64) >= 3i64) && ((unsafe { *data.get_unchecked((0i64) as usize) }) == 239u8)) && ((unsafe { *data.get_unchecked((1i64) as usize) }) == 187u8)) && ((unsafe { *data.get_unchecked((2i64) as usize) }) == 191u8)) {
        return 0i64;
    }
    if ((((data.len() as i64) >= 2i64) && ((unsafe { *data.get_unchecked((0i64) as usize) }) == 255u8)) && ((unsafe { *data.get_unchecked((1i64) as usize) }) == 254u8)) {
        return 1i64;
    }
    if ((((data.len() as i64) >= 2i64) && ((unsafe { *data.get_unchecked((0i64) as usize) }) == 254u8)) && ((unsafe { *data.get_unchecked((1i64) as usize) }) == 255u8)) {
        return 2i64;
    }
    return 3i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn decode_tagged__pruv_body(data: &[u8]) -> (i64, ::std::string::String) {
    let k: i64 = pruv_m_f_1_8_bom_kind__pruv_body(data);
    if (k == 0i64) {
        let s: ::std::string::String = pruv_m_f_1_10_utf8_lossy(data, 3i64);
        return (k, s);
    }
    if ((k == 1i64) || (k == 2i64)) {
        let s: ::std::string::String = pruv_m_f_1_5_utf16(data, 2i64, (k == 2i64));
        return (k, s);
    }
    if ::core::str::from_utf8(data).is_ok() {
        let text: ::std::string::String = { let pruv_b: &[u8] = data; unsafe { ::std::string::String::from_utf8_unchecked(pruv_b.to_vec()) } };
        return (k, pruv_g6_str_into_string(text));
    }
    let s: ::std::string::String = pruv_m_f_1_6_euc_kr(data);
    return (4i64, s);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn decode_tagged(data: &[u8]) -> (i64, ::std::string::String) {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    if !(((data.len() as i64) <= 1000000000000i64)) { panic!("{}", "pruv: requires violated: crate::decode_tagged: (len(data) <= 1000000000000)"); }
    decode_tagged__pruv_body(data)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn decode_kind__pruv_body(data: &[u8]) -> i64 {
    let k: i64 = pruv_m_f_1_8_bom_kind__pruv_body(data);
    if ((k == 3i64) && (!::core::str::from_utf8(data).is_ok())) {
        return 4i64;
    }
    return k;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn decode_kind(data: &[u8]) -> i64 {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    if !(((data.len() as i64) <= 1000000000000i64)) { panic!("{}", "pruv: requires violated: crate::decode_kind: (len(data) <= 1000000000000)"); }
    decode_kind__pruv_body(data)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn decode_text__pruv_body(data: &[u8]) -> ::std::string::String {
    let mut pair: (i64, ::std::string::String) = decode_tagged__pruv_body(data);
    return pair.1;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn decode_text(data: &[u8]) -> ::std::string::String {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    if !(((data.len() as i64) <= 1000000000000i64)) { panic!("{}", "pruv: requires violated: crate::decode_text: (len(data) <= 1000000000000)"); }
    decode_text__pruv_body(data)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn looks_binary__pruv_body(data: &[u8]) -> bool {
    let mut i: i64 = 0i64;
    while ((i < (data.len() as i64)) && (i < 8192i64)) {
        if ((unsafe { *data.get_unchecked((i) as usize) }) == 0u8) {
            return true;
        }
        i = (i + 1i64);
    }
    return false;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn looks_binary(data: &[u8]) -> bool {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    if !(((data.len() as i64) <= 1000000000000i64)) { panic!("{}", "pruv: requires violated: crate::looks_binary: (len(data) <= 1000000000000)"); }
    looks_binary__pruv_body(data)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
