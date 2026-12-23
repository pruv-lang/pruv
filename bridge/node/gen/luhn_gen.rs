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
fn pruv_m_f_1_10_luhn_value__pruv_body(u: i64, dbl: bool) -> i64 {
    let mut v: i64 = (u - 48i64);
    if dbl {
        v = (v * 2i64);
        if (v > 9i64) {
            v = (v - 9i64);
        }
    }
    return v;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn luhn__pruv_body(s: &str) -> bool {
    let n: i64 = (s.len() as i64);
    let mut i: i64 = 0i64;
    let mut k: i64 = 0i64;
    let mut even: i64 = 0i64;
    let mut odd: i64 = 0i64;
    while (i < n) {
        let x: i64 = ((unsafe { *s.as_bytes().get_unchecked((i) as usize) }) as i64);
        if (x < 128i64) {
            even = (even + pruv_m_f_1_10_luhn_value__pruv_body(x, ((k % 2i64) == 0i64)));
            odd = (odd + pruv_m_f_1_10_luhn_value__pruv_body(x, ((k % 2i64) == 1i64)));
            k = (k + 1i64);
            i = (i + 1i64);
        } else {
            if ((x < 224i64) && ((i + 1i64) < n)) {
                let u: i64 = (((x % 32i64) * 64i64) + (((unsafe { *s.as_bytes().get_unchecked(((i + 1i64)) as usize) }) as i64) % 64i64));
                even = (even + pruv_m_f_1_10_luhn_value__pruv_body(u, ((k % 2i64) == 0i64)));
                odd = (odd + pruv_m_f_1_10_luhn_value__pruv_body(u, ((k % 2i64) == 1i64)));
                k = (k + 1i64);
                i = (i + 2i64);
            } else {
                if ((x < 240i64) && ((i + 2i64) < n)) {
                    let u: i64 = ((((x % 16i64) * 4096i64) + ((((unsafe { *s.as_bytes().get_unchecked(((i + 1i64)) as usize) }) as i64) % 64i64) * 64i64)) + (((unsafe { *s.as_bytes().get_unchecked(((i + 2i64)) as usize) }) as i64) % 64i64));
                    even = (even + pruv_m_f_1_10_luhn_value__pruv_body(u, ((k % 2i64) == 0i64)));
                    odd = (odd + pruv_m_f_1_10_luhn_value__pruv_body(u, ((k % 2i64) == 1i64)));
                    k = (k + 1i64);
                    i = (i + 3i64);
                } else {
                    if ((x >= 240i64) && ((i + 3i64) < n)) {
                        let c: i64 = ((((((x % 8i64) * 262144i64) + ((((unsafe { *s.as_bytes().get_unchecked(((i + 1i64)) as usize) }) as i64) % 64i64) * 4096i64)) + ((((unsafe { *s.as_bytes().get_unchecked(((i + 2i64)) as usize) }) as i64) % 64i64) * 64i64)) + (((unsafe { *s.as_bytes().get_unchecked(((i + 3i64)) as usize) }) as i64) % 64i64)) - 65536i64);
                        let mut hi: i64 = 55296i64;
                        let mut lo: i64 = 56320i64;
                        if ((0i64 <= c) && (c < 1048576i64)) {
                            hi = (55296i64 + (c / 1024i64));
                            lo = (56320i64 + (c % 1024i64));
                        }
                        even = (even + pruv_m_f_1_10_luhn_value__pruv_body(hi, ((k % 2i64) == 0i64)));
                        odd = (odd + pruv_m_f_1_10_luhn_value__pruv_body(hi, ((k % 2i64) == 1i64)));
                        even = (even + pruv_m_f_1_10_luhn_value__pruv_body(lo, ((k % 2i64) == 1i64)));
                        odd = (odd + pruv_m_f_1_10_luhn_value__pruv_body(lo, ((k % 2i64) == 0i64)));
                        k = (k + 2i64);
                        i = (i + 4i64);
                    } else {
                        i = n;
                        break;
                    }
                }
            }
        }
    }
    let mut sum: i64 = odd;
    if ((k % 2i64) == 0i64) {
        sum = even;
    }
    if (sum < 0i64) {
        sum = (-sum);
    }
    return ((sum % 10i64) == 0i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn luhn(s: &str) -> bool {
    let pruv_big_0 = (s.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(s: usize) -> ! { panic!("pruv: invalid representation: {} (str length)", s) }
    if pruv_big_0 { pruv_len_slow(s.len()) }
    if !(((s.len() as i64) <= 10000000000i64)) { panic!("{}", "pruv: requires violated: crate::luhn: (len(s) <= 10000000000)"); }
    luhn__pruv_body(s)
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
    #[napi(js_name = "luhn")]
    pub fn export_luhn(#[napi(ts_arg_type = "string")] a0: InputText) -> napi::Result<bool> {
        let answer = checked(|| super::pruv_impl::luhn(a0.as_str()))?;
        Ok(answer)
    }
}
