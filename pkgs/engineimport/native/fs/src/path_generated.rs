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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct pruv_m_t_1_5_Share { server: i64, start: i64, end: i64 }

#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct pruv_m_t_1_4_Span { lo: i64, hi: i64 }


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
#[derive(Clone, Copy, PartialEq, Eq)]
struct pruv_contract__pruv_m_t_1_5_Share { server: i128, start: i128, end: i128 }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[inline(always)]
fn pruv_to_c__pruv_m_t_1_5_Share(v: pruv_m_t_1_5_Share) -> pruv_contract__pruv_m_t_1_5_Share { pruv_contract__pruv_m_t_1_5_Share { server: (v.server as i128), start: (v.start as i128), end: (v.end as i128) } }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct pruv_contract__pruv_m_t_1_4_Span { lo: i128, hi: i128 }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[inline(always)]
fn pruv_to_c__pruv_m_t_1_4_Span(v: pruv_m_t_1_4_Span) -> pruv_contract__pruv_m_t_1_4_Span { pruv_contract__pruv_m_t_1_4_Span { lo: (v.lo as i128), hi: (v.hi as i128) } }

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
fn pruv_m_f_1_12_host_windows() -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::host_windows\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::path_host::path::windows();
    ::std::mem::forget(pruv_fg);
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
fn pruv_g6_string_push_str(mut s: ::std::string::String, text: &str) -> ::std::string::String {
    if !((s.len() as u64) + (text.len() as u64) <= (1u64 << 40)) { pruv_g6_req("string_push_str", "len(s) + len(text) <= 2^40"); }
    s.push_str(text);
    s
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_uppercase(p: &str, i: i64, original: &mut i64, multiple: &mut bool) -> i64 {
    let pruv_g = pruv_ctx("crate::uppercase");
    let mut pruv_budget: i64 = 1_073_741_824;
    if !((((0i128 <= (i as i128)) && ((i as i128) < (p.len() as i128))) && pruv_cboundary(&(p), (i as i128)))) { pruv_g6_req("crate::uppercase", "(((0 <= i) && (i < len(p))) && is_char_boundary(p, i))"); }
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::uppercase\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: i64 = ::path_host::path::uppercase(p, i, original, multiple);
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
fn pruv_g6_vec_new__n8_1_4_Span_0() -> ::std::vec::Vec<pruv_m_t_1_4_Span> {
    let pruv_r: ::std::vec::Vec<pruv_m_t_1_4_Span> = ::std::vec::Vec::<pruv_m_t_1_4_Span>::new();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_vec_get__n8_1_4_Span_0(v: &::std::vec::Vec<pruv_m_t_1_4_Span>, i: i64) -> pruv_m_t_1_4_Span {
    if !(i >= 0 && (i as u64) < (v.len() as u64)) { pruv_g6_req("vec_get", "0 <= i && i < len(v)"); }
    let pruv_k: usize = if i >= 0 && (i as u64) < (v.len() as u64) { i as usize } else { pruv_g6_repr("index") };
    let pruv_r: pruv_m_t_1_4_Span = v[pruv_k];
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_vec_push__n8_1_4_Span_0(mut v: ::std::vec::Vec<pruv_m_t_1_4_Span>, x: pruv_m_t_1_4_Span) -> ::std::vec::Vec<pruv_m_t_1_4_Span> {
    if !((v.len() as u64) < (1u64 << 40)) { pruv_g6_req("vec_push", "len(v) < 2^40"); }
    v.push(x);
    v
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_g6_string_with_capacity(n: i64) -> ::std::string::String {
    if !(n >= 0 && n <= (1i64 << 40)) { pruv_g6_req("string_with_capacity", "0 <= n && n <= 2^40"); }
    let pruv_r: ::std::string::String = ::std::string::String::with_capacity(if n >= 0 && n <= (1i64 << 40) { n as usize } else { pruv_g6_repr("capacity") });
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_8_host_cwd(err: &mut i64) -> ::std::string::String {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::host_cwd\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::path_host::path::current(err);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::host_cwd: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_13_host_absolute(p: &str, err: &mut i64) -> ::std::string::String {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::host_absolute\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: ::std::string::String = ::path_host::path::absolute(p, err);
    ::std::mem::forget(pruv_fg);
    if (result.len() as u128) > (1u128 << 40) { pruv_g6_repr("crate::host_absolute: result length"); }
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_11_same_device(a: &str, b: &str) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::same_device\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::std::primitive::str::eq_ignore_ascii_case(a, b);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_10_has_parent(p: &str) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::has_parent\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::path_host::path::has_parent(p);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn is_windows() -> bool {
    return pruv_m_f_1_12_host_windows();
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn separator(win: bool) -> ::std::string::String {
    if win {
        return pruv_g6_string_from("\u{5c}");
    }
    return pruv_g6_string_from("/");
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_8_push_sep__pruv_body(s: ::std::string::String, win: bool) -> ::std::string::String {
    if win {
        return pruv_g6_string_push_str(s, "\u{5c}");
    }
    return pruv_g6_string_push_str(s, "/");
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_is_sep(windows: bool, b: i64) -> bool {
    return ((b == 47i64) || (windows && (b == 92i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_7_seg_end__pruv_body(p: &str, windows: bool, i: i64) -> i64 {
    let mut j: i64 = i;
    while ((j < (p.len() as i64)) && (!pruv_m_f_1_6_is_sep(windows, ((unsafe { *p.as_bytes().get_unchecked((j) as usize) }) as i64)))) {
        j = (j + 1i64);
    }
    return j;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_is_dotdot__pruv_body(p: &str, a: i64, b: i64) -> bool {
    return ((((b - a) == 2i64) && (((unsafe { *p.as_bytes().get_unchecked((a) as usize) }) as i64) == 46i64)) && (((unsafe { *p.as_bytes().get_unchecked(((a + 1i64)) as usize) }) as i64) == 46i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_is_letter(b: i64) -> bool {
    return (((b >= 65i64) && (b <= 90i64)) || ((b >= 97i64) && (b <= 122i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_2_up(b: i64) -> i64 {
    if ((b >= 97i64) && (b <= 122i64)) {
        return (b - 32i64);
    }
    return b;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_13_reserved_span__pruv_body(p: &str, a: i64, b: i64) -> bool {
    let n: i64 = (b - a);
    if ((n < 3i64) || (n > 5i64)) {
        return false;
    }
    let x: i64 = pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked((a) as usize) }) as i64));
    let y: i64 = pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked(((a + 1i64)) as usize) }) as i64));
    let z: i64 = pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked(((a + 2i64)) as usize) }) as i64));
    if (n == 3i64) {
        return ((((((x == 67i64) && (y == 79i64)) && (z == 78i64)) || (((x == 80i64) && (y == 82i64)) && (z == 78i64))) || (((x == 65i64) && (y == 85i64)) && (z == 88i64))) || (((x == 78i64) && (y == 85i64)) && (z == 76i64)));
    }
    if (!((((x == 67i64) && (y == 79i64)) && (z == 77i64)) || (((x == 76i64) && (y == 80i64)) && (z == 84i64)))) {
        return false;
    }
    if (n == 4i64) {
        return ((((unsafe { *p.as_bytes().get_unchecked(((a + 3i64)) as usize) }) as i64) >= 49i64) && (((unsafe { *p.as_bytes().get_unchecked(((a + 3i64)) as usize) }) as i64) <= 57i64));
    }
    return ((((unsafe { *p.as_bytes().get_unchecked(((a + 3i64)) as usize) }) as i64) == 194i64) && (((((unsafe { *p.as_bytes().get_unchecked(((a + 4i64)) as usize) }) as i64) == 185i64) || (((unsafe { *p.as_bytes().get_unchecked(((a + 4i64)) as usize) }) as i64) == 178i64)) || (((unsafe { *p.as_bytes().get_unchecked(((a + 4i64)) as usize) }) as i64) == 179i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_13_reserved_last(p: &str) -> bool {
    if ((p.len() as i64) == 0i64) {
        return false;
    }
    let mut k: i64 = ((p.len() as i64) - 1i64);
    while (((k > 0i64) && (((unsafe { *p.as_bytes().get_unchecked((k) as usize) }) as i64) >= 128i64)) && (((unsafe { *p.as_bytes().get_unchecked((k) as usize) }) as i64) < 192i64)) {
        k = (k - 1i64);
    }
    if (((unsafe { *p.as_bytes().get_unchecked((k) as usize) }) as i64) >= 240i64) {
        return false;
    }
    return pruv_m_f_1_13_reserved_span__pruv_body(p, 0i64, k);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_drive(p: &str) -> bool {
    return ((((p.len() as i64) >= 2i64) && pruv_m_f_1_9_is_letter(((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64))) && (((unsafe { *p.as_bytes().get_unchecked((1i64) as usize) }) as i64) == 58i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn is_absolute__pruv_body(win: bool, p: &str) -> bool {
    return ((((p.len() as i64) > 0i64) && pruv_m_f_1_6_is_sep(win, ((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64))) || (((win && ((p.len() as i64) > 2i64)) && pruv_m_f_1_5_drive(p)) && pruv_m_f_1_6_is_sep(true, ((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64))));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn is_absolute(win: bool, p: &str) -> bool {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    is_absolute__pruv_body(win, p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_4_skip__pruv_body(p: &str, i: i64) -> i64 {
    let mut j: i64 = i;
    while ((j < (p.len() as i64)) && pruv_m_f_1_6_is_sep(true, ((unsafe { *p.as_bytes().get_unchecked((j) as usize) }) as i64))) {
        j = (j + 1i64);
    }
    return j;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_3_unc(p: &str) -> pruv_m_t_1_5_Share {
    if ((((p.len() as i64) >= 2i64) && pruv_m_f_1_6_is_sep(true, ((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64))) && pruv_m_f_1_6_is_sep(true, ((unsafe { *p.as_bytes().get_unchecked((1i64) as usize) }) as i64))) {
        let a: i64 = pruv_m_f_1_7_seg_end__pruv_body(p, true, 2i64);
        if ((a > 2i64) && (a < (p.len() as i64))) {
            let b: i64 = pruv_m_f_1_4_skip__pruv_body(p, (a + 1i64));
            let e: i64 = pruv_m_f_1_7_seg_end__pruv_body(p, true, b);
            if (e > b) {
                return (pruv_m_t_1_5_Share { server: a, start: b, end: e });
            }
        }
    }
    return (pruv_m_t_1_5_Share { server: 0i64, start: 0i64, end: 0i64 });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_8_root_len(win: bool, p: &str) -> i64 {
    if win {
        let u: pruv_m_t_1_5_Share = pruv_m_f_1_3_unc(p);
        if (u.end > 0i64) {
            if (u.end < (p.len() as i64)) {
                return (u.end + 1i64);
            }
            return u.end;
        }
        if pruv_m_f_1_5_drive(p) {
            if (((p.len() as i64) > 2i64) && pruv_m_f_1_6_is_sep(true, ((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64))) {
                return 3i64;
            }
            return 2i64;
        }
    }
    if (((p.len() as i64) > 0i64) && pruv_m_f_1_6_is_sep(win, ((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64))) {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn root_end__pruv_body(win: bool, p: &str) -> i64 {
    return pruv_m_f_1_8_root_len(win, p);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn root_end(win: bool, p: &str) -> i64 {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    root_end__pruv_body(win, p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_8_trim_end__pruv_body(win: bool, p: &str, root: i64) -> i64 {
    let mut i: i64 = (p.len() as i64);
    while ((i > root) && pruv_m_f_1_6_is_sep(win, ((unsafe { *p.as_bytes().get_unchecked(((i - 1i64)) as usize) }) as i64))) {
        i = (i - 1i64);
    }
    return i;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_10_last_start__pruv_body(win: bool, p: &str, root: i64, end: i64) -> i64 {
    let mut i: i64 = end;
    while ((i > root) && (!pruv_m_f_1_6_is_sep(win, ((unsafe { *p.as_bytes().get_unchecked(((i - 1i64)) as usize) }) as i64)))) {
        i = (i - 1i64);
    }
    return i;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn dirname__pruv_body(win: bool, p: &str) -> ::std::string::String {
    let root: i64 = pruv_m_f_1_8_root_len(win, p);
    let i: i64 = pruv_m_f_1_10_last_start__pruv_body(win, p, root, pruv_m_f_1_8_trim_end__pruv_body(win, p, root));
    if (i > root) {
        if (((!win) && (root == 1i64)) && (i == 2i64)) {
            return pruv_g6_string_from("//");
        }
        return pruv_g6_string_from(unsafe { (p).get_unchecked(((0i64) as usize)..(((i - 1i64)) as usize)) });
    }
    if (root > 0i64) {
        return pruv_g6_string_from(unsafe { (p).get_unchecked(((0i64) as usize)..((root) as usize)) });
    }
    return pruv_g6_string_from(".");
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn dirname(win: bool, p: &str) -> ::std::string::String {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    dirname__pruv_body(win, p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn basename__pruv_body(win: bool, p: &str) -> ::std::string::String {
    let mut start: i64 = 0i64;
    if (win && pruv_m_f_1_5_drive(p)) {
        start = 2i64;
    }
    let end: i64 = pruv_m_f_1_8_trim_end__pruv_body(win, p, start);
    let i: i64 = pruv_m_f_1_10_last_start__pruv_body(win, p, start, end);
    return pruv_g6_string_from(unsafe { (p).get_unchecked(((i) as usize)..((end) as usize)) });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn basename(win: bool, p: &str) -> ::std::string::String {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    basename__pruv_body(win, p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_4_fold__pruv_body(p: &str, i: i64) -> i64 {
    if (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 47i64) {
        return 92i64;
    }
    if (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) < 128i64) {
        return pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64));
    }
    let mut original: i64 = 0i64;
    let mut multiple: bool = false;
    let first: i64 = pruv_m_f_1_9_uppercase(p, i, &mut original, &mut multiple);
    if multiple {
        return original;
    }
    return first;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_11_next_scalar__pruv_body(p: &str, i: i64) -> i64 {
    let mut j: i64 = (i + 1i64);
    while ((j < (p.len() as i64)) && (!pruv_str_boundary(p, j))) {
        j = (j + 1i64);
    }
    return j;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn under_home__pruv_body(win: bool, home: &str, real: &str) -> bool {
    if ((home.len() as i64) == 0i64) {
        return false;
    }
    if (!win) {
        return ((real).starts_with(&(home)[..]) && ((((unsafe { *home.as_bytes().get_unchecked((((home.len() as i64) - 1i64)) as usize) }) as i64) == 47i64) || (((real.len() as i64) > (home.len() as i64)) && (((unsafe { *real.as_bytes().get_unchecked(((home.len() as i64)) as usize) }) as i64) == 47i64))));
    }
    let mut i: i64 = 0i64;
    let mut j: i64 = 0i64;
    while (i < (home.len() as i64)) {
        if ((j == (real.len() as i64)) || (pruv_m_f_1_4_fold__pruv_body(home, i) != pruv_m_f_1_4_fold__pruv_body(real, j))) {
            return false;
        }
        i = pruv_m_f_1_11_next_scalar__pruv_body(home, i);
        j = pruv_m_f_1_11_next_scalar__pruv_body(real, j);
    }
    return (pruv_m_f_1_6_is_sep(true, ((unsafe { *home.as_bytes().get_unchecked((((home.len() as i64) - 1i64)) as usize) }) as i64)) || ((j < (real.len() as i64)) && pruv_m_f_1_6_is_sep(true, ((unsafe { *real.as_bytes().get_unchecked((j) as usize) }) as i64))));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn under_home(win: bool, home: &str, real: &str) -> bool {
    let pruv_big_0 = (home.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (real.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(home: usize, pruv_big_0: bool, real: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", home) } panic!("pruv: invalid representation: {} (str length)", real) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(home.len(), pruv_big_0, real.len()) }
    under_home__pruv_body(win, home, real)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_5_split(win: bool, p: &str) -> (::std::string::String, bool, i64) {
    if win {
        let u: pruv_m_t_1_5_Share = pruv_m_f_1_3_unc(p);
        if (u.end > 0i64) {
            if ((u.server == 3i64) && ((((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64) == 63i64) || (((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64) == 46i64))) {
                let ns: ::std::string::String = pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}\u{5c}"), unsafe { (p).get_unchecked(((2i64) as usize)..((3i64) as usize)) });
                return (ns, true, 4i64);
            }
            let mut d: ::std::string::String = pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}\u{5c}"), unsafe { (p).get_unchecked(((2i64) as usize)..((u.server) as usize)) });
            d = pruv_g6_string_push_str(d, "\u{5c}");
            d = pruv_g6_string_push_str(d, unsafe { (p).get_unchecked(((u.start) as usize)..((u.end) as usize)) });
            return (d, true, u.end);
        }
        if pruv_m_f_1_5_drive(p) {
            return (pruv_g6_string_from(unsafe { (p).get_unchecked(((0i64) as usize)..((2i64) as usize)) }), is_absolute__pruv_body(win, p), 2i64);
        }
    }
    return (pruv_g6_string_new(), is_absolute__pruv_body(win, p), 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_parts(win: bool, p: &str, abs: bool) -> ::std::vec::Vec<pruv_m_t_1_4_Span> {
    let mut spans: ::std::vec::Vec<pruv_m_t_1_4_Span> = pruv_g6_vec_new__n8_1_4_Span_0();
    let mut i: i64 = 0i64;
    while (i < (p.len() as i64)) {
        let e: i64 = pruv_m_f_1_7_seg_end__pruv_body(p, win, i);
        if pruv_m_f_1_9_is_dotdot__pruv_body(p, i, e) {
            let k: i64 = (spans.len() as i64);
            if ((k > 0i64) && (!pruv_m_f_1_9_is_dotdot__pruv_body(p, pruv_g6_vec_get__n8_1_4_Span_0(&spans, (k - 1i64)).lo, pruv_g6_vec_get__n8_1_4_Span_0(&spans, (k - 1i64)).hi))) {
                { let pruv_n: i64 = (k - 1i64); if pruv_n < 0 { pruv_g6_req("vec_truncate", "n >= 0"); } (spans).truncate(pruv_n as usize) };
            } else {
                if (!abs) {
                    spans = pruv_g6_vec_push__n8_1_4_Span_0(spans, (pruv_m_t_1_4_Span { lo: i, hi: e }));
                }
            }
        } else {
            if ((e > i) && (!(((e - i) == 1i64) && (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 46i64)))) {
                spans = pruv_g6_vec_push__n8_1_4_Span_0(spans, (pruv_m_t_1_4_Span { lo: i, hi: e }));
            }
        }
        i = (e + 1i64);
    }
    return spans;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_9_normalize__pruv_body(win: bool, device: ::std::string::String, abs: bool, p: &str, trailing: bool) -> ::std::string::String {
    let base: i64 = (device.len() as i64);
    let spans: ::std::vec::Vec<pruv_m_t_1_4_Span> = pruv_m_f_1_5_parts(win, p, abs);
    let mut out: ::std::string::String = device;
    if abs {
        out = pruv_m_f_1_8_push_sep__pruv_body(out, win);
    } else {
        if ((spans.len() as i64) == 0i64) {
            out = pruv_g6_string_push_str(out, ".");
        }
    }
    let mut k: i64 = 0i64;
    while (k < (spans.len() as i64)) {
        if (k > 0i64) {
            out = pruv_m_f_1_8_push_sep__pruv_body(out, win);
        }
        let a: i64 = pruv_g6_vec_get__n8_1_4_Span_0(&spans, k).lo;
        let b: i64 = pruv_g6_vec_get__n8_1_4_Span_0(&spans, k).hi;
        out = pruv_g6_string_push_str(out, unsafe { (p).get_unchecked(((a) as usize)..((b) as usize)) });
        k = (k + 1i64);
    }
    if (trailing && ((!abs) || ((spans.len() as i64) > 0i64))) {
        out = pruv_m_f_1_8_push_sep__pruv_body(out, win);
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_18_reserved_component(p: &str) -> bool {
    let mut i: i64 = 0i64;
    let mut start: i64 = 0i64;
    let mut seen: bool = false;
    while (i < (p.len() as i64)) {
        if (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 92i64) {
            start = (i + 1i64);
            seen = false;
        } else {
            if ((!seen) && (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 58i64)) {
                if pruv_m_f_1_13_reserved_span__pruv_body(p, start, i) {
                    return true;
                }
                seen = true;
            }
        }
        i = (i + 1i64);
    }
    return false;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_13_namespace_end__pruv_body(p: &str, start: i64) -> i64 {
    let mut i: i64 = start;
    while ((i < (p.len() as i64)) && (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) != 58i64)) {
        i = (i + 1i64);
    }
    if ((i < (p.len() as i64)) && pruv_m_f_1_13_reserved_span__pruv_body(p, start, i)) {
        return (i + 1i64);
    }
    return start;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_7_protect(raw: &str, normalized: &str) -> bool {
    if ((raw).as_bytes() == ":".as_bytes()) {
        return false;
    }
    if (raw).contains(&(":")[..]) {
        return (((pruv_m_f_1_5_drive(normalized) || (raw).ends_with(&(":")[..])) || (raw).contains(&(":/")[..])) || (raw).contains(&(":\u{5c}")[..]));
    }
    return pruv_m_f_1_13_reserved_last(raw);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_11_plain_posix(p: &str) -> bool {
    let mut i: i64 = 0i64;
    let mut start: i64 = 0i64;
    if ((p.len() as i64) == 0i64) {
        return false;
    }
    while (i < (p.len() as i64)) {
        if (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 47i64) {
            if ((((i == start) && (i > 0i64)) || (((i - start) == 1i64) && (((unsafe { *p.as_bytes().get_unchecked((start) as usize) }) as i64) == 46i64))) || pruv_m_f_1_9_is_dotdot__pruv_body(p, start, i)) {
                return false;
            }
            start = (i + 1i64);
        }
        i = (i + 1i64);
    }
    return ((!(((i - start) == 1i64) && (((unsafe { *p.as_bytes().get_unchecked((start) as usize) }) as i64) == 46i64))) && (!pruv_m_f_1_9_is_dotdot__pruv_body(p, start, i)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_6_joined__pruv_body(win: bool, raw: &str) -> ::std::string::String {
    if ((!win) && pruv_m_f_1_11_plain_posix(raw)) {
        return pruv_g6_string_from(raw);
    }
    if (win && pruv_m_f_1_18_reserved_component(raw)) {
        return (raw).replace(&("/")[..], "\u{5c}");
    }
    let (d, abs, start): (::std::string::String, bool, i64) = pruv_m_f_1_5_split(win, raw);
    let mut device: ::std::string::String = d;
    let mut i: i64 = start;
    if ((start == 4i64) && (((device).as_bytes() == "\u{5c}\u{5c}?".as_bytes()) || ((device).as_bytes() == "\u{5c}\u{5c}.".as_bytes()))) {
        i = pruv_m_f_1_13_namespace_end__pruv_body(raw, start);
        if (i > start) {
            device = pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}\u{5c}?\u{5c}"), unsafe { (raw).get_unchecked(((start) as usize)..((i) as usize)) });
        }
    }
    let relative: bool = ((win && (!abs)) && ((device.len() as i64) == 0i64));
    let trailing: bool = (((raw.len() as i64) > 0i64) && pruv_m_f_1_6_is_sep(win, ((unsafe { *raw.as_bytes().get_unchecked((((raw.len() as i64) - 1i64)) as usize) }) as i64)));
    let out: ::std::string::String = pruv_m_f_1_9_normalize__pruv_body(win, device, abs, unsafe { (raw).get_unchecked(((i) as usize)..(((raw.len() as i64)) as usize)) }, trailing);
    if (relative && pruv_m_f_1_7_protect(raw, out.as_str())) {
        return pruv_g6_string_push_str(pruv_g6_string_from(".\u{5c}"), &out);
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_9_join_pair__pruv_body(win: bool, first: &str, second: &str) -> ::std::string::String {
    if ((second.len() as i64) == 0i64) {
        return pruv_m_f_1_8_collapse__pruv_body(win, first, first);
    }
    let mut raw: ::std::string::String = pruv_g6_string_with_capacity((((first.len() as i64) + (second.len() as i64)) + 1i64));
    raw = pruv_g6_string_push_str(raw, first);
    raw = pruv_m_f_1_8_push_sep__pruv_body(raw, win);
    raw = pruv_g6_string_push_str(raw, second);
    return pruv_m_f_1_8_collapse__pruv_body(win, raw.as_str(), first);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_8_collapse__pruv_body(win: bool, raw: &str, first: &str) -> ::std::string::String {
    if win {
        let lead: i64 = pruv_m_f_1_4_skip__pruv_body(raw, 0i64);
        if ((lead >= 2i64) && (!(((first.len() as i64) > 2i64) && (pruv_m_f_1_4_skip__pruv_body(first, 0i64) == 2i64)))) {
            let collapsed: ::std::string::String = pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}"), unsafe { (raw).get_unchecked(((lead) as usize)..(((raw.len() as i64)) as usize)) });
            return pruv_m_f_1_6_joined__pruv_body(win, collapsed.as_str());
        }
    }
    return pruv_m_f_1_6_joined__pruv_body(win, raw);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn fits(a: i64, b: i64, reserve: i64) -> bool {
    return (((((((0i64 <= a) && (a <= 1099511627776i64)) && (0i64 <= b)) && (b <= 1099511627776i64)) && (0i64 <= reserve)) && (reserve <= 1099511627776i64)) && (((a + b) + reserve) <= 1099511627776i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn join__pruv_body(win: bool, a: &str, b: &str) -> ::std::string::String {
    if (!fits((a.len() as i64), (b.len() as i64), 5i64)) {
        return pruv_g6_string_new();
    }
    if ((a.len() as i64) == 0i64) {
        return pruv_m_f_1_9_join_pair__pruv_body(win, b, "");
    }
    return pruv_m_f_1_9_join_pair__pruv_body(win, a, b);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn join(win: bool, a: &str, b: &str) -> ::std::string::String {
    let pruv_big_0 = (a.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (b.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(a: usize, pruv_big_0: bool, b: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", a) } panic!("pruv: invalid representation: {} (str length)", b) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(a.len(), pruv_big_0, b.len()) }
    join__pruv_body(win, a, b)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_9_posix_cwd(p: &str) -> ::std::string::String {
    let mut i: i64 = 0i64;
    while ((i < (p.len() as i64)) && (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) != 92i64)) {
        i = (i + 1i64);
    }
    if (i == (p.len() as i64)) {
        return pruv_g6_string_from(p);
    }
    return pruv_m_f_1_15_forward_slashes(unsafe { (p).get_unchecked(((i) as usize)..(((p.len() as i64)) as usize)) });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_15_forward_slashes(tail: &str) -> ::std::string::String {
    return (tail).replace(&("\u{5c}")[..], "/");
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_11_other_drive(p: &str, d: &str) -> bool {
    if (((p.len() as i64) <= 2i64) || (((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64) != 92i64)) {
        return false;
    }
    return ((((d.len() as i64) != 2i64) || (pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64)) != pruv_m_f_1_2_up(((unsafe { *d.as_bytes().get_unchecked((0i64) as usize) }) as i64)))) || (pruv_m_f_1_2_up(((unsafe { *p.as_bytes().get_unchecked((1i64) as usize) }) as i64)) != pruv_m_f_1_2_up(((unsafe { *d.as_bytes().get_unchecked((1i64) as usize) }) as i64))));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_3_cwd__pruv_body(win: bool, d: &str, err: &mut i64) -> ::std::string::String {
    let dir: ::std::string::String = pruv_m_f_1_8_host_cwd(err);
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    if ((!win) && is_windows()) {
        return pruv_m_f_1_9_posix_cwd(dir.as_str());
    }
    if ((win && ((d.len() as i64) > 0i64)) && pruv_m_f_1_11_other_drive(dir.as_str(), d)) {
        if is_windows() {
            let here: ::std::string::String = pruv_g6_string_push_str(pruv_g6_string_from(d), ".");
            return pruv_m_f_1_13_host_absolute(here.as_str(), err);
        }
        return pruv_g6_string_push_str(pruv_g6_string_from(d), "\u{5c}");
    }
    return dir;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_7_prepend__pruv_body(p: &str, start: i64, tail: &str) -> ::std::string::String {
    if ((tail.len() as i64) == 0i64) {
        return pruv_g6_string_from(unsafe { (p).get_unchecked(((start) as usize)..(((p.len() as i64)) as usize)) });
    }
    let mut out: ::std::string::String = pruv_g6_string_with_capacity(((((p.len() as i64) - start) + (tail.len() as i64)) + 1i64));
    out = pruv_g6_string_push_str(out, unsafe { (p).get_unchecked(((start) as usize)..(((p.len() as i64)) as usize)) });
    out = pruv_g6_string_push_str(out, "/");
    return pruv_g6_string_push_str(out, tail);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_4_step__pruv_body(win: bool, p: &str, device: ::std::string::String, abs: bool, tail: ::std::string::String) -> (::std::string::String, bool, ::std::string::String) {
    if ((p.len() as i64) == 0i64) {
        return (device, abs, tail);
    }
    let (d, rooted, start): (::std::string::String, bool, i64) = pruv_m_f_1_5_split(win, p);
    if ((((d.len() as i64) > 0i64) && ((device.len() as i64) > 0i64)) && (!pruv_m_f_1_11_same_device(device.as_str(), d.as_str()))) {
        return (device, abs, tail);
    }
    let mut chosen: ::std::string::String = device;
    if ((chosen.len() as i64) == 0i64) {
        chosen = d;
    }
    if abs {
        return (chosen, true, tail);
    }
    return (chosen, rooted, pruv_m_f_1_7_prepend__pruv_body(p, start, tail.as_str()));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_13_resolve_inner__pruv_body(win: bool, a: &str, b: &str, err: &mut i64) -> ::std::string::String {
    *err = 0i64;
    let (db, rb, tb): (::std::string::String, bool, ::std::string::String) = pruv_m_f_1_4_step__pruv_body(win, b, pruv_g6_string_new(), false, pruv_g6_string_new());
    if (rb && ((!win) || ((db.len() as i64) > 0i64))) {
        return pruv_m_f_1_9_normalize__pruv_body(win, db, rb, tb.as_str(), false);
    }
    let (da, ra, ta): (::std::string::String, bool, ::std::string::String) = pruv_m_f_1_4_step__pruv_body(win, a, db, rb, tb);
    if (ra && ((!win) || ((da.len() as i64) > 0i64))) {
        return pruv_m_f_1_9_normalize__pruv_body(win, da, ra, ta.as_str(), false);
    }
    let dir: ::std::string::String = pruv_m_f_1_3_cwd__pruv_body(win, da.as_str(), err);
    if ((*err) != 0i64) {
        return pruv_g6_string_new();
    }
    if (((((da.len() as i64) + (ta.len() as i64)) + (dir.len() as i64)) + 3i64) > 1099511627776i64) {
        *err = 2i64;
        return pruv_g6_string_new();
    }
    let (d, rooted, tail): (::std::string::String, bool, ::std::string::String) = pruv_m_f_1_4_step__pruv_body(win, dir.as_str(), da, ra, ta);
    return pruv_m_f_1_9_normalize__pruv_body(win, d, rooted, tail.as_str(), false);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn resolved__pruv_body(win: bool, a: &str, b: &str) -> (::std::string::String, i64) {
    if (!fits((a.len() as i64), (b.len() as i64), 4i64)) {
        return (pruv_g6_string_new(), 2i64);
    }
    let mut err: i64 = 0i64;
    let out: ::std::string::String = pruv_m_f_1_13_resolve_inner__pruv_body(win, a, b, &mut err);
    return (out, err);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn resolved(win: bool, a: &str, b: &str) -> (::std::string::String, i64) {
    let pruv_big_0 = (a.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (b.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(a: usize, pruv_big_0: bool, b: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", a) } panic!("pruv: invalid representation: {} (str length)", b) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(a.len(), pruv_big_0, b.len()) }
    resolved__pruv_body(win, a, b)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_8_prefixed__pruv_body(full: &str) -> ::std::string::String {
    if (((unsafe { *full.as_bytes().get_unchecked((0i64) as usize) }) as i64) == 92i64) {
        if (((((unsafe { *full.as_bytes().get_unchecked((1i64) as usize) }) as i64) == 92i64) && (((unsafe { *full.as_bytes().get_unchecked((2i64) as usize) }) as i64) != 63i64)) && (((unsafe { *full.as_bytes().get_unchecked((2i64) as usize) }) as i64) != 46i64)) {
            return pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}\u{5c}?\u{5c}UNC\u{5c}"), unsafe { (full).get_unchecked(((2i64) as usize)..(((full.len() as i64)) as usize)) });
        }
    } else {
        if ((pruv_m_f_1_9_is_letter(((unsafe { *full.as_bytes().get_unchecked((0i64) as usize) }) as i64)) && (((unsafe { *full.as_bytes().get_unchecked((1i64) as usize) }) as i64) == 58i64)) && (((unsafe { *full.as_bytes().get_unchecked((2i64) as usize) }) as i64) == 92i64)) {
            let mut out: ::std::string::String = pruv_g6_string_with_capacity(((full.len() as i64) + 4i64));
            out = pruv_g6_string_push_str(out, "\u{5c}\u{5c}?\u{5c}");
            return pruv_g6_string_push_str(out, full);
        }
    }
    return pruv_g6_string_from(full);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_14_resolved_drive(p: &str) -> bool {
    if (((((p.len() as i64) < 3i64) || (!pruv_m_f_1_9_is_letter(((unsafe { *p.as_bytes().get_unchecked((0i64) as usize) }) as i64)))) || (((unsafe { *p.as_bytes().get_unchecked((1i64) as usize) }) as i64) != 58i64)) || (((unsafe { *p.as_bytes().get_unchecked((2i64) as usize) }) as i64) != 92i64)) {
        return false;
    }
    let mut i: i64 = 3i64;
    let mut start: i64 = 3i64;
    while (i < (p.len() as i64)) {
        if ((((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 47i64) || (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 0i64)) {
            return false;
        }
        if (((unsafe { *p.as_bytes().get_unchecked((i) as usize) }) as i64) == 92i64) {
            if (((i == start) || (((i - start) == 1i64) && (((unsafe { *p.as_bytes().get_unchecked((start) as usize) }) as i64) == 46i64))) || pruv_m_f_1_9_is_dotdot__pruv_body(p, start, i)) {
                return false;
            }
            start = (i + 1i64);
        }
        i = (i + 1i64);
    }
    if ((p.len() as i64) == 3i64) {
        return true;
    }
    return (((i > start) && (!(((i - start) == 1i64) && (((unsafe { *p.as_bytes().get_unchecked((start) as usize) }) as i64) == 46i64)))) && (!pruv_m_f_1_9_is_dotdot__pruv_body(p, start, i)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn namespaced__pruv_body(p: &str) -> ::std::option::Option<::std::string::String> {
    if (((p.len() as i64) <= 1099511627768i64) && pruv_m_f_1_14_resolved_drive(p)) {
        return Some::<::std::string::String>(pruv_m_f_1_8_prefixed__pruv_body(p));
    }
    if (((p.len() as i64) == 0i64) || (p).contains(&("\u{0}")[..])) {
        return None::<::std::string::String>;
    }
    let (full, err): (::std::string::String, i64) = resolved__pruv_body(true, p, "");
    if (((err != 0i64) || ((full.len() as i64) <= 2i64)) || ((full.len() as i64) > 1099511627768i64)) {
        return None::<::std::string::String>;
    }
    return Some::<::std::string::String>(pruv_m_f_1_8_prefixed__pruv_body(full.as_str()));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn namespaced(p: &str) -> ::std::option::Option<::std::string::String> {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    namespaced__pruv_body(p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn link_target__pruv_body(p: &str) -> ::std::option::Option<::std::string::String> {
    if is_absolute__pruv_body(true, p) {
        return namespaced__pruv_body(p);
    }
    if (p).contains(&("\u{0}")[..]) {
        return None::<::std::string::String>;
    }
    return Some::<::std::string::String>((p).replace(&("/")[..], "\u{5c}"));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn link_target(p: &str) -> ::std::option::Option<::std::string::String> {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    link_target__pruv_body(p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn entry_path__pruv_body<'a>(p: &'a str) -> &'a str {
    let end: i64 = pruv_m_f_1_8_trim_end__pruv_body(is_windows(), p, 0i64);
    if ((end < (p.len() as i64)) && (!pruv_m_f_1_10_has_parent(p))) {
        return p;
    }
    return unsafe { (p).get_unchecked(((0i64) as usize)..((end) as usize)) };
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn entry_path<'a>(p: &'a str) -> &'a str {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    entry_path__pruv_body(p)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_mapped(p: &str) -> ::std::option::Option<::std::string::String> {
    if (p).starts_with(&("\u{5c}\u{5c}?\u{5c}")[..]) {
        if (p).starts_with(&("\u{5c}\u{5c}?\u{5c}UNC\u{5c}")[..]) {
            return Some::<::std::string::String>(pruv_g6_string_push_str(pruv_g6_string_from("\u{5c}\u{5c}"), unsafe { (p).get_unchecked(((8i64) as usize)..(((p.len() as i64)) as usize)) }));
        }
        if (((p.len() as i64) >= 6i64) && (((unsafe { *p.as_bytes().get_unchecked((5i64) as usize) }) as i64) == 58i64)) {
            return Some::<::std::string::String>(pruv_g6_string_from(unsafe { (p).get_unchecked(((4i64) as usize)..(((p.len() as i64)) as usize)) }));
        }
    }
    return None::<::std::string::String>;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn canonical__pruv_body(win: bool, p: ::std::string::String) -> ::std::string::String {
    if win {
        match pruv_m_f_1_6_mapped(p.as_str()) {
            Some(text) => {
                return text;
            }
            None => {
            }
        }
    }
    return p;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn canonical(win: bool, p: ::std::string::String) -> ::std::string::String {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", p) }
    if pruv_big_0 { pruv_len_slow(p.len()) }
    canonical__pruv_body(win, p)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
