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
pub use ::watch_host::Rules as Filters;

#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending { pub kind: i64, pub count: u32, pub hidden: u32, pub overflow: bool, pub reason: i64 }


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

#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct pruv_contract__Pending { kind: i128, count: i128, hidden: i128, overflow: bool, reason: i128 }
#[allow(dead_code, non_camel_case_types, non_snake_case, unused_variables)]
#[inline(always)]
fn pruv_to_c__Pending(v: Pending) -> pruv_contract__Pending { pruv_contract__Pending { kind: (v.kind as i128), count: (v.count as i128), hidden: (v.hidden as i128), overflow: v.overflow, reason: (v.reason as i128) } }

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
fn pruv_m_f_1_6_listed(r: &Filters, p: &[u8]) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::listed\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::watch_host::batch::listed(r, p);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_suffix(r: &Filters, i: i64, p: &[u8]) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::suffix\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::watch_host::batch::suffix(r, i, p);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_6_hidden(r: &Filters, p: &[u8]) -> bool {
    struct pruv_ForeignGuard;
    impl ::std::ops::Drop for pruv_ForeignGuard { #[cold] fn drop(&mut self) { let m: &str = "pruv: foreign panic: crate::hidden\u{a}"; #[cfg(unix)] { if let Ok(mut f) = ::std::fs::OpenOptions::new().append(true).open("/dev/stderr") { let _ = ::std::io::Write::write_all(&mut f, m.as_bytes()); return; } } let _ = ::std::io::Write::write_all(&mut ::std::io::stderr(), m.as_bytes()); } }
    let pruv_fg = pruv_ForeignGuard;
    let result: bool = ::watch_host::batch::hidden(r, p);
    ::std::mem::forget(pruv_fg);
    result
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_10_normalized(win: bool, byte: i64) -> i64 {
    if (win && (byte == 92i64)) {
        return 47i64;
    }
    return byte;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn singleton(size: i64) -> bool {
    return (size == 1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn decide__pruv_body(r: &Filters, p: &[u8], win: bool, recursive: bool, filter: bool, dot: bool, components: bool, single: bool, key: &[u8], n: i64) -> i64 {
    if (((p.len() as i64) == 0i64) || (!::core::str::from_utf8(p).is_ok())) {
        return 3i64;
    }
    if (((((recursive && (n == 0i64)) && (!filter)) && (!dot)) && (!components)) && (!single)) {
        return 2i64;
    }
    if (filter && (!pruv_m_f_1_6_listed(r, p))) {
        return 0i64;
    }
    let mut end: i64 = (p.len() as i64);
    let mut cursor: i64 = (end + 1i64);
    while (cursor > 0i64) {
        cursor = (cursor - 1i64);
        if ((cursor == 0i64) || (pruv_m_f_1_10_normalized(win, ((unsafe { *p.get_unchecked(((cursor - 1i64)) as usize) }) as i64)) == 47i64)) {
            let part: &[u8] = unsafe { (p).get_unchecked(((cursor) as usize)..((end) as usize)) };
            if (end == (p.len() as i64)) {
                if ((!recursive) && (cursor != 0i64)) {
                    return 0i64;
                }
                let mut k: i64 = 0i64;
                while (k < n) {
                    if pruv_m_f_1_6_suffix(r, k, part) {
                        return 0i64;
                    }
                    k = (k + 1i64);
                }
                if (((!dot) && (!components)) && (!single)) {
                    return 2i64;
                }
            } else {
                if single {
                    if (((end - cursor) == (key.len() as i64)) && { let pruv_ea = p; let pruv_i: i64 = cursor; let pruv_eb = key; let pruv_j: i64 = 0i64; let pruv_n: i64 = (key.len() as i64); (unsafe { pruv_ea.get_unchecked((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }) == (unsafe { pruv_eb.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }) }) {
                        return 1i64;
                    }
                } else {
                    if (components && pruv_m_f_1_6_hidden(r, part)) {
                        return 1i64;
                    }
                }
            }
            if ((dot && (cursor < end)) && ((unsafe { *p.get_unchecked((cursor) as usize) }) == 46u8)) {
                return 1i64;
            }
            if (cursor > 0i64) {
                end = (cursor - 1i64);
            }
        }
    }
    return 2i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn decide(r: &Filters, p: &[u8], win: bool, recursive: bool, filter: bool, dot: bool, components: bool, single: bool, key: &[u8], n: i64) -> i64 {
    let pruv_big_0 = (p.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (key.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(p: usize, pruv_big_0: bool, key: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (array length)", p) } panic!("pruv: invalid representation: {} (array length)", key) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(p.len(), pruv_big_0, key.len()) }
    if !((n >= 0i64)) { panic!("{}", "pruv: requires violated: crate::decide: (n >= 0)"); }
    decide__pruv_body(r, p, win, recursive, filter, dot, components, single, key, n)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn empty(count_only: bool) -> Pending {
    let mut kind: i64 = 0i64;
    if count_only {
        kind = 1i64;
    }
    return (Pending { kind: kind, count: 0u32, hidden: 0u32, overflow: false, reason: 0i64 });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn bump(n: u32) -> u32 {
    if (n == 4294967295u32) {
        return n;
    }
    return (n + 1u32);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn rescan(b: &mut Pending, why: i64) {
    b.kind = 2i64;
    b.reason = why;
    b.overflow = ((*b).overflow || (why == 3i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn stopped(why: i64) -> Pending {
    return (Pending { kind: 3i64, count: 0u32, hidden: 0u32, overflow: false, reason: why });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn apply__pruv_body(b: &mut Pending, action: i64, count_only: bool) -> i64 {
    if (action == 0i64) {
        return 0i64;
    }
    if (action >= 3i64) {
        rescan(b, (action - 2i64));
        return 3i64;
    }
    if (action == 1i64) {
        b.hidden = bump((*b).hidden);
    } else {
        if count_only {
            b.count = bump((*b).count);
        } else {
            if ((*b).kind == 0i64) {
                return 2i64;
            }
        }
    }
    return 1i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn apply(b: &mut Pending, action: i64, count_only: bool) -> i64 {
    if !(((0i64 <= action) && (action <= 4i64))) { panic!("{}", "pruv: requires violated: crate::apply: ((0 <= action) && (action <= 4))"); }
    apply__pruv_body(b, action, count_only)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn insert_done(b: &mut Pending, size: i64, cap: u32) -> bool {
    if (size > (cap as i64)) {
        rescan(b, 3);
        return true;
    }
    return false;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn reserve_size__pruv_body(total: u64, size: i64) -> u64 {
    return ((total + (size as u64)) + 1u64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn reserve_size(total: u64, size: i64) -> u64 {
    if !((((0i64 <= size) && (size <= 1099511627776i64)) && (total <= 18446742974197923838u64))) { panic!("{}", "pruv: requires violated: crate::reserve_size: (((0 <= size) && (size <= 1099511627776)) && (total <= 18446742974197923838))"); }
    reserve_size__pruv_body(total, size)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn default_cap() -> u32 {
    return 10000u32;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn schedule(pending: bool, trailing: bool) -> bool {
    return ((!pending) || trailing);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn visible(inflight: bool) -> bool {
    return (!inflight);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn join_names(kind: i64) -> bool {
    return (kind == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn delimiter(used: i64) -> bool {
    return (used > 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn open_status(directory: bool) -> i64 {
    if (!directory) {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn wait_call(same: bool) -> bool {
    return (!same);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn close_after(terminal: bool, panicked: bool) -> bool {
    return (terminal || panicked);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn terminal(kind: i64) -> bool {
    return (kind == 3i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn after_send(inflight: bool, accepted: bool) -> bool {
    return in_flight(inflight, (!accepted));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn should_wait(due_count: i64) -> bool {
    return (due_count == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn earlier(has_deadline: bool, before: bool) -> bool {
    return ((!has_deadline) || before);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn due(closed: bool, ready: bool, timed: bool, expired: bool) -> i64 {
    if closed {
        return 0i64;
    }
    if (ready || (timed && expired)) {
        return 1i64;
    }
    if timed {
        return 2i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn next_id(id: u64) -> u64 {
    if (id == 18446744073709551615u64) {
        return 0u64;
    }
    return (id + 1u64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn mac_record(flags: u32) -> i64 {
    if ((flags & 16u32) != 0u32) {
        return 0i64;
    }
    if ((flags & 32u32) != 0u32) {
        return 1i64;
    }
    if (((flags & 15u32) != 0u32) && ((flags & 128u32) == 0u32)) {
        return 2i64;
    }
    return 3i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_unmount(flags: u32) -> bool {
    return ((flags & 128u32) != 0u32);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_mount(ancestor: bool, below: bool, flags: u32) -> i64 {
    if ancestor {
        return 1i64;
    }
    if (below || ((flags & 15u32) != 0u32)) {
        return 2i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_wait(woken: bool, empty_queue: bool) -> bool {
    return ((!woken) && empty_queue);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn mac_path(below: bool, root: bool, flags: u32) -> i64 {
    if (!below) {
        return 0i64;
    }
    if (!root) {
        return 1i64;
    }
    if ((flags & 2560u32) != 0u32) {
        return 2i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_stop(present: bool) -> bool {
    return (!present);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_push(count: i64) -> bool {
    return (count > 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_deleted(ok: bool, deleting: bool) -> bool {
    return (ok && deleting);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_header(remaining: i64) -> bool {
    return (remaining >= 12i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_payload(remaining: i64, size: i64) -> bool {
    return ((((size >= 0i64) && ((size % 2i64) == 0i64)) && (remaining >= 12i64)) && (size <= (remaining - 12i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_next(remaining: i64, size: i64, offset: i64) -> bool {
    return (((offset <= remaining) && (offset >= 12i64)) && (size <= (offset - 12i64)));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_timeout(failed: bool, error: u32, timeout: u32) -> bool {
    return (failed && (error == timeout));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_overflow(count: u32, capacity: u32) -> bool {
    return ((count == 0u32) || (count > capacity));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_retry(error: u32, loss: u32) -> bool {
    return (error == loss);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn wait_ms__pruv_body(seconds: u64, nanos: u32) -> u32 {
    if (seconds >= 4294968u64) {
        return 4294967294u32;
    }
    let ms: u64 = ((seconds * 1000u64) + (((nanos + 999999u32) / 1000000u32) as u64));
    if (ms > 4294967294u64) {
        return 4294967294u32;
    }
    return (ms as u32);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn wait_ms(seconds: u64, nanos: u32) -> u32 {
    if !(((nanos as i64) < 1000000000i64)) { panic!("{}", "pruv: requires violated: crate::wait_ms: (nanos < 1000000000)"); }
    wait_ms__pruv_body(seconds, nanos)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn walk_budget() -> i64 {
    return 256i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn walked__pruv_body(left: i64) -> i64 {
    return (left - 1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn walked(left: i64) -> i64 {
    if !((left > 0i64)) { panic!("{}", "pruv: requires violated: crate::walked: (left > 0)"); }
    walked__pruv_body(left)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn removed__pruv_body(n: i64) -> i64 {
    if (n == 255i64) {
        return 0i64;
    }
    return (n + 1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn removed(n: i64) -> i64 {
    if !(((0i64 <= n) && (n < 256i64))) { panic!("{}", "pruv: requires violated: crate::removed: ((0 <= n) && (n < 256))"); }
    removed__pruv_body(n)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_scan(recursive: bool, initial: bool, overflow: bool) -> bool {
    return (recursive && (initial || overflow));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn subtree__pruv_body(path: &[u8], prefix: &[u8]) -> bool {
    if ((prefix.len() as i64) == 0i64) {
        return true;
    }
    if ((prefix.len() as i64) > (path.len() as i64)) {
        return false;
    }
    if (((prefix.len() as i64) != (path.len() as i64)) && ((unsafe { *path.get_unchecked(((prefix.len() as i64)) as usize) }) != 47u8)) {
        return false;
    }
    return { let pruv_ea = path; let pruv_i: i64 = 0i64; let pruv_eb = prefix; let pruv_j: i64 = 0i64; let pruv_n: i64 = (prefix.len() as i64); (unsafe { pruv_ea.get_unchecked((pruv_i as usize)..((pruv_i + pruv_n) as usize)) }) == (unsafe { pruv_eb.get_unchecked((pruv_j as usize)..((pruv_j + pruv_n) as usize)) }) };
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn subtree(path: &[u8], prefix: &[u8]) -> bool {
    let pruv_big_0 = (path.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (prefix.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(path: usize, pruv_big_0: bool, prefix: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (array length)", path) } panic!("pruv: invalid representation: {} (array length)", prefix) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(path.len(), pruv_big_0, prefix.len()) }
    subtree__pruv_body(path, prefix)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_attach(present: bool) -> bool {
    return (!present);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_base(size: i64) -> bool {
    return (size == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_keep(same_id: bool, same_path: bool) -> bool {
    return ((!same_id) || (!same_path));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_save(flags: u32, owned: bool) -> bool {
    return (((flags & 32768u32) == 0u32) || owned);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_retry(error: i64, interrupted: i64) -> bool {
    return (error == interrupted);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_busy(ready: bool, walking: bool) -> bool {
    return ((!ready) || walking);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_wait(saved: bool, pending: bool, work: bool) -> i64 {
    if ((saved || pending) || work) {
        return 0i64;
    }
    return (-1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_ready(ready: bool, empty_walk: bool) -> bool {
    return ((!ready) && empty_walk);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_inject(queued: bool, incoming: bool) -> bool {
    return (queued || incoming);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_walk(left: i64) -> bool {
    return (left > 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_detach(recursive: bool, flags: u32) -> bool {
    return ((recursive && ((flags & 1073741824u32) != 0u32)) && ((flags & 576u32) != 0u32));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_enqueue(recursive: bool, flags: u32) -> bool {
    return ((recursive && ((flags & 1073741824u32) != 0u32)) && ((flags & 384u32) != 0u32));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_loss(flags: u32) -> bool {
    return ((flags & 16384u32) != 0u32);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn linux_failure(stage: i64, error: i64) -> i64 {
    if (stage == 2i64) {
        return 3i64;
    }
    if (stage == 0i64) {
        if ((error >= 1i64) && (error <= 3i64)) {
            return 0i64;
        }
        if (error == 4i64) {
            return 1i64;
        }
    }
    if ((stage == 1i64) && (error == 1i64)) {
        return 0i64;
    }
    return 2i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_removal(flags: u32) -> bool {
    return ((flags & 44032u32) != 0u32);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn linux_event(flags: u32, root: bool, file: bool) -> i64 {
    return linux_record(linux_removal(flags), ((flags & 2048u32) != 0u32), root, file);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_record(removal: bool, moved: bool, root: bool, file: bool) -> i64 {
    if removal {
        if root {
            return 1i64;
        }
        if moved {
            return 0i64;
        }
        return 2i64;
    }
    if file {
        return 5i64;
    }
    if root {
        return 3i64;
    }
    return 4i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn append_name__pruv_body(buf: ::std::vec::Vec<u8>, name: &[u8]) -> ::std::vec::Vec<u8> {
    let mut out: ::std::vec::Vec<u8> = buf;
    if delimiter((out.len() as i64)) {
        { let pruv_v: i64 = 0i64; if (out.len() as u64) >= (1u64 << 40) { panic!("pruv: arithmetic error: arr_push length exceeds 2^40") } out.push(pruv_v as u8) };
    }
    { let pruv_src = name; let pruv_s: i64 = 0i64; let pruv_n: i64 = (name.len() as i64); out.extend_from_slice(unsafe { pruv_src.get_unchecked((pruv_s as usize)..((pruv_s + pruv_n) as usize)) }) };
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn append_name(buf: ::std::vec::Vec<u8>, name: &[u8]) -> ::std::vec::Vec<u8> {
    let pruv_big_0 = (buf.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (name.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(buf: usize, pruv_big_0: bool, name: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (array length)", buf) } panic!("pruv: invalid representation: {} (array length)", name) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(buf.len(), pruv_big_0, name.len()) }
    if !((((buf.len() as u64) + (name.len() as u64)) < 1099511627776u64)) { panic!("{}", "pruv: requires violated: crate::append_name: ((len(buf) + len(name)) < 1099511627776)"); }
    append_name__pruv_body(buf, name)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn windows_name__pruv_body(path: &mut [u8]) {
    let mut i: i64 = 0i64;
    while (i < (path.len() as i64)) {
        { let pruv_i: i64 = i; let pruv_x: i64 = pruv_m_f_1_10_normalized(true, ((unsafe { *path.get_unchecked((i) as usize) }) as i64)); unsafe { *path.get_unchecked_mut(pruv_i as usize) = pruv_x as u8; } }
        i = (i + 1i64);
    }
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn windows_name(path: &mut [u8]) {
    let pruv_big_0 = (path.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(path: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", path) }
    if pruv_big_0 { pruv_len_slow(path.len()) }
    windows_name__pruv_body(&mut *path)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn cancel_ms() -> u32 {
    return 1000u32;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn windows_step(remaining: i64, size: i64, offset: i64) -> i64 {
    if (offset == 0i64) {
        return 0i64;
    }
    if windows_next(remaining, size, offset) {
        return 1i64;
    }
    return 2i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn dispatch(closed: bool, ready: bool) -> i64 {
    if closed {
        return 0i64;
    }
    if ready {
        return 1i64;
    }
    return 2i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn take_batch(pending: &mut Pending, count_only: bool) -> Pending {
    let prior: Pending = (*pending);
    *pending = empty(count_only);
    return prior;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_read(error: i64, again: i64, interrupted: i64) -> i64 {
    if (error == again) {
        return 0i64;
    }
    if linux_retry(error, interrupted) {
        return 1i64;
    }
    return 2i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_flush(removed_count: i64) -> bool {
    return (removed_count == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_child(ok: bool, directory: bool) -> i64 {
    if (!ok) {
        return linux_failure(2i64, 5i64);
    }
    if directory {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_orphan(count: i64) -> bool {
    return (count == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn mac_keep(id: u64, released: u64) -> bool {
    return (id != released);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn linux_join__pruv_body(base: &[u8], child: &[u8]) -> ::std::vec::Vec<u8> {
    if (((child.len() as i64) > 0i64) && ((unsafe { *child.get_unchecked((0i64) as usize) }) == 47u8)) {
        return child.to_vec();
    }
    let mut out: ::std::vec::Vec<u8> = { let pruv_n: i64 = 0i64; let pruv_v: i64 = 0i64; vec![pruv_v as u8; pruv_n as usize] };
    { let pruv_n: i64 = (((base.len() as i64) + (child.len() as i64)) + 1i64); out.reserve_exact((pruv_n) as usize) };
    { let pruv_src = base; let pruv_s: i64 = 0i64; let pruv_n: i64 = (base.len() as i64); out.extend_from_slice(unsafe { pruv_src.get_unchecked((pruv_s as usize)..((pruv_s + pruv_n) as usize)) }) };
    if (((base.len() as i64) > 0i64) && ((unsafe { *base.get_unchecked((((base.len() as i64) - 1i64)) as usize) }) != 47u8)) {
        { let pruv_v: i64 = 47i64; if (out.len() as u64) >= (1u64 << 40) { panic!("pruv: arithmetic error: arr_push length exceeds 2^40") } out.push(pruv_v as u8) };
    }
    { let pruv_src = child; let pruv_s: i64 = 0i64; let pruv_n: i64 = (child.len() as i64); out.extend_from_slice(unsafe { pruv_src.get_unchecked((pruv_s as usize)..((pruv_s + pruv_n) as usize)) }) };
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn linux_join(base: &[u8], child: &[u8]) -> ::std::vec::Vec<u8> {
    let pruv_big_0 = (base.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (child.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(base: usize, pruv_big_0: bool, child: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (array length)", base) } panic!("pruv: invalid representation: {} (array length)", child) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(base.len(), pruv_big_0, child.len()) }
    if !((((base.len() as u64) + (child.len() as u64)) < 1099511627776u64)) { panic!("{}", "pruv: requires violated: crate::linux_join: ((len(base) + len(child)) < 1099511627776)"); }
    linux_join__pruv_body(base, child)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn route(released: bool, ready: bool, stop: bool) -> i64 {
    if released {
        return 0i64;
    }
    if ready {
        return 1i64;
    }
    if stop {
        return 2i64;
    }
    return 3i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn window_fallback(fits: bool) -> bool {
    return (!fits);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn in_flight(taken: bool, acknowledged: bool) -> bool {
    return (taken && (!acknowledged));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_register(error: i64) -> i64 {
    if (linux_failure(0i64, error) == 1i64) {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn linux_collect(draining: bool, failed: bool) -> i64 {
    if (!failed) {
        return 0i64;
    }
    if draining {
        return 1i64;
    }
    return 2i64;
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
