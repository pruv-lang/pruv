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
pub struct RenderedRow { pub col1: i64, pub col2: i64, pub text: ::std::string::String }

#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Debug)]
pub struct Chunk { pub label: ::std::string::String, pub row1: i64, pub row2: i64, pub col1: i64, pub col2: i64, pub text: ::std::string::String }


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
fn pruv_g6_string_to_str(s: &::std::string::String) -> ::std::string::String {
    let pruv_r: ::std::string::String = s.clone();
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
fn pruv_g6_vec_new__n16_1_11_RenderedRow_0() -> ::std::vec::Vec<RenderedRow> {
    let pruv_r: ::std::vec::Vec<RenderedRow> = ::std::vec::Vec::<RenderedRow>::new();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_11_col_letters__pruv_body(col: i64) -> ::std::string::String {
    if (col == 0i64) {
        return ::std::string::String::from("");
    }
    let prefix: ::std::string::String = pruv_m_f_1_11_col_letters__pruv_body(((col - 1i64) / 26i64));
    let alphabet: &'static str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let digit: i64 = ((col - 1i64) % 26i64);
    let letter: ::std::string::String = { let pruv_s: &str = alphabet; let pruv_lo: i64 = digit; let pruv_hi: i64 = (digit + 1i64); ::std::string::String::from(unsafe { pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }) };
    let mut out: ::std::string::String = pruv_g6_string_new();
    out.push_str(&prefix);
    out.push_str(&letter);
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_6_digits__pruv_body(n: i64) -> ::std::string::String {
    let ten: &'static str = "0123456789";
    let mut out: ::std::string::String = pruv_g6_string_new();
    let mut p: i64 = 1000000000000000i64;
    let mut k: i64 = 0i64;
    while (k < 16i64) {
        if (p > 0i64) {
            let d: i64 = ((n / p) % 10i64);
            if ((((out.len() as i64) > 0i64) || (d != 0i64)) || (p == 1i64)) {
                out.push_str(&{ let pruv_s: &str = ten; let pruv_lo: i64 = d; let pruv_hi: i64 = (d + 1i64); ::std::string::String::from(unsafe { pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }) });
            }
        }
        p = (p / 10i64);
        k = (k + 1i64);
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn range_of__pruv_body(row1: i64, row2: i64, col1: i64, col2: i64) -> ::std::string::String {
    let mut out: ::std::string::String = pruv_g6_string_new();
    out.push_str(&pruv_m_f_1_11_col_letters__pruv_body(col1));
    out.push_str(&pruv_m_f_1_6_digits__pruv_body(row1));
    if ((row1 != row2) || (col1 != col2)) {
        out.push_str(":");
        out.push_str(&pruv_m_f_1_11_col_letters__pruv_body(col2));
        out.push_str(&pruv_m_f_1_6_digits__pruv_body(row2));
    }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn range_of(row1: i64, row2: i64, col1: i64, col2: i64) -> ::std::string::String {
    if !(((((1i64 <= row1) && (row1 <= 1000000000000000i64)) && (1i64 <= row2)) && (row2 <= 1000000000000000i64))) { panic!("{}", "pruv: requires violated: crate::range_of: ((((1 <= row1) && (row1 <= 1000000000000000)) && (1 <= row2)) && (row2 <= 1000000000000000))"); }
    if !(((((1i64 <= col1) && (col1 <= 1000000000000000i64)) && (1i64 <= col2)) && (col2 <= 1000000000000000i64))) { panic!("{}", "pruv: requires violated: crate::range_of: ((((1 <= col1) && (col1 <= 1000000000000000)) && (1 <= col2)) && (col2 <= 1000000000000000))"); }
    range_of__pruv_body(row1, row2, col1, col2)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_3_put__pruv_body(out: &mut [i64], k: i64, f: i64, t: i64, r1: i64, r2: i64, c1: i64, c2: i64) -> i64 {
    if (((6i64 * k) + 5i64) < (out.len() as i64)) {
        { let pruv_i: i64 = (6i64 * k); let pruv_x: i64 = f; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((6i64 * k) + 1i64); let pruv_x: i64 = t; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((6i64 * k) + 2i64); let pruv_x: i64 = r1; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((6i64 * k) + 3i64); let pruv_x: i64 = r2; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((6i64 * k) + 4i64); let pruv_x: i64 = c1; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
        { let pruv_i: i64 = ((6i64 * k) + 5i64); let pruv_x: i64 = c2; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
    }
    return (k + 1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
fn pruv_m_f_1_11_chunks_into__pruv_body(rows: &[i64], col1s: &[i64], col2s: &[i64], lens: &[i64], header: i64, max: i64, out: &mut [i64]) -> i64 {
    let n: i64 = (rows.len() as i64);
    if ((((col1s.len() as i64) != n) || ((col2s.len() as i64) != n)) || ((lens.len() as i64) != n)) {
        return (-1i64);
    }
    let mut k: i64 = 0i64;
    let mut active: i64 = 0i64;
    let mut f: i64 = 0i64;
    let mut last: i64 = 0i64;
    let mut r1: i64 = 0i64;
    let mut r2: i64 = 0i64;
    let mut c1: i64 = 0i64;
    let mut c2: i64 = 0i64;
    let mut size: i64 = header;
    let mut j: i64 = 0i64;
    while (j < n) {
        let row: i64 = (unsafe { *rows.get_unchecked((j) as usize) });
        let a: i64 = (unsafe { *col1s.get_unchecked((j) as usize) });
        let b: i64 = (unsafe { *col2s.get_unchecked((j) as usize) });
        let u: i64 = (unsafe { *lens.get_unchecked((j) as usize) });
        if ((((row < 1i64) || (row > 1000000000000000i64)) || (a < 1i64)) || (a > 1000000000000000i64)) {
            return (-1i64);
        }
        if ((((b < 1i64) || (b > 1000000000000000i64)) || (u < 0i64)) || (u > 1099511627776i64)) {
            return (-1i64);
        }
        if ((active == 1i64) && ((((size + u) + 1i64) > max) || ((row - last) > 50i64))) {
            k = pruv_m_f_1_3_put__pruv_body(&mut *out, k, f, (j - 1i64), r1, r2, c1, c2);
            active = 0i64;
            size = header;
        }
        if (active == 0i64) {
            f = j;
            r1 = row;
            r2 = row;
            c1 = a;
            c2 = b;
            active = 1i64;
        } else {
            if (row < r1) {
                r1 = row;
            }
            if (row > r2) {
                r2 = row;
            }
            if (a < c1) {
                c1 = a;
            }
            if (b > c2) {
                c2 = b;
            }
        }
        last = row;
        size = ((size + u) + 1i64);
        j = (j + 1i64);
    }
    if (active == 1i64) {
        k = pruv_m_f_1_3_put__pruv_body(&mut *out, k, f, (n - 1i64), r1, r2, c1, c2);
    }
    return k;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn sheet_groups__pruv_body(rows: &[i64], col1s: &[i64], col2s: &[i64], lens: &[i64], header: i64, max: i64) -> ::std::vec::Vec<i64> {
    let mut none: [i64; 0] = { let pruv_v: i64 = 0i64; [pruv_v; 0] };
    let k: i64 = pruv_m_f_1_11_chunks_into__pruv_body(rows, col1s, col2s, lens, header, max, &mut none);
    if (k < 0i64) {
        let bad: ::std::vec::Vec<i64> = { let pruv_n: i64 = 1i64; let pruv_v: i64 = (-1i64); vec![pruv_v; pruv_n as usize] };
        return bad;
    }
    let mut out: ::std::vec::Vec<i64> = { let pruv_n: i64 = (6i64 * k); let pruv_v: i64 = 0i64; vec![pruv_v; pruv_n as usize] };
    let filled: i64 = pruv_m_f_1_11_chunks_into__pruv_body(rows, col1s, col2s, lens, header, max, &mut out);
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn sheet_groups(rows: &[i64], col1s: &[i64], col2s: &[i64], lens: &[i64], header: i64, max: i64) -> ::std::vec::Vec<i64> {
    let pruv_big_0 = (rows.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (col1s.len() as u64) > (1u64 << 40);
    let pruv_big_2 = (col2s.len() as u64) > (1u64 << 40);
    let pruv_big_3 = (lens.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(rows: usize, pruv_big_0: bool, col1s: usize, pruv_big_1: bool, col2s: usize, pruv_big_2: bool, lens: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (array length)", rows) } if pruv_big_1 { panic!("pruv: invalid representation: {} (array length)", col1s) } if pruv_big_2 { panic!("pruv: invalid representation: {} (array length)", col2s) } panic!("pruv: invalid representation: {} (array length)", lens) }
    if pruv_big_0 | pruv_big_1 | pruv_big_2 | pruv_big_3 { pruv_len_slow(rows.len(), pruv_big_0, col1s.len(), pruv_big_1, col2s.len(), pruv_big_2, lens.len()) }
    if !(((0i64 <= header) && (header <= 1099511627776i64))) { panic!("{}", "pruv: requires violated: crate::sheet_groups: ((0 <= header) && (header <= 1099511627776))"); }
    if !(((1i64 <= max) && (max <= 1099511627776i64))) { panic!("{}", "pruv: requires violated: crate::sheet_groups: ((1 <= max) && (max <= 1099511627776))"); }
    if !(((rows.len() as i64) <= 100000000000i64)) { panic!("{}", "pruv: requires violated: crate::sheet_groups: (len(rows) <= 100000000000)"); }
    sheet_groups__pruv_body(rows, col1s, col2s, lens, header, max)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn render_rows__pruv_body(s: &str, plan: &[i64], row: i64) -> ::std::option::Option<::std::vec::Vec<RenderedRow>> {
    let mut head: ::std::string::String = pruv_g6_string_from("\u{d589} ");
    { let pruv_x: i64 = row; let mut pruv_v: u64 = pruv_x.unsigned_abs(); let mut pruv_b: [u8; 20] = [b'0'; 20]; let mut pruv_k: usize = 20; loop { pruv_k -= 1; pruv_b[pruv_k] = b'0' + (pruv_v % 10) as u8; pruv_v /= 10; if pruv_v == 0 { break; } } if pruv_x < 0 { head.push('-'); } head.push_str(unsafe { ::std::str::from_utf8_unchecked(&pruv_b[pruv_k..]) }); }
    head.push_str(": ");
    let mut out: ::std::vec::Vec<RenderedRow> = pruv_g6_vec_new__n16_1_11_RenderedRow_0();
    let mut k: i64 = 0i64;
    while ((k + 3i64) <= (plan.len() as i64)) {
        let n: i64 = (unsafe { *plan.get_unchecked(((k + 2i64)) as usize) });
        if ((n < 0i64) || (n > ((((plan.len() as i64) - k) - 3i64) / 3i64))) {
            return None::<::std::vec::Vec<RenderedRow>>;
        }
        let mut text: ::std::string::String = pruv_g6_string_from(&head);
        for q in 0i64..n {
            let p: i64 = ((k + 3i64) + (3i64 * q));
            let col: i64 = (unsafe { *plan.get_unchecked((p) as usize) });
            let a: i64 = (unsafe { *plan.get_unchecked(((p + 1i64)) as usize) });
            let b: i64 = (unsafe { *plan.get_unchecked(((p + 2i64)) as usize) });
            if ((text.len() as i64) > 1099511627761i64) {
                return None::<::std::vec::Vec<RenderedRow>>;
            }
            if (q > 0i64) {
                text.push_str(" | ");
            }
            if ((col > 0i64) && (col <= 1000000000000000i64)) {
                text.push_str(&pruv_m_f_1_11_col_letters__pruv_body(col));
                text.push_str("=");
            }
            if ((((((a < 0i64) || (b < a)) || (b > (s.len() as i64))) || (!pruv_str_boundary(s, a))) || (!pruv_str_boundary(s, b))) || ((((text.len() as i64) + b) - a) > 1099511627776i64)) {
                return None::<::std::vec::Vec<RenderedRow>>;
            }
            text.push_str(unsafe { (s).get_unchecked(((a) as usize)..((b) as usize)) });
        }
        out.push((RenderedRow { col1: (unsafe { *plan.get_unchecked((k) as usize) }), col2: (unsafe { *plan.get_unchecked(((k + 1i64)) as usize) }), text: text }));
        k = ((k + 3i64) + (3i64 * n));
    }
    return Some::<::std::vec::Vec<RenderedRow>>(out);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn render_rows(s: &str, plan: &[i64], row: i64) -> ::std::option::Option<::std::vec::Vec<RenderedRow>> {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (plan.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize, pruv_big_0: bool, plan: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", s) } panic!("pruv: invalid representation: {} (array length)", plan) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(s.len(), pruv_big_0, plan.len()) }
    if !(((1i64 <= row) && (row <= 1000000000000000i64))) { panic!("{}", "pruv: requires violated: crate::render_rows: ((1 <= row) && (row <= 1000000000000000))"); }
    render_rows__pruv_body(s, plan, row)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn sheet_header__pruv_body(name: &str) -> ::std::string::String {
    let mut s: ::std::string::String = pruv_g6_string_from("[\u{c2dc}\u{d2b8}: ");
    s.push_str(name);
    return { let mut pruv_s: ::std::string::String = s; pruv_s.push_str("]\u{a}"); pruv_s };
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
pub fn sheet_header(name: &str) -> ::std::string::String {
    let pruv_big_0 = (name.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(name: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", name) }
    if pruv_big_0 { pruv_len_slow(name.len()) }
    if !(((name.len() as i64) <= 1099511627765i64)) { panic!("{}", "pruv: requires violated: crate::sheet_header: (len(name) <= 1099511627765)"); }
    sheet_header__pruv_body(name)
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_10_sheet_text__pruv_body(header: &str, texts: &::std::vec::Vec<::std::string::String>, first: i64, last: i64) -> ::std::option::Option<::std::string::String> {
    let mut s: ::std::string::String = pruv_g6_string_from(header);
    for i in first..(last + 1i64) {
        if (((s.len() as i64) + ((match (unsafe { (texts).get_unchecked((i) as usize) }.as_str()) { pruv_e => { if (pruv_e.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (str length)", pruv_e.len()); } pruv_e } }).len() as i64)) >= 1099511627776i64) {
            return None::<::std::string::String>;
        }
        if (i > first) {
            s.push_str("\u{a}");
        }
        s.push_str((match (unsafe { (texts).get_unchecked((i) as usize) }.as_str()) { pruv_e => { if (pruv_e.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (str length)", pruv_e.len()); } pruv_e } }));
    }
    return Some::<::std::string::String>(s);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn render_chunks__pruv_body(header: &str, texts: &::std::vec::Vec<::std::string::String>, plan: &[i64]) -> ::std::option::Option<::std::vec::Vec<Chunk>> {
    if (((plan.len() as i64) % 6i64) != 0i64) {
        return None::<::std::vec::Vec<Chunk>>;
    }
    let mut out: ::std::vec::Vec<Chunk> = ::std::vec::Vec::<Chunk>::with_capacity((((plan.len() as i64) / 6i64) as usize));
    for i in 0i64..((plan.len() as i64) / 6i64) {
        let k: i64 = (i * 6i64);
        let first: i64 = (unsafe { *plan.get_unchecked((k) as usize) });
        let last: i64 = (unsafe { *plan.get_unchecked(((k + 1i64)) as usize) });
        if (((first < 0i64) || (first > last)) || (last >= (texts.len() as i64))) {
            return None::<::std::vec::Vec<Chunk>>;
        }
        let a: i64 = (unsafe { *plan.get_unchecked(((k + 2i64)) as usize) });
        let b: i64 = (unsafe { *plan.get_unchecked(((k + 3i64)) as usize) });
        let c: i64 = (unsafe { *plan.get_unchecked(((k + 4i64)) as usize) });
        let d: i64 = (unsafe { *plan.get_unchecked(((k + 5i64)) as usize) });
        if ((((((((a < 1i64) || (b < 1i64)) || (c < 1i64)) || (d < 1i64)) || (a > 1000000000000000i64)) || (b > 1000000000000000i64)) || (c > 1000000000000000i64)) || (d > 1000000000000000i64)) {
            return None::<::std::vec::Vec<Chunk>>;
        }
        match pruv_m_f_1_10_sheet_text__pruv_body(header, texts, first, last) {
            None => {
                return None::<::std::vec::Vec<Chunk>>;
            }
            Some(text) => {
                out.push((Chunk { label: pruv_g6_string_from(&range_of__pruv_body(a, b, c, d)), row1: a, row2: b, col1: c, col2: d, text: text }));
            }
        }
    }
    return Some::<::std::vec::Vec<Chunk>>(out);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn render_chunks(header: &str, texts: &::std::vec::Vec<::std::string::String>, plan: &[i64]) -> ::std::option::Option<::std::vec::Vec<Chunk>> {
    let pruv_big_0 = (header.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (plan.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(header: usize, pruv_big_0: bool, plan: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", header) } panic!("pruv: invalid representation: {} (array length)", plan) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(header.len(), pruv_big_0, plan.len()) }
    if (texts.len() as u64) > (1u64 << 40) { panic!("pruv: invalid representation: {} (array length)", texts.len()); }
    render_chunks__pruv_body(header, texts, plan)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
