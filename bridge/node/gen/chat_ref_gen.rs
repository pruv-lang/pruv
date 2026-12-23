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
fn pruv_g6_string_to_str(s: &::std::string::String) -> ::std::string::String {
    let pruv_r: ::std::string::String = s.clone();
    pruv_r
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_5_space__pruv_body(s: &str, i: i64) -> i64 {
    let b: i64 = ((unsafe { *s.as_bytes().get_unchecked((i) as usize) }) as i64);
    if ((b == 10i64) || (b == 13i64)) {
        return 2i64;
    }
    if ((((b == 9i64) || (b == 11i64)) || (b == 12i64)) || (b == 32i64)) {
        return 1i64;
    }
    if ((i + 1i64) >= (s.len() as i64)) {
        return 0i64;
    }
    let c: i64 = ((unsafe { *s.as_bytes().get_unchecked(((i + 1i64)) as usize) }) as i64);
    if ((b == 194i64) && (c == 160i64)) {
        return 1i64;
    }
    if ((i + 2i64) >= (s.len() as i64)) {
        return 0i64;
    }
    let d: i64 = ((unsafe { *s.as_bytes().get_unchecked(((i + 2i64)) as usize) }) as i64);
    if (((b == 225i64) && (c == 154i64)) && (d == 128i64)) {
        return 1i64;
    }
    if (((b == 226i64) && (c == 128i64)) && (((((128i64 <= d) && (d <= 138i64)) || (d == 168i64)) || (d == 169i64)) || (d == 175i64))) {
        return 1i64;
    }
    if (((b == 226i64) && (c == 129i64)) && (d == 159i64)) {
        return 1i64;
    }
    if (((b == 227i64) && (c == 128i64)) && (d == 128i64)) {
        return 1i64;
    }
    if (((b == 239i64) && (c == 187i64)) && (d == 191i64)) {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn pruv_m_f_1_4_next__pruv_body(s: &str, i: i64) -> i64 {
    let mut j: i64 = (i + 1i64);
    while ((j < (s.len() as i64)) && (!pruv_str_boundary(s, j))) {
        j = (j + 1i64);
    }
    return j;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline(always)]
fn chat_ref_text__pruv_body(title: &str, id: &str) -> ::std::string::String {
    let mut out: ::std::string::String = pruv_g6_string_new();
    out.push_str("@[");
    let mut run: i64 = 0i64;
    let mut nl: bool = false;
    let mut i: i64 = 0i64;
    while (i < (title.len() as i64)) {
        let j: i64 = pruv_m_f_1_4_next__pruv_body(title, i);
        let k: i64 = pruv_m_f_1_5_space__pruv_body(title, i);
        if (k > 0i64) {
            if (k == 2i64) {
                nl = true;
            }
        } else {
            if (run < i) {
                if nl {
                    out.push_str(" ");
                } else {
                    let gap: ::std::string::String = { let pruv_s: &str = title; let pruv_lo: i64 = run; let pruv_hi: i64 = i; ::std::string::String::from(unsafe { pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }) };
                    out.push_str(&gap);
                }
            }
            let b: i64 = ((unsafe { *title.as_bytes().get_unchecked((i) as usize) }) as i64);
            if (((b == 92i64) || (b == 91i64)) || (b == 93i64)) {
                out.push_str("\u{5c}");
            }
            let piece: ::std::string::String = { let pruv_s: &str = title; let pruv_lo: i64 = i; let pruv_hi: i64 = j; ::std::string::String::from(unsafe { pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }) };
            out.push_str(&piece);
            run = j;
            nl = false;
        }
        i = j;
    }
    if (run < i) {
        if nl {
            out.push_str(" ");
        } else {
            let gap: ::std::string::String = { let pruv_s: &str = title; let pruv_lo: i64 = run; let pruv_hi: i64 = i; ::std::string::String::from(unsafe { pruv_s.get_unchecked((pruv_lo as usize)..(pruv_hi as usize)) }) };
            out.push_str(&gap);
        }
    }
    out.push_str("](chat:");
    out.push_str(id);
    out.push_str(")");
    return pruv_g6_string_to_str(&out);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow, unused_assignments, unused_comparisons)]
#[inline]
pub fn chat_ref_text(title: &str, id: &str) -> ::std::string::String {
    let pruv_big_0 = (title.len() as u64) > (1u64 << 40);
    let pruv_big_1 = (id.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(title: usize, pruv_big_0: bool, id: usize) -> ! { if pruv_big_0 { panic!("pruv: invalid representation: {} (str length)", title) } panic!("pruv: invalid representation: {} (str length)", id) }
    if pruv_big_0 | pruv_big_1 { pruv_len_slow(title.len(), pruv_big_0, id.len()) }
    if !(((title.len() as i64) <= 100000000000i64)) { panic!("{}", "pruv: requires violated: crate::chat_ref_text: (len(title) <= 100000000000)"); }
    if !(((id.len() as i64) <= 100000000000i64)) { panic!("{}", "pruv: requires violated: crate::chat_ref_text: (len(id) <= 100000000000)"); }
    chat_ref_text__pruv_body(title, id)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;

#[cfg(not(panic = "unwind"))]
compile_error!("Pruv Node-API requires panic = 'unwind' for checked entry contracts");
#[allow(non_snake_case, non_camel_case_types, unused_imports)]
mod pruv_node {
    use napi_derive::napi;
    use napi::bindgen_prelude::{Buffer, Uint8Array};

    #[allow(dead_code)]
    fn integer(n: f64, lo: f64, hi: f64) -> napi::Result<f64> {
        // Both bounds are within JS's safe integers. An i64 round trip
        // rejects fractions and NaN without calling the Windows CRT trunc.
        if n < lo || n > hi || n as i64 as f64 != n {
            return Err(napi::Error::new(napi::Status::InvalidArg, "expected a safe integer in range"));
        }
        Ok(n)
    }

    fn checked<T>(call: impl FnOnce() -> T) -> napi::Result<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).map_err(entry_error)
    }

    // Share panic conversion across entries regardless of closure and result type.
    #[cold]
    #[inline(never)]
    fn entry_error(p: Box<dyn std::any::Any + Send>) -> napi::Error {
        let msg = p.downcast_ref::<String>().map(String::as_str)
            .or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("Pruv entry failed");
        let status = if msg.starts_with("pruv: requires") || msg.starts_with("pruv: invalid representation") {
            napi::Status::InvalidArg
        } else {
            napi::Status::GenericFailure
        };
        napi::Error::new(status, msg.to_owned())
    }

    #[repr(transparent)]
    pub struct PruvText(pub String);

    #[allow(unexpected_cfgs)]
    pub fn pruv_text(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<String> {
        #[cfg(pruv_simdutf)]
        {
            use napi::sys::{napi_get_value_string_utf16, Status};
            let mut len = 0;
            if unsafe { napi_get_value_string_utf16(env, value, std::ptr::null_mut(), 0, &mut len) } == Status::napi_ok {
                if len == 0 {
                    return Ok(String::new());
                }
                // Short strings: units on the stack and one validating pass into
                // a len*3 buffer, so a short id costs one allocation like napi-rs.
                if len < 256 {
                    let mut buf = [0u16; 256];
                    let mut n = 0;
                    let status = unsafe { napi_get_value_string_utf16(env, value, buf.as_mut_ptr(), 256, &mut n) };
                    if status == Status::napi_ok && n == len {
                        let units = &buf[..n];
                        let mut bytes: Vec<u8> = Vec::with_capacity(n * 3);
                        let written = unsafe { simdutf::convert_utf16_to_utf8(units.as_ptr(), n, bytes.as_mut_ptr()) };
                        if written == 0 {
                            return Ok(String::from_utf16_lossy(units));
                        }
                        unsafe { bytes.set_len(written) };
                        return Ok(unsafe { String::from_utf8_unchecked(bytes) });
                    }
                }
                let mut units: Vec<u16> = Vec::with_capacity(len + 1);
                let mut n = 0;
                let status = unsafe { napi_get_value_string_utf16(env, value, units.as_mut_ptr(), len + 1, &mut n) };
                if status == Status::napi_ok && n == len {
                    unsafe { units.set_len(n) };
                    if !simdutf::validate_utf16(&units) {
                        return Ok(String::from_utf16_lossy(&units));
                    }
                    let size = simdutf::utf8_length_from_utf16(&units);
                    let mut bytes: Vec<u8> = Vec::with_capacity(size);
                    let written = unsafe { simdutf::convert_valid_utf16_to_utf8(units.as_ptr(), n, bytes.as_mut_ptr()) };
                    if written == size {
                        unsafe { bytes.set_len(size) };
                        return Ok(unsafe { String::from_utf8_unchecked(bytes) });
                    }
                }
            }
        }
        unsafe { <String as napi::bindgen_prelude::FromNapiValue>::from_napi_value(env, value) }
    }

    impl napi::bindgen_prelude::FromNapiValue for PruvText {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            pruv_text(env, value).map(Self)
        }
    }

    impl napi::bindgen_prelude::TypeName for PruvText {
        fn type_name() -> &'static str { "String" }
        fn value_type() -> napi::ValueType { napi::ValueType::String }
    }

    #[allow(dead_code)]
    pub fn pruv_texts(items: Vec<PruvText>) -> Vec<String> {
        items.into_iter().map(|t| t.0).collect()
    }

    pub struct InputText(TextStorage);
    enum TextStorage {
        Short([u8; 64], u8),
        Long(String),
    }

    impl napi::bindgen_prelude::FromNapiValue for InputText {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            let mut buf = [0; 64];
            let mut n = 0;
            let status = unsafe { napi::sys::napi_get_value_string_utf8(
                env, value, buf.as_mut_ptr().cast(), buf.len(), &mut n,
            ) };
            // Node reserves one byte for NUL and never splits a scalar.
            // If another four-byte scalar would fit, the read was complete.
            // Retry the same primitive (never its getter) on a possible
            // truncation or error, preserving napi-rs diagnostics.
            if status == napi::sys::Status::napi_ok && n <= buf.len() - 5 {
                Ok(Self(TextStorage::Short(buf, n as u8)))
            } else {
                pruv_text(env, value).map(|s| Self(TextStorage::Long(s)))
            }
        }
    }

    impl InputText {
        pub fn as_str(&self) -> &str {
            match &self.0 {
                // Only the initialized, complete UTF-8 bytes returned by Node.
                TextStorage::Short(buf, n) => unsafe { std::str::from_utf8_unchecked(&buf[..*n as usize]) },
                TextStorage::Long(s) => s,
            }
        }
    }
    #[napi(js_name = "chatRefText")]
    pub fn export_chat_ref_text(#[napi(ts_arg_type = "string")] a0: InputText, #[napi(ts_arg_type = "string")] a1: InputText) -> napi::Result<String> {
        let answer = checked(|| super::pruv_impl::chat_ref_text(a0.as_str(), a1.as_str()))?;
        Ok(answer)
    }
}
