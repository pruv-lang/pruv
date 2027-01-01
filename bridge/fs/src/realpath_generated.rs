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
#[allow(unused_imports)]
use ::path_host::path::Info as pruv_m_t_1_4_Info;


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
fn pruv_m_f_1_8_root_end(win: bool, p: &str) -> i64 {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::root_end\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: i64 = ::path_host::path::root_end(win, p);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_access(path: &str, mode: i64, err: &mut i64) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::access\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::path_host::path::access(path, mode, err);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_lstat(path: &str, err: &mut i64) -> ::std::option::Option<pruv_m_t_1_4_Info> {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::lstat\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::option::Option<pruv_m_t_1_4_Info> = ::path_host::path::lstat(path, err);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_refuse(err: &mut i64) {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::refuse\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: () = ::path_host::path::refuse(err);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_new() -> ::std::string::String {
    let pruv_r: ::std::string::String = ::std::string::String::new();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_8_readlink(path: &str, err: &mut i64) -> ::std::string::String {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::readlink\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::path_host::path::readlink(path, err);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::readlink: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_7_resolve(win: bool, a: &str, b: &str, err: &mut i64) -> ::std::string::String {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::resolve\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::path_host::path::resolve(win, a, b, err);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::resolve: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_from(text: &str) -> ::std::string::String {
    if !((text.len() as u64) <= (1u64 << 40)) { pruv_g6_req("string_from", "len(text) <= 2^40"); }
    let pruv_r: ::std::string::String = text.to_string();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_10_is_windows() -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::is_windows\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::path_host::path::is_windows();
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_start__pruv_body(win: bool, p: &str, err: &mut i64) -> i64 {
    let n: i64 = pruv_m_f_1_8_root_end(win, p);
    if win {
        let root: &str = unsafe { (p).get_unchecked(((0i64) as usize)..((n) as usize)) };
        let found: bool = pruv_m_f_1_6_access(root, 0, err);
    }
    return n;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_13_component_end__pruv_body(p: &str, sep: i64, from: i64) -> i64 {
    return { let pruv_fa = p.as_bytes(); let pruv_b: i64 = sep; let pruv_lo: i64 = from; let pruv_hi: i64 = (p.len() as i64); let pruv_s: &[u8] = unsafe { pruv_fa.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }; if pruv_s.is_empty() { pruv_hi } else { #[cfg(target_arch = "wasm32")] { pruv_s.iter().position(|&b| b == pruv_b as u8).map_or(pruv_hi, |i| pruv_lo + i as i64) } #[cfg(not(target_arch = "wasm32"))] { unsafe extern "C" { fn memchr(s: *const u8, c: i32, n: usize) -> *const u8; } let pruv_q = unsafe { memchr(pruv_s.as_ptr(), (pruv_b as u8) as i32, pruv_s.len()) }; if pruv_q.is_null() { pruv_hi } else { pruv_lo + (pruv_q as usize - pruv_s.as_ptr() as usize) as i64 } } } };
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_7_is_link__pruv_body(p: &str, end: i64, err: &mut i64) -> bool {
    let base: &str = unsafe { (p).get_unchecked(((0i64) as usize)..((end) as usize)) };
    let info: ::std::option::Option<pruv_m_t_1_4_Info> = pruv_m_f_1_5_lstat(base, err);
    if ((*err) != 0i64) {
        return false;
    }
    let Some(entry) = info else {
        pruv_m_f_1_6_refuse(err);
        return false;
    };
    return (entry.kind == 3i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_follow__pruv_body(win: bool, p: &str, pos: i64, end: i64, next: i64, err: &mut i64) -> ::std::string::String {
    let base: &str = unsafe { (p).get_unchecked(((0i64) as usize)..((end) as usize)) };
    let found: bool = pruv_m_f_1_6_access(base, 0, err);
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    let target: ::std::string::String = pruv_m_f_1_8_readlink(base, err);
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    let folder: &str = unsafe { (p).get_unchecked(((0i64) as usize)..((pos) as usize)) };
    let to: ::std::string::String = pruv_m_f_1_7_resolve(win, folder, target.as_str(), err);
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    let rest: &str = unsafe { (p).get_unchecked(((next) as usize)..(((p.len() as i64)) as usize)) };
    return pruv_m_f_1_7_resolve(win, to.as_str(), rest, err);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_4_walk__pruv_body(win: bool, full: &str, links: &mut i64, err: &mut i64) -> ::std::string::String {
    let mut sep: i64 = 47i64;
    if win {
        sep = 92i64;
    }
    let mut p: ::std::string::String = pruv_g6_string_from(full);
    let mut pos: i64 = pruv_m_f_1_5_start__pruv_body(win, p.as_str(), err);
    while (((*err) == 0i64) && (pos < (p.len() as i64))) {
        let end: i64 = pruv_m_f_1_13_component_end__pruv_body(p.as_str(), sep, pos);
        let mut next: i64 = (p.len() as i64);
        if (end < (p.len() as i64)) {
            next = (end + 1i64);
        }
        let link: bool = pruv_m_f_1_7_is_link__pruv_body(p.as_str(), end, err);
        if ((*err) != 0i64) {
            break;
        }
        if (!link) {
            pos = next;
        } else {
            if ((*links) == 1024i64) {
                pruv_m_f_1_6_refuse(err);
                break;
            } else {
                let joined: ::std::string::String = pruv_m_f_1_6_follow__pruv_body(win, p.as_str(), pos, end, next, err);
                if ((*err) != 0i64) {
                    break;
                }
                *links = ((*links) + 1i64);
                p = joined;
                pos = pruv_m_f_1_5_start__pruv_body(win, p.as_str(), err);
            }
        }
    }
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    return p;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn spelled__pruv_body(path: &str) -> (::std::string::String, i64) {
    let mut err: i64 = 0i64;
    if (path).contains(&("\u{0}")[..]) {
        pruv_m_f_1_6_refuse(&mut err);
        return (pruv_g6_string_new(), err);
    }
    let win: bool = pruv_m_f_1_10_is_windows();
    let full: ::std::string::String = pruv_m_f_1_7_resolve(win, path, "", &mut err);
    if (err != 0i64) {
        return (pruv_g6_string_new(), err);
    }
    let mut links: i64 = 0i64;
    let out: ::std::string::String = pruv_m_f_1_4_walk__pruv_body(win, full.as_str(), &mut links, &mut err);
    return (out, err);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn spelled(path: &str) -> (::std::string::String, i64) {
    let pruv_big_0 = (path.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(path: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", path) }
    if pruv_big_0 { pruv_len_slow(path.len()) }
    spelled__pruv_body(path)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
