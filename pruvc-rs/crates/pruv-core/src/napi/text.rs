//! Text and byte conversions emitted into generated Node glue.

impl super::Emitter<'_> {
    pub(super) fn pruv_text(&mut self) {
        if self.emitted.insert("#pruv_text".into()) {
            self.records.push_str(PRUV_TEXT);
        }
    }

    pub(super) fn input_text(&mut self) {
        self.pruv_text();
        if self.emitted.insert("#input_text".into()) {
            self.records.push_str(INPUT_TEXT);
        }
    }

    /// Owned and borrowed strings, and string arrays, arrive as PruvText. False leaves `ty` to the caller.
    pub(super) fn text_param(
        &mut self,
        ty: &str,
        n: &str,
        params: &mut Vec<String>,
        bindings: &mut String,
        args: &mut Vec<String>,
    ) -> bool {
        use std::fmt::Write as _;
        let (ts, js, expr) = match ty.trim_start_matches('&') {
            "str" | "::std::string::String" => ("string", "PruvText", format!("{n}.0")),
            "Vec<::std::string::String>" => {
                ("string[]", "Vec<PruvText>", format!("pruv_texts({n})"))
            }
            _ => return false,
        };
        self.pruv_text();
        params.push(format!(r#"#[napi(ts_arg_type = "{ts}")] {n}: {js}"#));
        writeln!(bindings, "        let {n} = {expr};").unwrap();
        args.push(if ty.starts_with('&') {
            format!("&{n}")
        } else {
            n.to_string()
        });
        true
    }
}

// Owned string inputs. Node's UTF-8 getter walks the string twice (length, then
// copy). A crate that sets cfg(pruv_simdutf) and depends on simdutf copies the
// UTF-16 units once and converts them with SIMD instead. Lone surrogates become
// U+FFFD as in Node. Any failure retries napi-rs, keeping its diagnostics.
pub(super) const PRUV_TEXT: &str = r#"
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
"#;

// Borrow synchronous str inputs only for the call (64 inline bytes hold a UUID). Workers and String arguments retain ownership.
const INPUT_TEXT: &str = r#"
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
"#;

/// A mapped type carrying PruvNodeBytes spells its TypeScript name (`Buffer`) out.
pub(super) fn node_bytes(js: &str) -> bool {
    js.contains("PruvNodeBytes") || js.contains("PruvNodeView")
}

// After conversion, check every rooted view before creating slices for the synchronous callback.
pub(super) const TYPED_VIEW: &str = r#"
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
"#;

// Owned bytes are copied while their argument converts, so no pointer into a JS
// buffer is held while a later getter can detach it. The module path keeps the
// TypeScript name `Uint8Array`.
pub(super) const BYTE_INPUT: &str = r#"
    pub mod pruv_input {
        pub struct Uint8Array(pub Vec<u8>);

        impl napi::bindgen_prelude::TypeName for Uint8Array {
            fn type_name() -> &'static str { "Uint8Array" }
            fn value_type() -> napi::ValueType { napi::ValueType::Object }
        }

        impl napi::bindgen_prelude::FromNapiValue for Uint8Array {
            unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
                let arg = unsafe { <napi::bindgen_prelude::Unknown as napi::bindgen_prelude::FromNapiValue>::from_napi_value(env, value)? };
                let (data, len) = super::typed_view::<u8>(arg, napi::sys::TypedarrayType::uint8_array, "expected a non-shared Uint8Array")?;
                Ok(Self(unsafe { std::slice::from_raw_parts(data, len) }.to_vec()))
            }
        }
    }
"#;

// Owned bytes cross as a Node-owned copy. An external Buffer frees its Rust
// storage only after GC and a later event-loop turn, so a synchronous loop
// over many results would hold all of them until the loop returns.
pub(super) const NODE_BYTES: &str = r#"
    pub struct PruvNodeBytes(pub Vec<u8>);

    impl napi::bindgen_prelude::TypeName for PruvNodeBytes {
        fn type_name() -> &'static str { "Buffer" }
        fn value_type() -> napi::ValueType { napi::ValueType::Object }
    }

    impl napi::bindgen_prelude::ToNapiValue for PruvNodeBytes {
        unsafe fn to_napi_value(env: napi::sys::napi_env, value: Self) -> napi::Result<napi::sys::napi_value> {
            buffer_copy(env, &value.0)
        }
    }

    fn buffer_copy(env: napi::sys::napi_env, bytes: &[u8]) -> napi::Result<napi::sys::napi_value> {
        let mut out = std::ptr::null_mut();
        let mut data = std::ptr::null_mut();
        napi::check_status!(unsafe {
            napi::sys::napi_create_buffer_copy(env, bytes.len(), bytes.as_ptr().cast(), &mut data, &mut out)
        })?;
        Ok(out)
    }

    /// A Buffer already made from borrowed bytes on the JS thread.
    pub struct PruvNodeView(napi::sys::napi_value);

    impl PruvNodeView {
        #[allow(dead_code)]
        fn copy(env: &napi::Env, bytes: &[u8]) -> napi::Result<Self> {
            buffer_copy(env.raw(), bytes).map(Self)
        }
    }

    impl napi::bindgen_prelude::TypeName for PruvNodeView {
        fn type_name() -> &'static str { "Buffer" }
        fn value_type() -> napi::ValueType { napi::ValueType::Object }
    }

    impl napi::bindgen_prelude::ToNapiValue for PruvNodeView {
        unsafe fn to_napi_value(_: napi::sys::napi_env, value: Self) -> napi::Result<napi::sys::napi_value> {
            Ok(value.0)
        }
    }

    impl napi::bindgen_prelude::FromNapiValue for PruvNodeBytes {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            let buffer = unsafe { <napi::bindgen_prelude::Buffer as napi::bindgen_prelude::FromNapiValue>::from_napi_value(env, value)? };
            Ok(Self(buffer.to_vec()))
        }
    }
"#;
