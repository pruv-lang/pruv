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

#[allow(dead_code)]
#[inline(always)]
fn pruv_cidx_str(a: &str, i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a.as_bytes()[i as usize] as i128 } else { pruv_ud("array index out of range") } }
#[allow(dead_code)]
#[inline(always)]
fn pruv_cboundary(a: &str, i: i128) -> bool { i >= 0 && i <= (a.len() as i128) && a.is_char_boundary(i as usize) }

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn text_lines__pruv_body(s: &str, chars: i64) -> ::std::vec::Vec<i64> {
    let n: i64 = (s.len() as i64);
    let mut i: i64 = 0i64;
    let mut a: i64 = 0i64;
    let mut lu: i64 = 0i64;
    let mut count: i64 = 0i64;
    let mut keep: i64 = (-1i64);
    let mut used: i64 = 0i64;
    while (i < n) {
        let x: i64 = ((unsafe { *s.as_bytes().get_unchecked((i) as usize) }) as i64);
        if (x == 10i64) {
            let mut w: i64 = lu;
            if ((i > a) && (((unsafe { *s.as_bytes().get_unchecked(((i - 1i64)) as usize) }) as i64) == 13i64)) {
                w = (w - 1i64);
            }
            if (keep == (-1i64)) {
                used = ((used + w) + 1i64);
                if (used > chars) {
                    keep = count;
                }
            }
            count = (count + 1i64);
            a = (i + 1i64);
            lu = 0i64;
        } else {
            if ((x < 128i64) || ((192i64 <= x) && (x < 240i64))) {
                lu = (lu + 1i64);
            } else {
                if (x >= 240i64) {
                    lu = (lu + 2i64);
                }
            }
        }
        i = (i + 1i64);
    }
    let mut b: i64 = n;
    let mut w: i64 = lu;
    if ((n > a) && (((unsafe { *s.as_bytes().get_unchecked(((n - 1i64)) as usize) }) as i64) == 13i64)) {
        b = (n - 1i64);
        w = (lu - 1i64);
    }
    if (b > a) {
        if (keep == (-1i64)) {
            used = ((used + w) + 1i64);
            if (used > chars) {
                keep = count;
            }
        }
        count = (count + 1i64);
    }
    if (keep == (-1i64)) {
        keep = count;
    }
    let mut out: ::std::vec::Vec<i64> = { let pruv_n: i64 = 2i64; let pruv_v: i64 = 0i64; vec![pruv_v; pruv_n as usize] };
    { let pruv_i: i64 = 0i64; let pruv_x: i64 = count; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
    { let pruv_i: i64 = 1i64; let pruv_x: i64 = keep; unsafe { *out.get_unchecked_mut(pruv_i as usize) = pruv_x; } }
    return out;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn text_lines(s: &str, chars: i64) -> ::std::vec::Vec<i64> {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", s) }
    if pruv_big_0 { pruv_len_slow(s.len()) }
    if !(((s.len() as i64) <= 500000000000i64)) { panic!("{}", "pruv: requires violated: crate::text_lines: (len(s) <= 500000000000)"); }
    if !((((-1000000000000000i64) <= chars) && (chars <= 1000000000000000i64))) { panic!("{}", "pruv: requires violated: crate::text_lines: ((-1000000000000000 <= chars) && (chars <= 1000000000000000))"); }
    text_lines__pruv_body(s, chars)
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
    #[napi(js_name = "textLines")]
    pub fn export_text_lines(#[napi(ts_arg_type = "string")] a0: InputText, a1: f64) -> napi::Result<Vec<f64>> {
        let a1 = integer(a1, -9007199254740991.0, 9007199254740991.0)? as i64;
        let answer = checked(|| super::pruv_impl::text_lines(a0.as_str(), a1))?;
        Ok(answer.into_iter().map(|v| -> napi::Result<_> { Ok(integer(v as f64, -9007199254740991.0, 9007199254740991.0)?) }).collect::<napi::Result<Vec<_>>>()?)
    }
}
