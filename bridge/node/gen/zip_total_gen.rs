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

#[allow(dead_code)]
#[inline(always)]
fn pruv_cidx_u8(a: &[u8], i: i128) -> i128 { if i >= 0 && i < (a.len() as i128) { a[i as usize] as i128 } else { pruv_ud("array index out of range") } }

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_5_u16le__pruv_body(b: &[u8], at: i64) -> i64 {
    let x0: i64 = ((unsafe { *b.get_unchecked((at) as usize) }) as i64);
    let x1: i64 = ((unsafe { *b.get_unchecked(((at + 1i64)) as usize) }) as i64);
    return (x0 + (256i64 * x1));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_5_u32le__pruv_body(b: &[u8], at: i64) -> i64 {
    let x0: i64 = ((unsafe { *b.get_unchecked((at) as usize) }) as i64);
    let x1: i64 = ((unsafe { *b.get_unchecked(((at + 1i64)) as usize) }) as i64);
    let x2: i64 = ((unsafe { *b.get_unchecked(((at + 2i64)) as usize) }) as i64);
    let x3: i64 = ((unsafe { *b.get_unchecked(((at + 3i64)) as usize) }) as i64);
    return (((x0 + (256i64 * x1)) + (65536i64 * x2)) + (16777216i64 * x3));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_9_find_eocd__pruv_body(buf: &[u8]) -> i64 {
    let n: i64 = (buf.len() as i64);
    let mut min: i64 = ((n - 65535i64) - 22i64);
    if (min < 0i64) {
        min = 0i64;
    }
    let mut i: i64 = (n - 22i64);
    while (i >= min) {
        if (pruv_m_f_1_5_u32le__pruv_body(buf, i) == 101010256i64) {
            return i;
        }
        i = (i - 1i64);
    }
    return (-1i64);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn pruv_m_f_1_22_zip_uncompressed_total__pruv_body(buf: &[u8]) -> i64 {
    let n: i64 = (buf.len() as i64);
    let eocd: i64 = pruv_m_f_1_9_find_eocd__pruv_body(buf);
    if (eocd < 0i64) {
        return (-1i64);
    }
    let count: i64 = pruv_m_f_1_5_u16le__pruv_body(buf, (eocd + 10i64));
    let mut at: i64 = pruv_m_f_1_5_u32le__pruv_body(buf, (eocd + 16i64));
    if ((count == 65535i64) || (at == 4294967295i64)) {
        return (-2i64);
    }
    let mut total: i64 = 0i64;
    let mut k: i64 = 0i64;
    while (k < count) {
        if ((at + 46i64) > n) {
            return (-1i64);
        }
        if (pruv_m_f_1_5_u32le__pruv_body(buf, at) != 33639248i64) {
            return (-1i64);
        }
        let size: i64 = pruv_m_f_1_5_u32le__pruv_body(buf, (at + 24i64));
        if (size == 4294967295i64) {
            return (-2i64);
        }
        total = (total + size);
        at = ((((at + 46i64) + pruv_m_f_1_5_u16le__pruv_body(buf, (at + 28i64))) + pruv_m_f_1_5_u16le__pruv_body(buf, (at + 30i64))) + pruv_m_f_1_5_u16le__pruv_body(buf, (at + 32i64)));
        k = (k + 1i64);
    }
    return total;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
fn zip_size__pruv_body(data: &[u8]) -> ::std::option::Option<i64> {
    let n: i64 = pruv_m_f_1_22_zip_uncompressed_total__pruv_body(data);
    if (n == (-1i64)) {
        return None::<i64>;
    }
    return Some::<i64>(n);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn zip_size(data: &[u8]) -> ::std::option::Option<i64> {
    let pruv_big_0 = (data.len() as u64) > (1u64 << 40);
    #[cold] #[inline(never)] fn pruv_len_slow(data: usize) -> ! { panic!("pruv: invalid representation: {} (array length)", data) }
    if pruv_big_0 { pruv_len_slow(data.len()) }
    if !(((data.len() as i64) <= 1000000000000i64)) { panic!("{}", "pruv: requires violated: crate::zip_size: (len(data) <= 1000000000000)"); }
    zip_size__pruv_body(data)
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;

#[cfg(not(panic = "unwind"))]
compile_error!("Pruv Node-API requires panic = 'unwind' for checked entry contracts");
#[allow(non_snake_case, non_camel_case_types, unused_imports)]
mod pruv_node {
    use napi_derive::napi;
    use napi::bindgen_prelude::Buffer;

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

    // Share the Node validation sequence across arguments of the same element type.
    #[inline(never)]
    fn typed_view<T>(
        arg: napi::bindgen_prelude::Unknown<'_>,
        expected: napi::sys::napi_typedarray_type,
        reason: &'static str,
    ) -> napi::Result<(*mut T, usize)> {
        use napi::{JsValue, sys};
        let a = arg.value();
        let mut kind = 0;
        let mut len = 0;
        let mut data = std::ptr::null_mut();
        let mut buffer = std::ptr::null_mut();
        let mut offset = 0;
        let mut base = std::ptr::null_mut();
        let mut capacity = 0;
        let mut ordinary = false;
        let valid = unsafe {
            sys::napi_get_typedarray_info(a.env, a.value, &mut kind, &mut len, &mut data,
                &mut buffer, &mut offset) == sys::Status::napi_ok
                && kind == expected
                && sys::napi_is_arraybuffer(a.env, buffer, &mut ordinary) == sys::Status::napi_ok
                && ordinary
                // A detached byte view stays an empty one, as before.
                && (expected == sys::TypedarrayType::uint8_array || attached(a.env, buffer))
                && sys::napi_get_arraybuffer_info(a.env, buffer, &mut base, &mut capacity) == sys::Status::napi_ok
        };
        let invalid = || napi::Error::new(napi::Status::InvalidArg, reason);
        let width = std::mem::size_of::<T>();
        let bytes = len.checked_mul(width).ok_or_else(invalid)?;
        if !valid || bytes > isize::MAX as usize || offset % width != 0
            || offset > capacity || bytes > capacity - offset
        {
            return Err(invalid());
        }
        if len == 0 {
            return Ok((std::ptr::NonNull::<T>::dangling().as_ptr(), 0));
        }
        // napi_get_typedarray_info already includes the view's byte offset.
        let addr = data as usize;
        if data.is_null() || base.is_null() || addr % std::mem::align_of::<T>() != 0
            || (base as usize).checked_add(offset) != Some(addr) || addr.checked_add(bytes).is_none()
        {
            return Err(invalid());
        }
        Ok((data.cast(), len))
    }
    fn attached(_: napi::sys::napi_env, _: napi::sys::napi_value) -> bool { true }
    #[napi(js_name = "zipSize")]
    pub fn export_zip_size(#[napi(ts_arg_type = "Uint8Array")] a0: napi::bindgen_prelude::Unknown<'_>) -> napi::Result<Option<f64>> {
        let a0 = typed_view::<u8>(a0, napi::sys::TypedarrayType::uint8_array, "expected a non-shared Uint8Array")?;
        let answer = checked(|| super::pruv_impl::zip_size(unsafe { std::slice::from_raw_parts(a0.0, a0.1) }))?;
        Ok(answer.map(|v| -> napi::Result<_> { Ok(integer(v as f64, -9007199254740991.0, 9007199254740991.0)?) }).transpose()?)
    }
}
