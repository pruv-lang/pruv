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
#[cold]
#[inline(never)]
fn pruv_ud(what: &str) -> ! { panic!("pruv: requires undefined: {}", what) }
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

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_5_is_ws(c: i64) -> bool {
    if (((((9i64 <= c) && (c <= 13i64)) || (c == 32i64)) || (c == 160i64)) || (c == 5760i64)) {
        return true;
    }
    if ((8192i64 <= c) && (c <= 8202i64)) {
        return true;
    }
    return ((((((c == 8232i64) || (c == 8233i64)) || (c == 8239i64)) || (c == 8287i64)) || (c == 12288i64)) || (c == 65279i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_7_last_of__pruv_body(s: &[u16], x: i64, lo: i64, hi: i64) -> i64 {
    let mut j: i64 = hi;
    while (j >= lo) {
        if (((unsafe { *s.get_unchecked((j) as usize) }) as i64) == x) {
            return j;
        }
        j = (j - 1i64);
    }
    return (-1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
fn pruv_m_f_1_12_split_ranges__pruv_body(s: &[u16], max: i64) -> ::std::vec::Vec<i64> {
    let mut out: ::std::vec::Vec<i64> = { let pruv_n: i64 = 0i64; let pruv_v: i64 = 0i64; vec![pruv_v; pruv_n as usize] };
    let mut b: i64 = (s.len() as i64);
    while ((b > 0i64) && pruv_m_f_1_5_is_ws(((unsafe { *s.get_unchecked(((b - 1i64)) as usize) }) as i64))) {
        b = (b - 1i64);
    }
    let mut a: i64 = 0i64;
    while ((a < b) && pruv_m_f_1_5_is_ws(((unsafe { *s.get_unchecked((a) as usize) }) as i64))) {
        a = (a + 1i64);
    }
    let lo: i64 = ((max + 1i64) / 2i64);
    while ((b - a) > max) {
        let mut c: i64 = max;
        let nl: i64 = pruv_m_f_1_7_last_of__pruv_body(s, 10i64, (a + lo), (a + max));
        if (nl >= 0i64) {
            c = (nl - a);
        } else {
            let sp: i64 = pruv_m_f_1_7_last_of__pruv_body(s, 32i64, (a + lo), (a + max));
            if (sp >= 0i64) {
                c = (sp - a);
            }
        }
        if (((c > 1i64) && (55296i64 <= ((unsafe { *s.get_unchecked((((a + c) - 1i64)) as usize) }) as i64))) && (((unsafe { *s.get_unchecked((((a + c) - 1i64)) as usize) }) as i64) <= 56319i64)) {
            c = (c - 1i64);
        }
        let mut e: i64 = (a + c);
        while ((e > a) && pruv_m_f_1_5_is_ws(((unsafe { *s.get_unchecked(((e - 1i64)) as usize) }) as i64))) {
            e = (e - 1i64);
        }
        { if (out.len() as u64) > (1u64 << 40) - 2 { panic!("pruv: arithmetic error: arr_push length exceeds 2^40") } out.extend_from_slice(&[a, e]) };
        let mut n: i64 = (a + c);
        while ((n < b) && pruv_m_f_1_5_is_ws(((unsafe { *s.get_unchecked((n) as usize) }) as i64))) {
            n = (n + 1i64);
        }
        a = n;
    }
    if (a < b) {
        { if (out.len() as u64) > (1u64 << 40) - 2 { panic!("pruv: arithmetic error: arr_push length exceeds 2^40") } out.extend_from_slice(&[a, b]) };
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn chunk_page__pruv_body(page: i64, s: &[u16], max: i64) -> ::std::vec::Vec<i64> {
    let pairs: ::std::vec::Vec<i64> = pruv_m_f_1_12_split_ranges__pruv_body(s, max);
    let k: i64 = ((pairs.len() as i64) / 2i64);
    let mut out: ::std::vec::Vec<i64> = { let pruv_n: i64 = (3i64 * k); let pruv_v: i64 = 0i64; vec![pruv_v; pruv_n as usize] };
    let mut i: i64 = 0i64;
    while (i < k) {
        { let pruv_i: i64 = (3i64 * i); let pruv_x: i64 = page; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((3i64 * i) + 1i64); let pruv_x: i64 = (unsafe { *pairs.get_unchecked(((2i64 * i)) as usize) }); unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((3i64 * i) + 2i64); let pruv_x: i64 = (unsafe { *pairs.get_unchecked((((2i64 * i) + 1i64)) as usize) }); unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        i = (i + 1i64);
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn chunk_page(page: i64, s: &[u16], max: i64) -> ::std::vec::Vec<i64> {
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { if (s as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", s) } unreachable!() }
    if ((s.len() as u64) > (1u64 << 40)) { pruv_len_slow(s.len()) }
    if !(((2i64 <= max) && (max <= 1099511627776i64))) { panic!("{}", "pruv: requires violated: crate::chunk_page: ((2 <= max) && (max <= 1099511627776))"); }
    if !(((s.len() as i128) <= 300000000000i128)) { panic!("{}", "pruv: requires violated: crate::chunk_page: (len(s) <= 300000000000)"); }
    chunk_page__pruv_body(page, s, max)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn chunk_image__pruv_body(s: &[u16], max: i64) -> ::std::vec::Vec<i64> {
    return pruv_m_f_1_12_split_ranges__pruv_body(s, max);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn chunk_image(s: &[u16], max: i64) -> ::std::vec::Vec<i64> {
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { if (s as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", s) } unreachable!() }
    if ((s.len() as u64) > (1u64 << 40)) { pruv_len_slow(s.len()) }
    if !(((2i64 <= max) && (max <= 1099511627776i64))) { panic!("{}", "pruv: requires violated: crate::chunk_image: ((2 <= max) && (max <= 1099511627776))"); }
    if !(((s.len() as i128) <= 500000000000i128)) { panic!("{}", "pruv: requires violated: crate::chunk_image: (len(s) <= 500000000000)"); }
    chunk_image__pruv_body(s, max)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
