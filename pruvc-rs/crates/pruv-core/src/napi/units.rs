//! R-7-9k: a synchronous read-only `[u16]` parameter also accepts a JS string.

/// The wrapper parameter for a slice input `n`, and the binding prefix that
/// reads a JS string's units before the array and typed-array cases.
pub(super) fn param(
    emitter: &mut super::Emitter<'_>,
    n: &str,
    item: &str,
    js: &str,
    borrow: bool,
    plain: &str,
) -> (String, String) {
    if !(borrow && item == "u16") {
        let param = format!(r#"#[napi(ts_arg_type = "number[] | {js}")] {n}: Numbers<'_, {item}>"#);
        return (param, String::new());
    }
    if emitter.emitted.insert("#input_units".into()) {
        emitter.records.push_str(INPUT_UNITS);
    }
    (
        format!(r#"#[napi(ts_arg_type = "string | number[] | {js}")] {n}: Units<'_>"#),
        format!("if let Some(ref values) = {n}.text {{\n            {plain}\n        }} else "),
    )
}

// The string's UTF-16 code units are copied as they are (lone surrogates kept)
// into a per-thread scratch vector. Non-strings keep the Numbers conversion.
// The vector returns to the slot after the call unless it exceeds 1 MiB (2^19 units).
const INPUT_UNITS: &str = r#"
    const KEPT_UNITS: usize = 1 << 19;
    thread_local! { static UNITS: std::cell::Cell<Vec<u16>> = const { std::cell::Cell::new(Vec::new()) }; }

    pub struct Units<'a> {
        text: Option<Vec<u16>>,
        arg: napi::bindgen_prelude::Unknown<'a>,
        array: Option<Vec<u16>>,
    }

    impl<'a> napi::bindgen_prelude::FromNapiValue for Units<'a> {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            use napi::{bindgen_prelude::Unknown, sys};
            let mut kind = 0;
            napi::check_status!(unsafe { sys::napi_typeof(env, value, &mut kind) })?;
            if kind != sys::ValueType::napi_string {
                let n = unsafe { Numbers::<u16>::from_napi_value(env, value)? };
                return Ok(Self { text: None, arg: n.arg, array: n.array });
            }
            let mut len = 0;
            napi::check_status!(unsafe {
                sys::napi_get_value_string_utf16(env, value, std::ptr::null_mut(), 0, &mut len)
            })?;
            // A second string argument of the same call finds the slot empty.
            let mut text = UNITS.take();
            text.clear();
            text.try_reserve_exact(len + 1)
                .map_err(|_| napi::Error::new(napi::Status::GenericFailure, "string too large"))?;
            let mut written = 0;
            let status = unsafe {
                sys::napi_get_value_string_utf16(env, value, text.as_mut_ptr(), len + 1, &mut written)
            };
            if status != sys::Status::napi_ok || written != len {
                if text.capacity() <= KEPT_UNITS {
                    UNITS.set(text);
                }
                napi::check_status!(status)?;
                return Err(napi::Error::new(napi::Status::GenericFailure, "string changed while reading"));
            }
            // SAFETY: Node wrote exactly `len` code units (and a NUL after them).
            unsafe { text.set_len(len) };
            let arg = unsafe { Unknown::from_napi_value(env, value)? };
            Ok(Self { text: Some(text), arg, array: None })
        }
    }

    impl Drop for Units<'_> {
        fn drop(&mut self) {
            if let Some(text) = self.text.take().filter(|t| t.capacity() <= KEPT_UNITS) {
                UNITS.set(text);
            }
        }
    }
"#;
