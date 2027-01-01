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
fn pruv_g6_string_from(text: &str) -> ::std::string::String {
    let pruv_r: ::std::string::String = text.to_string();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_hex_digit__pruv_body(v: i64) -> i64 {
    if (v < 10i64) {
        return (48i64 + v);
    }
    return (87i64 + v);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_8_hex_name__pruv_body(magic: i64) -> ::std::string::String {
    let mut out: ::std::string::String = pruv_g6_string_from("0x");
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 268435456i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 16777216i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 1048576i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 65536i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 4096i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 256i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body(((magic / 16i64) % 16i64))) as u32) });
    out.push(unsafe { ::std::char::from_u32_unchecked((pruv_m_f_1_9_hex_digit__pruv_body((magic % 16i64))) as u32) });
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn fs_type_name__pruv_body(magic: i64) -> ::std::string::String {
    if (magic == 61267i64) {
        return pruv_g6_string_from("ext2/ext3");
    }
    if (magic == 2435016766i64) {
        return pruv_g6_string_from("btrfs");
    }
    if (magic == 1481003842i64) {
        return pruv_g6_string_from("xfs");
    }
    if (magic == 16914836i64) {
        return pruv_g6_string_from("tmpfs");
    }
    if (magic == 2035054128i64) {
        return pruv_g6_string_from("overlayfs");
    }
    if (magic == 26985i64) {
        return pruv_g6_string_from("nfs");
    }
    if (magic == 20859i64) {
        return pruv_g6_string_from("smb");
    }
    if (magic == 4283649346i64) {
        return pruv_g6_string_from("cifs");
    }
    if (magic == 4266872130i64) {
        return pruv_g6_string_from("smb2");
    }
    if (magic == 1702057286i64) {
        return pruv_g6_string_from("fuse");
    }
    if (magic == 801189825i64) {
        return pruv_g6_string_from("zfs");
    }
    if (magic == 4076150800i64) {
        return pruv_g6_string_from("f2fs");
    }
    if (magic == 19780i64) {
        return pruv_g6_string_from("msdos");
    }
    if (magic == 538032816i64) {
        return pruv_g6_string_from("exfat");
    }
    if (magic == 1397118030i64) {
        return pruv_g6_string_from("ntfs");
    }
    if (magic == 16914839i64) {
        return pruv_g6_string_from("v9fs");
    }
    if (magic == 2240043254i64) {
        return pruv_g6_string_from("ramfs");
    }
    if (magic == 1936814952i64) {
        return pruv_g6_string_from("squashfs");
    }
    if (magic == 40864i64) {
        return pruv_g6_string_from("proc");
    }
    if (magic == 1650812274i64) {
        return pruv_g6_string_from("sysfs");
    }
    return pruv_m_f_1_8_hex_name__pruv_body(magic);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn fs_type_name(magic: i64) -> ::std::string::String {
    if !(((0i64 <= magic) && (magic <= 4294967295i64))) { panic!("{}", "pruv: requires violated: crate::fs_type_name: ((0 <= magic) && (magic <= 4294967295))"); }
    fs_type_name__pruv_body(magic)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
