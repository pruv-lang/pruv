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
#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_6_u16_at__pruv_body(d: &[u8], i: i64) -> i64 {
    return (((unsafe { *d.get_unchecked((i) as usize) }) as i64) + (((unsafe { *d.get_unchecked(((i + 1i64)) as usize) }) as i64) * 256i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_6_letter(c: i64) -> bool {
    return (((65i64 <= c) && (c <= 90i64)) || ((97i64 <= c) && (c <= 122i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_14_drive_junction(d: &[u8]) -> bool {
    if ((d.len() as i64) < 16i64) {
        return false;
    }
    let off: i64 = (16i64 + pruv_m_f_1_6_u16_at__pruv_body(d, 8i64));
    let size: i64 = (pruv_m_f_1_6_u16_at__pruv_body(d, 10i64) / 2i64);
    if ((size < 6i64) || ((off + (2i64 * size)) > (d.len() as i64))) {
        return false;
    }
    if ((((pruv_m_f_1_6_u16_at__pruv_body(d, off) != 92i64) || (pruv_m_f_1_6_u16_at__pruv_body(d, (off + 2i64)) != 63i64)) || (pruv_m_f_1_6_u16_at__pruv_body(d, (off + 4i64)) != 63i64)) || (pruv_m_f_1_6_u16_at__pruv_body(d, (off + 6i64)) != 92i64)) {
        return false;
    }
    if ((!pruv_m_f_1_6_letter(pruv_m_f_1_6_u16_at__pruv_body(d, (off + 8i64)))) || (pruv_m_f_1_6_u16_at__pruv_body(d, (off + 10i64)) != 58i64)) {
        return false;
    }
    return ((size == 6i64) || (pruv_m_f_1_6_u16_at__pruv_body(d, (off + 12i64)) == 92i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
fn pruv_m_f_1_8_wide_end__pruv_body(d: &[u8], i: i64) -> i64 {
    let mut j: i64 = i;
    while (j < ((d.len() as i64) - 1i64)) {
        if (pruv_m_f_1_6_u16_at__pruv_body(d, j) == 0i64) {
            return j;
        }
        j = (j + 2i64);
    }
    return (-1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_10_app_target(d: &[u8]) -> bool {
    if ((d.len() as i64) < 12i64) {
        return false;
    }
    if ((pruv_m_f_1_6_u16_at__pruv_body(d, 8i64) + (pruv_m_f_1_6_u16_at__pruv_body(d, 10i64) * 65536i64)) < 3i64) {
        return false;
    }
    let first: i64 = pruv_m_f_1_8_wide_end__pruv_body(d, 12i64);
    if (first <= 12i64) {
        return false;
    }
    let second: i64 = pruv_m_f_1_8_wide_end__pruv_body(d, (first + 2i64));
    if (second <= (first + 2i64)) {
        return false;
    }
    let t: i64 = (second + 2i64);
    if ((t + 5i64) >= (d.len() as i64)) {
        return false;
    }
    return ((pruv_m_f_1_6_letter(pruv_m_f_1_6_u16_at__pruv_body(d, t)) && (pruv_m_f_1_6_u16_at__pruv_body(d, (t + 2i64)) == 58i64)) && (pruv_m_f_1_6_u16_at__pruv_body(d, (t + 4i64)) == 92i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn entry_kind__pruv_body(attributes: i64, tag: i64, data: &[u8]) -> i64 {
    if ((attributes & 1024i64) != 0i64) {
        if (tag == (-1i64)) {
            return 3i64;
        }
        if (tag == 2684354572i64) {
            return 3i64;
        }
        if ((tag == 2684354563i64) && pruv_m_f_1_14_drive_junction(data)) {
            return 3i64;
        }
        if ((tag == 2147483675i64) && pruv_m_f_1_10_app_target(data)) {
            return 3i64;
        }
    }
    if ((attributes & 16i64) != 0i64) {
        return 2i64;
    }
    return 1i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn entry_kind(attributes: i64, tag: i64, data: &[u8]) -> i64 {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    entry_kind__pruv_body(attributes, tag, data)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
