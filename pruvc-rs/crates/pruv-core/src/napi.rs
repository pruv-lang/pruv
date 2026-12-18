//! Native Node-API wrappers for the Rust backend's checked public entry points.
//! Use the same concrete Rust header parser as wasm. Never call a private body:
//! checked entries implement the executable contract language, including budgets.
//! `--napi-owned-output` applies only to Rust results. Pass owned storage to
//! napi-rs 3.17.0 and let it handle hosts that disallow external buffers.
//! `--napi-external-string` requires napi-rs 3.17.0 with the napi10 feature.

use crate::ast::{Program, TypeDecl};
use crate::diagnostic::PruvError;
use crate::wasm::{parse_header, split_params, Header};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

const PRELUDE: &str = r#"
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
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).map_err(|p| {
            let msg = p.downcast_ref::<String>().map(String::as_str)
                .or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("Pruv entry failed");
            let status = if msg.starts_with("pruv: requires") || msg.starts_with("pruv: invalid representation") {
                napi::Status::InvalidArg
            } else {
                napi::Status::GenericFailure
            };
            napi::Error::new(status, msg.to_owned())
        })
    }
"#;

// One alarm per generated cache. Only its claiming environment touches
// the libuv handle. The cleanup hook stays registered through uv_close.
const OUTPUT_ALARM: &str = r#"
    mod output_alarm {
        use super::super::pruv_impl::pruv_proc_output::Alarm;
        use napi::sys;
        use std::{ffi::{c_void, c_char, c_int}, mem::MaybeUninit, ptr, sync::OnceLock, time::Duration};

        type Handle = *mut c_void;
        type Callback = unsafe extern "C" fn(Handle);
        struct Uv {
            init: unsafe extern "C" fn(*mut sys::uv_loop_s, Handle) -> c_int,
            update_time: unsafe extern "C" fn(*mut sys::uv_loop_s),
            start: unsafe extern "C" fn(Handle, Callback, u64, u64) -> c_int,
            unref: unsafe extern "C" fn(Handle),
            close: unsafe extern "C" fn(Handle, Callback),
        }

        // Use the host's libuv only. Missing symbols disable caching without
        // making the addon depend on a separate libuv or Windows import lib.
        unsafe fn symbol(name: *const c_char) -> Handle {
            #[cfg(windows)]
            unsafe {
                #[link(name = "kernel32")]
                unsafe extern "system" {
                    fn GetModuleHandleW(name: *const u16) -> Handle;
                    fn GetProcAddress(module: Handle, name: *const c_char) -> Handle;
                }
                GetProcAddress(GetModuleHandleW(ptr::null()), name)
            }
            #[cfg(unix)]
            unsafe {
                unsafe extern "C" { fn dlsym(lib: Handle, name: *const c_char) -> Handle; }
                let default = if cfg!(target_vendor = "apple") { (-2isize) as Handle } else { ptr::null_mut() };
                dlsym(default, name)
            }
            #[cfg(not(any(unix, windows)))]
            { ptr::null_mut() }
        }

        fn load() -> Option<Uv> {
            macro_rules! resolve {
                ($name:literal) => {{
                    let p = unsafe { symbol($name.as_ptr()) };
                    if p.is_null() { return None; }
                    unsafe { std::mem::transmute::<Handle, _>(p) }
                }};
            }
            let size: unsafe extern "C" fn(c_int) -> usize = resolve!(c"uv_handle_size");
            const UV_TIMER: c_int = 13;
            if unsafe { size(UV_TIMER) } > std::mem::size_of::<Storage>() { return None; }
            Some(Uv { init: resolve!(c"uv_timer_init"), update_time: resolve!(c"uv_update_time"),
                start: resolve!(c"uv_timer_start"),
                unref: resolve!(c"uv_unref"), close: resolve!(c"uv_close") })
        }

        // Opaque aligned storage goes first so all callbacks recover the same
        // allocation without reading libuv's private layout.
        type Storage = [MaybeUninit<u128>; 32];
        #[repr(C)]
        struct Timer {
            handle: Storage,
            uv: &'static Uv,
            hook: sys::napi_async_cleanup_hook_handle,
            alarm: Option<Alarm>,
        }

        unsafe extern "C" fn closed(handle: Handle) {
            unsafe {
                let timer = Box::from_raw(handle.cast::<Timer>());
                let hook = timer.hook;
                drop(timer);
                sys::napi_remove_async_cleanup_hook(hook);
            }
        }

        unsafe fn close(handle: Handle) {
            unsafe {
                let timer = handle.cast::<Timer>();
                // Teardown can start between an empty tick and its close callback.
                if (*timer).alarm.take().is_some() {
                    ((*timer).uv.close)(handle, closed);
                }
            }
        }

        unsafe extern "C" fn cleanup(_: sys::napi_async_cleanup_hook_handle, handle: Handle) {
            unsafe { close(handle); }
        }

        unsafe fn arm(handle: Handle, delay: Duration) {
            let ms = delay.as_nanos().div_ceil(1_000_000).max(1) as u64;
            unsafe {
                if ((*handle.cast::<Timer>()).uv.start)(handle, tick, ms, 0) != 0 {
                    close(handle);
                }
            }
        }

        unsafe extern "C" fn tick(handle: Handle) {
            unsafe {
                match (*handle.cast::<Timer>()).alarm.as_ref().and_then(Alarm::remaining) {
                    Some(delay) => arm(handle, delay),
                    None => close(handle),
                }
            }
        }

        pub(super) fn schedule(env: sys::napi_env) {
            let Some(alarm) = Alarm::claim() else { return; };
            static UV: OnceLock<Option<Uv>> = OnceLock::new();
            let Some(uv) = UV.get_or_init(load) else { return; };
            let mut event_loop = ptr::null_mut();
            unsafe {
                if sys::napi_get_uv_event_loop(env, &mut event_loop) != sys::Status::napi_ok || event_loop.is_null() { return; }
                let delay = alarm.remaining().unwrap_or(Alarm::delay());
                let timer = Box::into_raw(Box::new(Timer {
                    handle: [MaybeUninit::uninit(); 32], uv, hook: ptr::null_mut(), alarm: Some(alarm),
                }));
                let handle = timer.cast();
                if sys::napi_add_async_cleanup_hook(env, Some(cleanup), handle, &raw mut (*timer).hook) != sys::Status::napi_ok {
                    drop(Box::from_raw(timer));
                    return;
                }
                if (uv.init)(event_loop, handle) != 0 {
                    closed(handle);
                    return;
                }
                (uv.unref)(handle);
                // A synchronous command may have blocked the loop for longer
                // than the TTL. Start the first wait from delivery time.
                (uv.update_time)(event_loop);
                arm(handle, delay);
            }
        }
    }
"#;

// Prepare owned bytes on the worker. Only ToNapiValue calls Node on the JS thread.
const EXTERNAL_STRING: &str = r#"
    // V8 String::kMaxLength counts code units, not UTF-8 bytes. Node can
    // allocate an external resource before V8 rejects an oversized string.
    const MAX_STRING_UNITS: usize = if usize::BITS == 32 { (1 << 28) - 16 } else { (1 << 29) - 24 };
    enum Encoding { Utf8, Latin1, Utf16, Wide(Vec<u16>), TooLong(usize) }
    pub struct PruvExternalString {
        bytes: Vec<u8>,
        encoding: Encoding,
        recycle: Option<fn(Vec<u8>)>,
    }

    impl PruvExternalString {
        // Drop the input without allocating a wide buffer. Report the error
        // at JS delivery, just like an ordinary napi-rs string conversion.
        fn too_long(units: usize) -> Self {
            Self { bytes: Vec::new(), encoding: Encoding::TooLong(units), recycle: None }
        }

        fn new(recycle: Option<fn(Vec<u8>)>, text: String) -> Self {
            let len = text.len();
            if len < 64 * 1024 {
                return Self { bytes: text.into_bytes(), encoding: Encoding::Utf8, recycle };
            }
            let bytes = text.as_bytes();
            let (blocks, tail) = bytes.as_chunks::<64>();
            let base = 64 * blocks.iter().take_while(|block| block.is_ascii()).count();
            let prefix = base + bytes[base..].iter().take_while(|b| b.is_ascii()).count();
            if prefix == len {
                if len > MAX_STRING_UNITS { return Self::too_long(len); }
                return Self { bytes: text.into_bytes(), encoding: Encoding::Latin1, recycle };
            }
            // Keep napi-rs's long ASCII prefix and compact Latin-1 conversions.
            // Only UTF-8 lead bytes can exceed 0xc3. Check a block at a time.
            if prefix > len / 5 * 4 || bytes[prefix] < 0xc4
                && blocks[base / 64..].iter().all(|block| block.iter().copied().max().unwrap() < 0xc4)
                && tail.iter().all(|&b| b < 0xc4)
            {
                return Self { bytes: text.into_bytes(), encoding: Encoding::Utf8, recycle };
            }
            // Each ASCII scalar grows by one byte and each three-byte scalar
            // shrinks by one. Two- and four-byte scalars keep their width.
            let delta = |b: &u8| i8::from(*b < 0x80) - i8::from(*b & 0xf0 == 0xe0);
            let change = blocks[base / 64..].iter().map(|block|
                block.iter().map(delta).sum::<i8>() as isize
            ).sum::<isize>() + tail.iter().map(delta).sum::<i8>() as isize;
            // Each signed block sum is in -64..=64. The skipped bytes are ASCII.
            let size = (len + base).checked_add_signed(change).unwrap();
            if size / 2 > MAX_STRING_UNITS { return Self::too_long(size / 2); }
            if size > text.capacity() || !bytes.as_ptr().cast::<u16>().is_aligned() {
                let mut units = Vec::with_capacity(size / 2);
                units.extend(bytes[..prefix].iter().map(|&b| u16::from(b)));
                units.extend(text[prefix..].encode_utf16());
                // A cancelled worker must not populate an unowned cache.
                // Return the original allocation at delivery on the JS thread.
                let bytes = if recycle.is_some() { text.into_bytes() } else { Vec::new() };
                return Self { bytes, encoding: Encoding::Wide(units), recycle };
            }

            let mut bytes = text.into_bytes();
            if size > len { bytes.resize(size, 0); }
            let (mut read, mut written) = (0, 0);
            while read < len {
                // Only the unread suffix is UTF-8. Do not borrow it across a write.
                let ch = unsafe { std::str::from_utf8_unchecked(&bytes[read..len]) }.chars().next().unwrap();
                if read == written && ch.is_ascii() {
                    // Output would overtake input. Find the next equal boundary
                    // (or the end), then expand this region from right to left.
                    let start = read + 1;
                    read += 1;
                    written += 2;
                    let tail = unsafe { std::str::from_utf8_unchecked(&bytes[start..len]) };
                    let mut chars = tail.chars();
                    let (mut end, mut dst) = loop {
                        let Some(c) = chars.next() else { break (read, written) };
                        read += c.len_utf8();
                        written += 2 * c.len_utf16();
                        if read == written {
                            // Only a three-byte scalar can close the gap.
                            bytes[written - 2..written].copy_from_slice(&(c as u16).to_ne_bytes());
                            break (read - 3, written - 2);
                        }
                    };
                    while end > start {
                        // Every proper prefix of this region grows, so writing
                        // its last scalar never touches the unconsumed prefix.
                        let c = unsafe { std::str::from_utf8_unchecked(&bytes[start..end]) }.chars().next_back().unwrap();
                        end -= c.len_utf8();
                        for unit in c.encode_utf16(&mut [0; 2]).iter().rev() {
                            dst -= 2;
                            bytes[dst..dst + 2].copy_from_slice(&unit.to_ne_bytes());
                        }
                    }
                    bytes[start - 1..start + 1].copy_from_slice(&(ch as u16).to_ne_bytes());
                } else {
                    read += ch.len_utf8();
                    for unit in ch.encode_utf16(&mut [0; 2]) {
                        bytes[written..written + 2].copy_from_slice(&unit.to_ne_bytes());
                        written += 2;
                    }
                }
            }
            bytes.truncate(written);
            // A shrinking result must not pin the discarded UTF-8 tail in JS.
            // The command recycler relies on retaining its original capacity.
            if written < len && recycle.is_none() {
                bytes.shrink_to_fit();
                if !bytes.as_ptr().cast::<u16>().is_aligned() {
                    let units = bytes.as_chunks::<2>().0.iter().copied().map(u16::from_ne_bytes).collect();
                    return Self { bytes: Vec::new(), encoding: Encoding::Wide(units), recycle: None };
                }
            }
            Self { bytes, encoding: Encoding::Utf16, recycle }
        }
    }

    impl napi::bindgen_prelude::TypeName for PruvExternalString {
        fn type_name() -> &'static str { "String" }
        fn value_type() -> napi::ValueType { napi::ValueType::String }
    }

    impl napi::bindgen_prelude::ToNapiValue for PruvExternalString {
        unsafe fn to_napi_value(env: napi::sys::napi_env, value: Self) -> napi::Result<napi::sys::napi_value> {
            use napi::{sys, bindgen_prelude::ToNapiValue};
            use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

            struct Owner {
                value: PruvExternalString,
                finalized: AtomicBool,
            }

            impl Drop for Owner {
                fn drop(&mut self) {
                    if *self.finalized.get_mut() {
                        if let Some(recycle) = self.value.recycle {
                            recycle(std::mem::take(&mut self.value.bytes));
                        }
                    }
                }
            }

            unsafe extern "C" fn finalize(
                _: sys::node_api_basic_env,
                _: *mut std::ffi::c_void,
                hint: *mut std::ffi::c_void,
            ) {
                let owner = unsafe { Arc::from_raw(hint.cast::<Owner>()) };
                owner.finalized.store(true, Ordering::Release);
            }

"#;

const EXTERNAL_DELIVERY: &str = r#"            if let Encoding::TooLong(units) = value.encoding {
                // Node rejects lengths above INT_MAX itself. An empty V8
                // result for a smaller length is a generic failure.
                let status = if units > i32::MAX as usize { napi::Status::InvalidArg } else { napi::Status::GenericFailure };
                return Err(napi::Error::new(status, "Failed to convert rust `&str` into napi `string`"));
            }
            if matches!(value.encoding, Encoding::Utf8) {
                // Utf8 retains the original String bytes.
                let text = unsafe { std::str::from_utf8_unchecked(&value.bytes) };
                let result = unsafe { <&str as ToNapiValue>::to_napi_value(env, text) }?;
                if let Some(recycle) = value.recycle {
                    recycle(value.bytes);
                }
                return Ok(result);
            }

            // The owner retains each allocation with its original element layout.
            // A synchronous finalizer cannot recycle it during the API call.
            let owner = Arc::new(Owner { value, finalized: AtomicBool::new(false) });
            let hint = Arc::into_raw(Arc::clone(&owner));
            let bytes = &owner.value.bytes;
            let mut result = std::ptr::null_mut();
            let mut copied = false;
            let status = unsafe {
                if !matches!(owner.value.encoding, Encoding::Latin1) {
                    let (data, len) = match &owner.value.encoding {
                        Encoding::Wide(units) => (units.as_ptr(), units.len()),
                        _ => (bytes.as_ptr().cast(), bytes.len() / 2),
                    };
                    sys::node_api_create_external_string_utf16(
                        env, data, len as _,
                        Some(finalize), hint.cast_mut().cast(), &mut result, &mut copied,
                    )
                } else {
                    sys::node_api_create_external_string_latin1(
                        env, bytes.as_ptr().cast(), bytes.len() as isize,
                        Some(finalize), hint.cast_mut().cast(), &mut result, &mut copied,
                    )
                }
            };
            // A sandbox copy invokes finalize synchronously. Never release the
            // hint based on copied. Failure without a callback leaves it with us.
            if status != sys::Status::napi_ok && !owner.finalized.load(Ordering::Acquire) {
                unsafe { drop(Arc::from_raw(hint)) };
            }
            napi::check_status!(status)?;
            Ok(result)
        }
    }
"#;

// A synchronous str needs storage only for the duration of the call.
// Leave workers and owned String arguments on the normal owned ABI.
const INPUT_TEXT: &str = r#"
    pub struct InputText(TextStorage);
    enum TextStorage {
        Short([u8; 24], u8),
        Long(String),
    }

    impl napi::bindgen_prelude::FromNapiValue for InputText {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            let mut buf = [0; 24];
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
                unsafe { String::from_napi_value(env, value) }.map(|s| Self(TextStorage::Long(s)))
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

// Decode ordinary arrays in napi-derive's original argument order. A later
// getter can still detach a typed array, so keep only its rooted JS handle.
const NUMBERS: &str = r#"
    fn attached(env: napi::sys::napi_env, buffer: napi::sys::napi_value) -> bool {
        let mut detached = false;
        unsafe { napi::sys::napi_is_detached_arraybuffer(env, buffer, &mut detached) == napi::sys::Status::napi_ok && !detached }
    }

    pub struct Numbers<'a, T> {
        arg: napi::bindgen_prelude::Unknown<'a>,
        array: Option<Vec<T>>,
    }

    impl<'a, T: Column> napi::bindgen_prelude::FromNapiValue for Numbers<'a, T> {
        unsafe fn from_napi_value(env: napi::sys::napi_env, value: napi::sys::napi_value) -> napi::Result<Self> {
            use napi::bindgen_prelude::{Array, FromNapiValue, Unknown};
            let mut is_array = false;
            napi::check_status!(unsafe { napi::sys::napi_is_array(env, value, &mut is_array) })?;
            let arg = unsafe { Unknown::from_napi_value(env, value)? };
            let array = if is_array {
                let a = unsafe { Array::from_napi_value(env, value)? };
                let mut out = Vec::with_capacity((a.len() as usize).min(65536));
                for i in 0..a.len() {
                    out.push(T::number(a.get::<f64>(i)?.unwrap())?);
                }
                Some(out)
            } else {
                None
            };
            Ok(Self { arg, array })
        }
    }

    trait Column: Copy {
        fn number(n: f64) -> napi::Result<Self>;
    }
"#;

// Read typed arrays only after all conversions. Node roots the arguments for
// the synchronous callback. No Rust slices exist until all ranges are checked.
const TYPED_VIEW: &str = r#"
    #[inline(always)]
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
                && attached(a.env, buffer)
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

const VIEW_OVERLAP: &str = r#"
    fn overlaps<T, U>((a, n): (*mut T, usize), (b, m): (*mut U, usize)) -> bool {
        let a = a as usize;
        let b = b as usize;
        n != 0 && m != 0 && a < b + m * std::mem::size_of::<U>() && b < a + n * std::mem::size_of::<T>()
    }
"#;

fn column(ty: &str) -> Option<(&str, &'static str, &'static str)> {
    let inner = ty.strip_prefix('&').unwrap_or(ty);
    let item = inner
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .or_else(|| inner.strip_prefix("Vec<")?.strip_suffix('>'))?;
    let (js, kind) = match item {
        "f64" => ("Float64Array", "float64_array"),
        "i64" | "isize" => ("BigInt64Array", "bigint64_array"),
        "u64" | "usize" => ("BigUint64Array", "biguint64_array"),
        "i32" => ("Int32Array", "int32_array"),
        "u32" => ("Uint32Array", "uint32_array"),
        "i16" => ("Int16Array", "int16_array"),
        "u16" => ("Uint16Array", "uint16_array"),
        "i8" => ("Int8Array", "int8_array"),
        _ => return None,
    };
    Some((item, js, kind))
}

// A Vec read through len and vec_get has exactly the existing nominal slice
// ABI. Other uses may need the Vec descriptor, so keep their owned adapter.
pub fn input_slices(program: &mut Program) {
    use crate::ast::Expr;
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    let entries: Vec<_> = exported(program).into_iter().map(|(i, _)| i).collect();
    for i in entries {
        let f = &mut program.functions[i];
        for p in &mut f.params {
            if p.take
                || p.by_ref
                || p.mode_pos.is_some()
                || p.nominal_slice
                || !matches!(
                    p.ty.as_str(),
                    "vec<f64>" | "vec<i64>" | "vec<u64>" | "vec<usize>" | "vec<i32>" | "vec<u32>"
                )
            {
                continue;
            }
            let root = |e: &Expr| matches!(e, Expr::Var(v) if v.name == p.name);
            let mut other = 0i64;
            let mut visit = |n: Node<'_>| match n {
                Node::Expr(e) if root(e) => other += 1,
                Node::Expr(Expr::Call(c))
                    if matches!(c.name.as_str(), "len" | "vec_get")
                        && c.args.first().is_some_and(root) =>
                {
                    other -= 1
                }
                Node::Expr(Expr::Index(x)) if root(&x.array) => other -= 1,
                Node::ForMap(w) if root(&w.place) => other -= 1,
                _ => {}
            };
            for e in f
                .requires
                .iter()
                .chain(&f.ensures)
                .chain(&f.cost)
                .chain(&f.decreases)
            {
                walk_expr(e, &mut visit);
            }
            walk_stmts(&f.body, &mut visit);
            p.nominal_slice = other == 0;
        }
    }
}

fn js_name(name: &str) -> String {
    if name == crate::lexer::REF_IDENT {
        return "ref".into();
    }
    let mut upper = false;
    let mut out = String::new();
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else {
            out.push(if upper { c.to_ascii_uppercase() } else { c });
            upper = false;
        }
    }
    out
}

// One conversion from an owned JS value to the entry argument, or vice versa.
// Expressions run inside a napi::Result context. Keep borrowed arguments alive
// until a borrowed result has been copied into its JS representation.
struct Mapping {
    js: String,
    expr: String,
}

impl Mapping {
    fn is_external_string(&self) -> bool {
        matches!(
            self.js.as_str(),
            "PruvExternalString" | "Option<PruvExternalString>"
        )
    }

    fn promise_ts(&self) -> String {
        if self.is_external_string() {
            format!(
                ", ts_return_type = \"Promise<{}>\"",
                ts_return_type(&self.js, false)
            )
        } else {
            String::new()
        }
    }
}

// Option preserves its payload's position. A record field or vector element
// must never inherit the top-level String conversion.
#[derive(Clone, Copy, PartialEq)]
enum Site {
    Input,
    Return,
    Field,
    Element,
}

// napi-derive infers declarations from the Rust signature, not TypeName.
// A settled writer passes an Unknown handle, so retain the mapped return
// type here. Only a top-level Option omits undefined in napi-rs.
fn ts_return_type(js: &str, nested: bool) -> String {
    use convert_case::{Case, Casing};
    let inner = |prefix| js.strip_prefix(prefix).and_then(|s| s.strip_suffix('>'));
    if let Some(item) = inner("Option<") {
        let suffix = if nested {
            " | undefined | null"
        } else {
            " | null"
        };
        return format!("{}{suffix}", ts_return_type(item, true));
    }
    if let Some(item) = inner("Vec<") {
        return format!("Array<{}>", ts_return_type(item, true));
    }
    match js {
        "()" => "void".into(),
        "bool" => "boolean".into(),
        "f64" => "number".into(),
        "String" | "PruvExternalString" => "string".into(),
        _ if js.starts_with("PruvOut_") => js.to_case(Case::Pascal),
        // Buffer and exported classes retain their Rust names.
        _ => js.into(),
    }
}

struct Emitter<'a> {
    program: &'a Program,
    records: String,
    emitted: HashSet<String>,
    /// --napi-state: Rust type name -> JS class name.
    states: HashMap<String, String>,
    /// The current entry's first Pruv parameter is `take`. A small borrowed struct can also pass by value.
    taking: bool,
    llvm: bool,
    owned_output: bool,
    external_string: bool,
    proc_output: bool,
}

// How an entry receives a native state: take, a shared borrow or inout.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Access {
    Take,
    Read,
    Write,
}

pub(crate) fn is_cancel(s: &crate::ast::StructDecl) -> bool {
    s.is_handle() && s.host.as_deref() == Some("::pruv_fs::Cancel")
}

impl Emitter<'_> {
    fn cancel(&self, ty: &str) -> bool {
        matches!(self.program.types.iter().find(|d| d.name() == ty), Some(TypeDecl::Struct(s)) if is_cancel(s))
    }

    fn map(&mut self, ty: &str, value: &str, site: Site) -> Result<Mapping, String> {
        let input = site == Site::Input;
        let make = |js: &str, expr: String| {
            Ok(Mapping {
                js: js.into(),
                expr,
            })
        };
        let inner = |prefix| ty.strip_prefix(prefix).and_then(|s| s.strip_suffix('>'));
        match ty {
            "" | "()" if !input => return make("()", value.into()),
            "bool" | "f64" => return make(ty, value.into()),
            // Rust emission qualifies the standard string. A bare String can be a Pruv record.
            "::std::string::String" if self.external_string && site == Site::Return => {
                self.emitted.insert("#external_string".into());
                let recycle = if self.proc_output {
                    format!("output.recycler(&{value})")
                } else {
                    "None".into()
                };
                return make(
                    "PruvExternalString",
                    format!("PruvExternalString::new({recycle}, {value})"),
                );
            }
            "::std::string::String" if self.owned_output && site == Site::Return => {
                return make("Buffer", format!("Buffer::from({value}.into_bytes())"))
            }
            "::std::string::String" => return make("String", value.into()),
            "Vec<f64>" if self.owned_output && matches!(site, Site::Return | Site::Field) => {
                return make("Float64Array", format!("Float64Array::from({value})"))
            }
            "::std::collections::HashMap<::std::string::String, ::std::string::String>"
                if input =>
            {
                return make("std::collections::HashMap<String, String>", value.into())
            }
            "str" if input => return make("String", value.into()),
            "&str" if !input => return make("String", format!("{value}.to_owned()")),
            "Vec<u8>" if input => return make("Uint8Array", format!("{value}.to_vec()")),
            "Vec<u8>" => return make("Buffer", format!("Buffer::from({value})")),
            "[u8]" if input => return make("Uint8Array", value.into()),
            "&[u8]" if !input => return make("Buffer", format!("Buffer::from({value}.to_vec())")),
            _ => {}
        }
        if let Some(w) = crate::intwidth::of(ty).filter(|_| ty != "char") {
            const SAFE: i128 = (1 << 53) - 1;
            let lo = w.min.max(-SAFE);
            let hi = w.max.min(SAFE);
            if input {
                return make("f64", format!("integer({value}, {lo}.0, {hi}.0)? as {ty}"));
            }
            if w.bits <= 32 {
                return make("f64", format!("{value} as f64"));
            }
            return make("f64", format!("integer({value} as f64, {lo}.0, {hi}.0)?"));
        }
        if let Some(item) = inner("Option<") {
            if item.starts_with("Option<") {
                return Err(ty.into());
            }
            let m = self.map(item, "v", site)?;
            return make(
                &format!("Option<{}>", m.js),
                format!(
                    "{value}.map(|v| -> napi::Result<_> {{ Ok({}) }}).transpose()?",
                    m.expr
                ),
            );
        }
        let slice = ty
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .filter(|_| input);
        if let Some(item) = inner("Vec<").or(slice) {
            let m = self.map(item, "v", if input { Site::Input } else { Site::Element })?;
            let expr = if m.expr == "v" {
                value.into()
            } else {
                format!("{value}.into_iter().map(|v| -> napi::Result<_> {{ Ok({}) }}).collect::<napi::Result<Vec<_>>>()?", m.expr)
            };
            return make(&format!("Vec<{}>", m.js), expr);
        }
        if self.states.contains_key(ty) {
            return Err(format!(
                "{ty} (a native state must be a top-level parameter or the result)"
            ));
        }
        let Some(TypeDecl::Struct(record)) = self.program.types.iter().find(|d| d.name() == ty)
        else {
            return Err(ty.into());
        };
        if record.sealed || record.host.is_some() || record.fields.iter().any(|f| f.borrowed) {
            return Err(ty.into());
        }
        let dir = if input { "In" } else { "Out" };
        let name = format!("Pruv{dir}_{ty}");
        if self.emitted.insert(name.clone()) {
            let mut fields = String::new();
            let mut init = String::new();
            let mut names = HashSet::new();
            for f in &record.fields {
                let key = &f.name;
                let js = js_name(key);
                if js.is_empty() || !names.insert(js.clone()) {
                    return Err(format!("{ty}.{key} (ambiguous JS field)"));
                }
                let field_ty = normalize(&crate::emit_common::rty(&f.ty, false));
                let m = self.map(
                    &field_ty,
                    &format!("v.{key}"),
                    if input { Site::Input } else { Site::Field },
                )?;
                writeln!(
                    fields,
                    "        #[napi(js_name = {js:?})]\n        pub {key}: {},",
                    m.js
                )
                .unwrap();
                writeln!(init, "            {key}: {},", m.expr).unwrap();
            }
            let native = format!("super::pruv_impl::{ty}");
            let (from, to) = if input {
                (&name, &native)
            } else {
                (&native, &name)
            };
            writeln!(self.records, "    #[napi(object)]\n    pub struct {name} {{\n{fields}    }}\n    fn convert_{name}(v: {from}) -> napi::Result<{to}> {{\n        Ok({to} {{\n{init}        }})\n    }}").unwrap();
        }
        make(&name, format!("convert_{name}({value})?"))
    }

    // R-7-9d: the class owns a Pruv value between calls. A lease moves it out for one call.
    fn state(&mut self, ty: &str) -> Option<(String, Access)> {
        let (access, inner) = match ty.strip_prefix("&mut ") {
            Some(inner) => (Access::Write, inner),
            None => match ty.strip_prefix('&') {
                Some(inner) => (Access::Read, inner),
                None => (Access::Take, ty),
            },
        };
        let js = self.states.get(inner)?.clone();
        let class = format!("PruvState_{inner}");
        if self.emitted.insert(class.clone()) {
            if self.emitted.insert("#state".into()) {
                self.records.push_str(STATE);
            }
            writeln!(
                self.records,
                r#"
    #[napi(js_name = {js:?})]
    pub struct {class} {{
        slot: pruv_state::Shared<super::pruv_impl::{inner}>,
    }}"#
            )
            .unwrap();
        }
        Some((class, access))
    }

    // A state parameter: its class, the lease access and the argument expression.
    fn state_param(&mut self, ty: &str) -> Option<(String, Access, &'static str)> {
        let (class, access) = self.state(ty)?;
        Some(match access {
            Access::Take if self.taking => (class, access, "a0.take()"),
            Access::Take => (class, Access::Read, "a0.get().clone()"),
            _ => (class, access, "a0.get()"),
        })
    }

    // The class owns the resource. Only an Arc travels across the worker boundary.
    // One JS-thread lane per type orders asynchronous reads and consumes.
    fn handle(&mut self, ty: &str) -> Option<String> {
        let TypeDecl::Struct(s) = self.program.types.iter().find(|d| d.name() == ty)? else {
            return None;
        };
        if !s.is_handle() {
            return None;
        }
        let name = format!("PruvHandle_{ty}");
        if self.emitted.insert(name.clone()) {
            let path = s.host.as_deref()?;
            writeln!(
                self.records,
                r#"
    #[napi]
    pub struct {name} {{
        value: std::sync::Arc<std::sync::Mutex<Option<{path}>>>,
    }}"#
            )
            .unwrap();
        }
        Some(name)
    }

    // An owned process table stays in its original Vec through Task::compute.
    // Only the JS thread creates handles, scoped in batches so temporary field
    // handles do not grow with the table. Dropping IntoIter frees any suffix.
    fn table(&mut self, ty: &str) -> Result<Option<Mapping>, String> {
        let Some(item) = ty
            .strip_prefix("Option<Vec<")
            .and_then(|v| v.strip_suffix(">>"))
        else {
            return Ok(None);
        };
        let Some(TypeDecl::Struct(record)) = self.program.types.iter().find(|d| d.name() == item)
        else {
            return Ok(None);
        };
        if self.states.contains_key(item)
            || record.sealed
            || record.host.is_some()
            || record
                .fields
                .iter()
                .any(|f| f.borrowed || !matches!(f.ty.as_str(), "i64" | "f64" | "string" | "bool"))
        {
            return Ok(None);
        }
        let name = format!("PruvRows_{item}");
        if self.emitted.insert(name.clone()) {
            let row = format!("PruvRow_{item}");
            let mut fields = String::new();
            let mut init = String::new();
            let mut keys = HashSet::new();
            for field in &record.fields {
                let key = &field.name;
                let js = js_name(key);
                if js.is_empty() || !keys.insert(js.clone()) {
                    return Err(format!("{item}.{key} (ambiguous JS field)"));
                }
                let mapped = self.map(
                    &normalize(&crate::emit_common::rty(&field.ty, false)),
                    &format!("v.{key}"),
                    Site::Field,
                )?;
                let value = if self.llvm && field.ty == "string" {
                    format!("v.{key}.into_string()")
                } else {
                    mapped.expr
                };
                writeln!(
                    fields,
                    "        #[napi(js_name = {js:?})]\n        pub {key}: {},",
                    mapped.js
                )
                .unwrap();
                writeln!(init, "                            {key}: {value},").unwrap();
            }
            let path = if self.llvm { "pruv_elements::" } else { "" };
            let send = if self.llvm {
                // Only the private, exclusively owned result can cross threads.
                "\n    // Rows own only scalar fields and PruvText buffers from the Rust allocator.\n    unsafe impl Send for ".to_owned() + &name + " {}"
            } else {
                String::new()
            };
            writeln!(self.records, r#"
    // Define all properties together, keeping only one converted row on the stack.
    #[napi(object)]
    pub struct {row} {{
{fields}    }}
    pub struct {name}(Vec<super::pruv_impl::{path}{item}>);{send}
    impl napi::bindgen_prelude::TypeName for {name} {{
        fn type_name() -> &'static str {{ "Array" }}
        fn value_type() -> napi::ValueType {{ napi::ValueType::Object }}
    }}
    impl napi::bindgen_prelude::ToNapiValue for {name} {{
        unsafe fn to_napi_value(raw: napi::sys::napi_env, rows: Self) -> napi::Result<napi::sys::napi_value> {{
            use napi::{{sys, bindgen_prelude::ToNapiValue}};
            let env = napi::Env::from_raw(raw);
            let len = rows.0.len();
            if len > u32::MAX as usize {{ return Err(napi::Error::from_reason("table too large")); }}
            let mut array = std::ptr::null_mut();
            napi::check_status!(unsafe {{ sys::napi_create_array_with_length(raw, len, &mut array) }})?;
            let mut iter = rows.0.into_iter().enumerate();
            while iter.len() != 0 {{
                env.run_in_scope(|| {{
                    for (i, v) in iter.by_ref().take(256) {{
                        let row = {row} {{
{init}                        }};
                        let obj = unsafe {{ {row}::to_napi_value(raw, row)? }};
                        napi::check_status!(unsafe {{ sys::napi_set_element(raw, array, i as u32, obj) }})?;
                    }}
                    Ok(())
                }})?;
            }}
            Ok(array)
        }}
    }}"#).unwrap();
        }
        Ok(Some(Mapping {
            js: format!("Option<{name}>"),
            expr: format!("answer.map({name})"),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    // Delay view lookup until all JS getters have run. Workers and take
    // parameters own their storage before acquiring state or scheduling work.
    fn numbers(
        &mut self,
        ty: &str,
        n: &str,
        worker: bool,
        params: &mut Vec<String>,
        bindings: &mut String,
        args: &mut Vec<String>,
    ) -> Result<bool, String> {
        let Some((item, js, kind)) = column(ty) else {
            return Ok(false);
        };
        if self.emitted.insert("#typed_view".into()) {
            self.records.push_str(TYPED_VIEW);
        }
        if self.emitted.insert("#numbers".into()) {
            self.records.push_str(NUMBERS);
        }
        if self.emitted.insert(format!("#column_{item}")) {
            if matches!(item, "usize" | "isize") {
                writeln!(
                    self.records,
                    "    const _: () = assert!(std::mem::size_of::<{item}>() == 8);"
                )
                .unwrap();
            }
            let expr = self.map(item, "n", Site::Input)?.expr;
            writeln!(
                self.records,
                "    impl Column for {item} {{
        fn number(n: f64) -> napi::Result<Self> {{ Ok({expr}) }}
    }}"
            )
            .unwrap();
        }
        params.push(format!(
            r#"#[napi(ts_arg_type = "number[] | {js}")] {n}: Numbers<'_, {item}>"#
        ));
        let borrow = !worker && ty.starts_with("&[");
        let (pattern, plain, typed) = if borrow {
            ("ref ", "(values.as_ptr().cast_mut(), values.len())", "view")
        } else {
            (
                "",
                "values",
                "unsafe { std::slice::from_raw_parts(view.0, view.1) }.to_vec()",
            )
        };
        writeln!(bindings, r#"        let {n} = if let Some({pattern}values) = {n}.array {{
            {plain}
        }} else {{
            let view = typed_view::<{item}>({n}.arg, napi::sys::TypedarrayType::{kind}, "expected a non-shared {js}")?;"#).unwrap();
        if let Some(w) = crate::intwidth::of(item).filter(|w| w.bits == 64) {
            let range = if w.signed {
                "v.unsigned_abs() > 9007199254740991"
            } else {
                "*v > 9007199254740991"
            };
            writeln!(bindings, r#"            if unsafe {{ std::slice::from_raw_parts(view.0, view.1) }}.iter().any(|v| {range}) {{
                return Err(napi::Error::new(napi::Status::InvalidArg, "expected a safe integer in range"));
            }}"#).unwrap();
        }
        writeln!(
            bindings,
            "            {typed}
        }};"
        )
        .unwrap();
        args.push(if borrow {
            format!("unsafe {{ std::slice::from_raw_parts({n}.0, {n}.1) }}")
        } else if ty.starts_with('&') {
            format!("&{n}")
        } else {
            n.into()
        });
        Ok(true)
    }

    fn wrapper(
        &mut self,
        h: &Header,
        js: &str,
        worker: bool,
        serial: bool,
        sync_fs: bool,
        proc_state: bool,
        leased: bool,
    ) -> Result<String, String> {
        let mut params = Vec::new();
        let mut args = Vec::new();
        let mut bindings = String::new();
        let mut acquire = String::new();
        let mut lane = None;
        let mut ts = String::new();
        let types: Vec<_> = h.params.iter().map(|(_, raw)| normalize(raw)).collect();
        if worker && types.iter().any(|ty| ty == "&mut [u8]") {
            return Err("inout [u8] (requires a synchronous Node call)".into());
        }
        // Keep the existing Uint8Array binding for entries with only read-only bytes.
        let borrow = !worker
            && types
                .iter()
                .any(|ty| ty == "&mut [u8]" || ty.starts_with("&[") && column(ty).is_some());
        let mut views = Vec::new();
        let mut pointers = String::new();
        if borrow && self.emitted.insert("#typed_view".into()) {
            self.records.push_str(TYPED_VIEW);
        }
        let mut cooperative = false;
        let mut lease = None;
        for (i, ty) in types.into_iter().enumerate() {
            let n = format!("a{i}");
            if let Some((class, access, arg)) = self.state_param(&ty) {
                if i != 0 || worker && !proc_state {
                    return Err(format!(
                        "{ty} (a native state must be the first parameter of a pure or proc entry)"
                    ));
                }
                params.push(format!("a0: &{class}"));
                args.push(arg.into());
                lease = Some(access);
                continue;
            }
            if self.cancel(ty.trim_start_matches('&')) {
                if !worker || !ty.starts_with('&') || i != usize::from(lease.is_some()) {
                    return Err(
                        "Cancel must be borrowed first (after native state) on an async entry"
                            .into(),
                    );
                }
                cooperative = true;
                self.emitted.insert("#cancel".into());
                params.push(format!("#[napi(ts_arg_type = \"AbortSignal | PruvCancel\")] {n}: pruv_async::StopInput<'_>"));
                writeln!(
                    bindings,
                    "        let watch = pruv_async::watch(&env, {n})?;"
                )
                .unwrap();
                args.push("&watch.flag".into());
                continue;
            }
            if let Some(class) = self.handle(ty.trim_start_matches('&')) {
                if !(worker || sync_fs) || i != 0 {
                    return Err(ty);
                }
                params.push(format!("a0: &{class}"));
                if worker {
                    bindings.push_str("        let resource = a0.value.clone();\n");
                    let queue = format!("LANE_{}", ty.trim_start_matches('&'));
                    if self.emitted.insert(queue.clone()) {
                        writeln!(self.records, "    thread_local! {{ #[allow(non_upper_case_globals)] static {queue}: Queue = Default::default(); }}").unwrap();
                    }
                    lane = Some(queue);
                } else {
                    // Only the JS owner can submit work. Every queued or running job
                    // owns a clone, so a sync take cannot overtake an earlier read.
                    bindings.push_str("        let resource = &a0.value;\n");
                    acquire.push_str(
                        r#"        if std::sync::Arc::strong_count(resource) != 1 {
            return Err(napi::Error::from_reason("handle busy"));
        }
"#,
                    );
                }
                let (mode, access) = if ty.starts_with('&') {
                    ("", "as_ref")
                } else {
                    ("mut ", "take")
                };
                let indent = if worker { "            " } else { "        " };
                write!(acquire, r#"{indent}let {mode}guard = resource.lock().map_err(|_| napi::Error::from_reason("handle poisoned"))?;
{indent}let a0 = guard.{access}().ok_or_else(|| napi::Error::from_reason("handle closed"))?;
"#).unwrap();
                args.push("a0".to_string());
                continue;
            }
            if !worker && !serial && !sync_fs && ty == "&str" {
                if self.emitted.insert("#input_text".into()) {
                    self.records.push_str(INPUT_TEXT);
                }
                params.push(format!(r#"#[napi(ts_arg_type = "string")] {n}: InputText"#));
                args.push(format!("{n}.as_str()"));
                continue;
            }
            if let Some(record) = ty.strip_prefix(ROWS).and_then(|s| s.strip_suffix("<'_>")) {
                use convert_case::{Case, Casing};
                let input = self.map(record, "row", Site::Input)?;
                let ts_name = input.js.to_case(Case::Pascal);
                if self.emitted.insert("#input_text".into()) {
                    self.records.push_str(INPUT_TEXT);
                }
                if self.emitted.insert("#rows".into()) {
                    self.records.push_str(LAZY_ROWS);
                }
                let row = format!("Row_{record}");
                if self.emitted.insert(row.clone()) {
                    let Some(TypeDecl::Struct(r)) =
                        self.program.types.iter().find(|d| d.name() == record)
                    else {
                        return Err(ty);
                    };
                    let strings = row_string_fields(self.program, r);
                    if !strings.is_empty() && self.emitted.insert("#row_string".into()) {
                        self.records.push_str(ROW_STRING);
                    }
                    writeln!(
                        self.records,
                        "    pub type Rows_{record}<'a> = Rows<'a, {row}<'a>>;"
                    )
                    .unwrap();
                    writeln!(self.records, "    pub struct {row}<'a> {{").unwrap();
                    for f in &r.fields {
                        let field = if f.ty == "bool" {
                            "bool"
                        } else if strings.contains(f.name.as_str()) {
                            "RowString<'a>"
                        } else {
                            "Text<'a>"
                        };
                        writeln!(self.records, "        pub {}: {field},", f.name).unwrap();
                    }
                    writeln!(self.records, "    }}\n    impl<'a> From<RowObject<'a>> for {row}<'a> {{\n        fn from(obj: RowObject<'a>) -> Self {{ Self {{").unwrap();
                    for f in &r.fields {
                        let k = js_name(&f.name);
                        let init = if f.ty == "string" {
                            let ctor = if strings.contains(f.name.as_str()) {
                                "RowString"
                            } else {
                                "Text"
                            };
                            format!("{ctor}(obj, c{k:?}, OnceCell::new())")
                        } else {
                            format!("read_field(obj, c{k:?})")
                        };
                        writeln!(self.records, "            {}: {init},", f.name).unwrap();
                    }
                    self.records.push_str("        } }\n    }\n");
                }
                params.push(format!(
                    r#"#[napi(ts_arg_type = "{ts_name}[]")] {n}: napi::bindgen_prelude::Array<'_>"#
                ));
                args.push(format!(
                    "&Rows {{ array: {n}, inline: Default::default(), rest: OnceCell::new() }}"
                ));
                continue;
            }
            if ty == STRINGS {
                if borrow {
                    return Err("streaming JS getters cannot run with borrowed typed arrays".into());
                }
                if self.emitted.insert(STRINGS.into()) {
                    self.records
                        .push_str("    use napi::bindgen_prelude::Array;\n");
                    self.records.push_str(STREAM);
                }
                ts.push_str(", ts_args_type = \"a0: string[]\"");
                params.push(format!("{n}: Array<'_>"));
                args.push(format!("&Strings({n})"));
                continue;
            }
            if self.numbers(&ty, &n, worker, &mut params, &mut pointers, &mut args)? {
                if !worker && ty.starts_with("&[") {
                    views.push((i, false));
                }
                continue;
            }
            if borrow && matches!(ty.as_str(), "&[u8]" | "&mut [u8]") {
                let write = ty == "&mut [u8]";
                params.push(format!(
                    r#"#[napi(ts_arg_type = "Uint8Array")] {n}: napi::bindgen_prelude::Unknown<'_>"#
                ));
                writeln!(pointers, r#"        let {n} = typed_view::<u8>({n}, napi::sys::TypedarrayType::uint8_array, "expected a non-shared Uint8Array")?;"#).unwrap();
                views.push((i, write));
                let suffix = if write { "_mut" } else { "" };
                args.push(format!(
                    "unsafe {{ std::slice::from_raw_parts{suffix}({n}.0, {n}.1) }}"
                ));
                continue;
            }
            let m = self.map(ty.trim_start_matches('&'), &n, Site::Input)?;
            params.push(format!("{n}: {}", m.js));
            if worker && ty == "&[u8]" {
                writeln!(bindings, "        let {n} = {n}.to_vec();").unwrap();
            } else if m.expr != n {
                writeln!(bindings, "        let {n} = {};", m.expr).unwrap();
            }
            args.push(if ty.starts_with('&') {
                format!("&{n}")
            } else {
                n
            });
        }
        // No JS calls between acquiring the pointers and completing the entry.
        // Compare byte ranges, since Buffer subarrays can share a backing store.
        bindings.push_str(&pointers);
        for (index, &(i, write)) in views.iter().enumerate() {
            for &(j, other_write) in &views[..index] {
                if write || other_write {
                    if self.emitted.insert("#view_overlap".into()) {
                        self.records.push_str(VIEW_OVERLAP);
                    }
                    writeln!(
                        bindings,
                        "        if overlaps(a{i}, a{j}) {{
            return Err(napi::Error::new(napi::Status::InvalidArg, \"overlapping byte arguments\"));
        }}"
                    )
                    .unwrap();
                }
            }
        }
        // Lease last: a failed argument conversion must not touch the state.
        if let Some(access) = lease {
            writeln!(bindings, "        let mut a0 = pruv_state::lease(&a0.slot, pruv_state::Access::{access:?})?;").unwrap();
        }
        let ret = normalize(&h.ret);
        let (ty, unwrap) = match ret
            .strip_prefix("Result<")
            .and_then(|s| s.strip_suffix('>'))
        {
            Some(parts) => (
                split_params(parts)[0],
                r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#,
            ),
            None => (ret.as_str(), ""),
        };
        let optional = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>'));
        if self.cancel(optional.unwrap_or(ty)) {
            return Err("Cancel is an input signal only".into());
        }
        let state = self.state(ty).filter(|(_, access)| *access == Access::Take);
        let m = if let Some((class, _)) = state {
            Mapping {
                expr: format!("{class} {{ slot: pruv_state::new(answer) }}"),
                js: class,
            }
        } else if let Some(class) = optional.and_then(|t| self.handle(t)) {
            if !(worker || sync_fs) || !unwrap.is_empty() {
                return Err(ty.into());
            }
            Mapping {
                expr: format!(
                    r#"{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer.ok_or_else(|| napi::Error::from_reason("handle creation failed"))?))) }}"#
                ),
                js: class,
            }
        } else if let Some(class) = self.handle(ty) {
            if !(worker || sync_fs) || !unwrap.is_empty() {
                return Err(ty.into());
            }
            Mapping {
                expr: format!(
                    "{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer))) }}"
                ),
                js: class,
            }
        } else if ty == "pruv_Process" && serial {
            // Even a handle returned synchronously has async wait and close.
            if self.emitted.insert("#process".into()) {
                self.records.push_str(PROCESS);
            }
            Mapping {
                js: "ProcessHandle".into(),
                expr: r#"ProcessHandle { child: Some(answer.node_transfer().map_err(|e| napi::Error::from_reason(format!("Process spawn error: {e}")))?) }"#.into(),
            }
        } else if worker && proc_state && lease.is_none() && unwrap.is_empty() {
            match self.table(ty)? {
                Some(m) => m,
                None if self.llvm => return Err(ty.into()),
                None => self.map(ty, "answer", Site::Return)?,
            }
        } else {
            self.map(ty, "answer", Site::Return)?
        };
        let name = &h.name;
        let call = if leased && lease.is_some() {
            // SAFETY: a0 is the opaque Pruv-owned state, never a decoded JS record.
            format!(
                "unsafe {{ super::pruv_impl::pruv_napi_lease_{name}({}) }}",
                args.join(", ")
            )
        } else {
            format!("super::pruv_impl::{name}({})", args.join(", "))
        };
        let proc_output = self.proc_output && m.is_external_string();
        let scope = if proc_output {
            self.emitted.insert("#output_alarm".into());
            let indent = if worker { "            " } else { "        " };
            format!("let output = super::pruv_impl::pruv_proc_output::enter();\n{indent}")
        } else {
            String::new()
        };
        if worker {
            let ts = m.promise_ts();
            params.insert(0, "env: napi::Env".into());
            if cooperative {
                params.push("#[napi(ts_arg_type = \"AbortSignal\")] signal: Option<napi::bindgen_prelude::Object<'_>>".into());
                let (submit, queue) = if serial {
                    self.emitted.insert("#proc_state".into());
                    (
                        "pruv_async::serial(env, &QUEUE, |env| advance(&QUEUE, env), ",
                        "        thread_local! { static QUEUE: Queue = Default::default(); }\n",
                    )
                } else {
                    ("pruv_async::start(env, ", "")
                };
                let hold = if lease.is_some() {
                    "(a0, watch)"
                } else {
                    "watch"
                };
                let (deliver, result) = match lease {
                    Some(Access::Write | Access::Read) => (
                        "|env, value, hold| pruv_state::settle(env, value, &mut hold.0)",
                        "napi::bindgen_prelude::Unknown<'static>",
                    ),
                    _ => ("pruv_async::keep", m.js.as_str()),
                };
                return Ok(format!(
                    r#"    #[napi(js_name = {js:?}{ts})]
    pub fn export_{name}({}) -> napi::Result<PromiseRaw<'static, {result}>> {{
{bindings}{queue}        {submit}signal, {hold}, move |{hold}| {{
            {scope}let answer = checked(|| {call})?{unwrap};
            Ok({})
        }}, {deliver})
    }}
"#,
                    params.join(", "),
                    m.expr
                ));
            }
            if let Some(access) = lease {
                self.emitted.insert("#proc_state".into());
                params.push("#[napi(ts_arg_type = \"AbortSignal\")] signal: Option<napi::bindgen_prelude::Object<'_>>".into());
                let (deliver, result) = if access == Access::Take {
                    ("pruv_async::keep", m.js.as_str())
                } else {
                    (
                        "pruv_state::settle",
                        "napi::bindgen_prelude::Unknown<'static>",
                    )
                };
                return Ok(format!(
                    r#"    #[napi(js_name = {js:?}{ts})]
    pub fn export_{name}({}) -> napi::Result<PromiseRaw<'static, {}>> {{
{bindings}        thread_local! {{ static QUEUE: Queue = Default::default(); }}
        pruv_async::serial(env, &QUEUE, |env| advance(&QUEUE, env), signal, a0, move |a0| {{
            {scope}let answer = checked(|| {call})?{unwrap};
            Ok({})
        }}, {deliver})
    }}
"#,
                    params.join(", "),
                    result,
                    m.expr
                ));
            }
            let queue = if let Some(lane) = lane {
                format!("        let queue = Some(&{lane});")
            } else if serial {
                format!("        thread_local! {{ static QUEUE: Queue = Default::default(); }}\n        let queue = Some(&QUEUE);")
            } else {
                "        let queue = None;".into()
            };
            // Keep the command closure in the libuv job even in multi-export addons.
            let submit = if proc_output {
                self.emitted.insert("#submit_output".into());
                "submit_output"
            } else {
                self.emitted.insert("#submit".into());
                "submit"
            };
            return Ok(format!(
                r#"    #[napi(js_name = {js:?}{ts})]
    pub fn export_{name}({}) -> napi::Result<PromiseRaw<'static, {}>> {{
{bindings}{queue}
        {submit}(env, queue, move || {{
{acquire}            {scope}let answer = checked(|| {call})?{unwrap};
            Ok({})
        }})
    }}
"#,
                params.join(", "),
                m.js,
                m.expr
            ));
        }
        if lease == Some(Access::Write) || m.is_external_string() {
            write!(ts, ", ts_return_type = {:?}", ts_return_type(&m.js, false)).unwrap();
        }
        // napi-rs normally builds the JS value after this wrapper returns.
        // Settle a writer here so re-entry and conversion errors see the lease.
        let (result, ok) = match lease {
            Some(Access::Write) => {
                params.insert(0, "env: napi::Env".into());
                (
                    "napi::bindgen_prelude::Unknown<'static>",
                    format!("pruv_state::settle(&env, {}, &mut a0)", m.expr),
                )
            }
            Some(Access::Read) => (
                m.js.as_str(),
                format!(
                    "let value = {};\n        a0.restore();\n        Ok(value)",
                    m.expr
                ),
            ),
            _ => (m.js.as_str(), format!("Ok({})", m.expr)),
        };
        Ok(format!("    #[napi(js_name = {js:?}{ts})]\n    pub fn export_{name}({}) -> napi::Result<{result}> {{\n{bindings}{acquire}        {scope}let answer = checked(|| {call})?{unwrap};\n        {ok}\n    }}\n", params.join(", ")))
    }

    // R-7-9a/b: one independent libuv task per call, without a FIFO or handle lane.
    // Borrowed byte slices arrive as PruvBytes. Each task holds an Arc clone.
    fn async_wrapper(&mut self, h: &Header, js: &str) -> Result<String, String> {
        let mut params = vec!["env: napi::Env".to_string()];
        let mut args = Vec::new();
        let mut bindings = String::new();
        let mut lease = None;
        for (i, (_, raw)) in h.params.iter().enumerate() {
            let ty = normalize(raw);
            let n = format!("a{i}");
            if let Some((class, access, arg)) = self.state_param(&ty) {
                if i != 0 {
                    return Err(format!("{ty} (a native state must be the first parameter)"));
                }
                params.push(format!("a0: &{class}"));
                args.push(arg.into());
                lease = Some(access);
                continue;
            }
            if ty == "&[u8]" {
                self.emitted.insert("#bytes".into());
                params.push(format!(
                    "#[napi(ts_arg_type = \"PruvBytes\")] {n}: &pruv_async::PruvBytes"
                ));
                writeln!(bindings, "        let {n} = {n}.bytes.clone();").unwrap();
                args.push(format!("{n}.as_slice()"));
                continue;
            }
            let inner = ty.trim_start_matches('&');
            match inner {
                "mut [u8]" => return Err("inout [u8] (unsupported by --napi-async)".into()),
                "Vec<u8>" => return Err("take [u8] (unsupported by --napi-async)".into()),
                _ if ty == STRINGS || self.handle(inner).is_some() => {
                    return Err(format!("{ty} (unsupported by --napi-async)"))
                }
                _ if self.has_bytes(inner, &mut HashSet::new()) => {
                    return Err(format!(
                        "{inner} (nested byte input unsupported by --napi-async)"
                    ))
                }
                _ => {}
            }
            if self.numbers(&ty, &n, true, &mut params, &mut bindings, &mut args)? {
                continue;
            }
            let m = self.map(inner, &n, Site::Input)?;
            params.push(format!("{n}: {}", m.js));
            if m.expr != n {
                writeln!(bindings, "        let {n} = {};", m.expr).unwrap();
            }
            args.push(if ty.starts_with('&') {
                format!("&{n}")
            } else {
                n
            });
        }
        params.push("#[napi(ts_arg_type = \"AbortSignal\")] signal: Option<napi::bindgen_prelude::Object<'_>>".into());
        let ret = normalize(&h.ret);
        let (ty, unwrap) = match ret
            .strip_prefix("Result<")
            .and_then(|s| s.strip_suffix('>'))
        {
            Some(parts) => (
                split_params(parts)[0],
                r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#,
            ),
            None => (ret.as_str(), ""),
        };
        let inner = ty
            .strip_prefix("Option<")
            .and_then(|t| t.strip_suffix('>'))
            .unwrap_or(ty);
        if self.handle(inner).is_some() || ty == "pruv_Process" {
            return Err(ty.into());
        }
        let m = match self.state(ty).filter(|(_, access)| *access == Access::Take) {
            Some((class, _)) => Mapping {
                expr: format!("{class} {{ slot: pruv_state::new(answer) }}"),
                js: class,
            },
            None => self.map(ty, "answer", Site::Return)?,
        };
        // The task holds the lease and drops it on the JS thread after settling. A
        // borrowed state returns to its class only when the result is delivered;
        // otherwise the dropped lease marks an inout state failed.
        let (hold, deliver, result) = match lease {
            Some(access) => {
                writeln!(bindings, "        let a0 = pruv_state::lease(&a0.slot, pruv_state::Access::{access:?})?;").unwrap();
                if access == Access::Take {
                    ("a0", "pruv_async::keep", m.js.as_str())
                } else {
                    (
                        "a0",
                        "pruv_state::settle",
                        "napi::bindgen_prelude::Unknown<'static>",
                    )
                }
            }
            None => ("()", "pruv_async::keep", m.js.as_str()),
        };
        let name = &h.name;
        // The pool owns the result before dropping inputs. JS handles are
        // created only after the JS thread checks cancellation.
        let ts = m.promise_ts();
        Ok(format!(
            r#"    #[napi(js_name = {js:?}{ts})]
    pub fn export_{name}({}) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, {}>> {{
{bindings}        pruv_async::start(env, signal, {hold}, move |{}| {{
            let answer = checked(|| super::pruv_impl::{name}({}))?{unwrap};
            Ok({})
        }}, {deliver})
    }}
"#,
            params.join(", "),
            result,
            if lease.is_some() { "a0" } else { "_" },
            args.join(", "),
            m.expr
        ))
    }

    fn has_bytes(&self, ty: &str, seen: &mut HashSet<String>) -> bool {
        let ty = ty.trim_start_matches('&');
        if matches!(ty, "Vec<u8>" | "[u8]" | "mut [u8]") {
            return true;
        }
        let item = ["Option<", "Vec<"]
            .iter()
            .find_map(|p| ty.strip_prefix(p).and_then(|s| s.strip_suffix('>')))
            .or_else(|| ty.strip_prefix('[').and_then(|s| s.strip_suffix(']')));
        if let Some(item) = item {
            return self.has_bytes(item, seen);
        }
        let Some(TypeDecl::Struct(record)) = self.program.types.iter().find(|d| d.name() == ty)
        else {
            return false;
        };
        seen.insert(ty.into())
            && record
                .fields
                .iter()
                .any(|f| self.has_bytes(&normalize(&crate::emit_common::rty(&f.ty, false)), seen))
    }
}

fn normalize(ty: &str) -> String {
    ty.replace("&'a ", "&")
        .replace("&'static ", "&")
        .replace("::std::vec::", "")
        .replace("::std::option::", "")
        .replace("::std::result::", "")
}

// Pruv escapes the Rust keyword ref in every component, including module names.
pub(crate) fn source_path(identity: &str) -> std::borrow::Cow<'_, str> {
    if !identity.contains(crate::lexer::REF_IDENT) {
        return identity.into();
    }
    identity
        .split("::")
        .map(crate::lexer::source_ident)
        .collect::<Vec<_>>()
        .join("::")
        .into()
}

// Resolve before selecting, but select before any boundary checks or monomorphization.
// Keep the encoded Rust stem for child entries, even if two JS names will collide.
pub fn select_entries(
    program: &mut Program,
    graph: Option<&mut crate::modules::G4>,
    paths: &[String],
) -> Result<(), PruvError> {
    let mut pending: HashSet<_> = paths.iter().map(String::as_str).collect();
    if let Some(g) = graph {
        crate::modules::resolve(program, g)?;
        let methods: HashSet<_> = program.methods.iter().map(|m| m.func.as_str()).collect();
        for (f, meta) in program.functions.iter().zip(&mut g.fn_meta) {
            if meta.pkg.is_some()
                || g.modules[meta.module].path.is_empty()
                || !meta.is_pub
                || !f.tparams.is_empty()
                || f.foreign.is_some()
                || f.pred
                || f.lemma
                || methods.contains(f.name.as_str())
            {
                continue;
            }
            if pending.remove(source_path(&f.name).as_ref()) {
                meta.host_entry = true;
                g.entries.push(f.name.clone());
            }
        }
    }
    if let Some(path) = pending.into_iter().min() {
        return Err(PruvError::new(
            "codegen",
            0,
            0,
            "napi_glue",
            format!("--napi-entry: no eligible child entry named {path}"),
            "use crate::module::name for a public non-generic free function",
        ));
    }
    Ok(())
}

pub struct Options<'a> {
    /// `--napi-owned-output` exposes Rust `Vec<f64>` results and result fields as
    /// `Float64Array`, and top-level owned `String` results as UTF-8 `Buffer`.
    /// Includes optional records and `Option<String>`. Inputs and string fields keep
    /// their existing types. Set to false for the default Node ABI.
    pub owned_output: bool,
    /// `--napi-external-string` keeps top-level owned String and Option<String>
    /// as JS strings, taking precedence over owned_output only for these results.
    /// Requires Node-API 10. Set to false for the default Node ABI.
    pub external_string: bool,
    /// Whether the generated module uses proc_run, including through dependencies.
    pub uses_proc_run: bool,
    /// --napi-sync public names.
    pub sync: &'a [String],
    /// Internal names of the entries selected by --napi-async (see select_async).
    pub asynchronous: &'a HashSet<String>,
    /// pruv_fs is registered with --rust-extern, so readPruvBytes can reuse it.
    pub fs_reader: bool,
    /// --napi-state public struct names.
    pub states: &'a [String],
}

// R-7-9d: map each --napi-state name to its Rust type and JS class name.
pub(crate) fn select_states(
    program: &Program,
    names: &[String],
) -> Result<HashMap<String, String>, PruvError> {
    let mut states = HashMap::new();
    for name in names {
        let fail = |detail: &str| {
            PruvError::new(
                "codegen",
                0,
                0,
                "napi_glue",
                format!("--napi-state {name}: {detail}"),
                "name a public plain struct, as crate::module::Type for a child module",
            )
        };
        let found = program.types.iter().enumerate().find(|(_, d)| {
            let rust = d.name();
            rust == name
                || program
                    .explicit
                    .as_ref()
                    .and_then(|x| x.tdisp.get(rust))
                    .is_some_and(|disp| source_path(disp) == *name)
        });
        let Some((i, TypeDecl::Struct(record))) = found else {
            return Err(fail("no struct with this name"));
        };
        if program.explicit.as_ref().is_some_and(|x| !x.type_pub[i]) {
            return Err(fail("the struct is not public"));
        }
        if record.sealed
            || record.host.is_some()
            || record.is_handle()
            || record.fields.iter().any(|f| f.borrowed)
        {
            return Err(fail("only a plain owned struct can be a native state"));
        }
        states.insert(
            record.name.clone(),
            name.rsplit("::").next().unwrap().to_string(),
        );
    }
    Ok(states)
}

// Every exported entry with the public Pruv name that --napi-sync and --napi-async use.
fn exported(program: &Program) -> Vec<(usize, std::borrow::Cow<'_, str>)> {
    // Legacy impl members are lowered into functions, then moved back into impl blocks.
    let methods: HashSet<_> = program.methods.iter().map(|m| m.func.as_str()).collect();
    let mut out = Vec::new();
    for (i, f) in program.functions.iter().enumerate() {
        let name = &f.name;
        if let Some(x) = &program.explicit {
            if !x.fns[i].host_entry || !x.fns[i].is_pub {
                continue;
            }
        } else if f.pred
            || f.lemma
            || f.trusted()
            || crate::emit_common::is_spec_fn(name)
            || methods.contains(name.as_str())
        {
            continue;
        }
        let child = program
            .explicit
            .as_ref()
            .map(|x| &x.fns[i].disp)
            .filter(|path| {
                path.strip_prefix("crate::")
                    .is_some_and(|rest| rest.contains("::"))
            });
        out.push((i, source_path(child.unwrap_or(name))));
    }
    out
}

// R-7-9a: resolve --napi-async names before Rust generation, which must not
// stream a JS array into a pool task. Returns the selected internal names.
pub fn select_async(
    program: &Program,
    sync: &[String],
    names: &[String],
) -> Result<HashSet<String>, PruvError> {
    let entries = exported(program);
    let mut selected = HashSet::new();
    let fail = |line, col, message: String, hint: &str| {
        PruvError::new("codegen", line, col, "napi_glue", message, hint)
    };
    for name in names {
        let Some(&(i, _)) = entries.iter().find(|(_, public)| public == name) else {
            let hint = if entries.iter().any(|(_, public)| {
                js_name(public.rsplit("::").next().unwrap()) == *name && public != name
            }) {
                "use the Pruv name, not the JS spelling"
            } else {
                "use the public Pruv name of an exported entry"
            };
            return Err(fail(
                0,
                0,
                format!("--napi-async: no exported entry named {name}"),
                hint,
            ));
        };
        let f = &program.functions[i];
        if sync.contains(name) {
            return Err(fail(
                f.line,
                f.col,
                format!("--napi-async {name} conflicts with --napi-sync {name}"),
                "select each entry for at most one Node calling mode",
            ));
        }
        if let Some(effect) = f.effects.iter().find(|e| *e != "alloc") {
            return Err(fail(
                f.line,
                f.col,
                format!("--napi-async {name}: effect {effect} is not allowed"),
                "select a pure or allocation-only checked entry",
            ));
        }
        selected.insert(f.name.clone());
    }
    Ok(selected)
}

pub fn glue(rs: &str, program: &Program, options: &Options<'_>) -> Result<String, PruvError> {
    emit_glue(rs, program, options, false)
}

// The typed LLVM companion has the same argument mapping and uses owned ABI
// elements directly. LLVM contract failures terminate a process, so only total,
// verified entries with unrefined parameters can use this companion.
pub fn llvm_glue(
    rs: &str,
    program: &Program,
    options: &Options<'_>,
    verified: bool,
) -> Result<String, PruvError> {
    if options.external_string {
        return Err(PruvError::new(
            "codegen",
            0,
            0,
            "napi_glue",
            "--napi-external-string cannot be combined with --also-llvm",
            "use --emit napi with the Rust backend alone",
        ));
    }
    if options.owned_output {
        return Err(PruvError::new(
            "codegen",
            0,
            0,
            "napi_glue",
            "--napi-owned-output cannot be combined with --also-llvm",
            "use --emit napi with the Rust backend alone",
        ));
    }
    for (i, _) in exported(program) {
        let f = &program.functions[i];
        if !verified
            || program.explicit.is_none()
            || program.raw_entries.is_some()
            || !options.states.is_empty()
            || !options.sync.is_empty()
            || !options.asynchronous.is_empty()
            || !f.requires.is_empty()
            || f.cost.is_some()
            || !f.effects.iter().any(|e| e == "proc")
            || !f
                .effects
                .iter()
                .all(|e| matches!(e.as_str(), "proc" | "alloc"))
            || crate::llvmgen::option_record_vec_element(&f.ret).is_none()
            || f.params.iter().any(|p| {
                p.refine.is_some()
                    || p.by_ref
                    || p.take
                    || !matches!(
                        p.ty.as_str(),
                        "i64" | "f64" | "bool" | "str" | "vec<string>"
                    )
            })
        {
            return Err(PruvError::new(
                "codegen",
                f.line,
                f.col,
                "napi_glue",
                "LLVM Node output requires verified, total proc table entries",
                "use --emit napi alone for other signatures",
            ));
        }
    }
    emit_glue(rs, program, options, true)
}

fn emit_glue(
    rs: &str,
    program: &Program,
    options: &Options<'_>,
    llvm: bool,
) -> Result<String, PruvError> {
    let headers: HashMap<_, _> = rs
        .lines()
        .filter_map(parse_header)
        .map(|h| (h.name.clone(), h))
        .collect();
    let states = select_states(program, options.states)?;
    let leases: HashSet<_> = rs
        .lines()
        .filter_map(|line| line.strip_prefix("pub(super) unsafe fn pruv_napi_lease_"))
        .filter_map(|rest| rest.split(['(', '<']).next())
        .collect();
    let mut emitter = Emitter {
        program,
        records: String::new(),
        emitted: HashSet::new(),
        states,
        taking: false,
        llvm,
        owned_output: options.owned_output,
        external_string: options.external_string,
        proc_output: false,
    };
    if emitter.owned_output {
        emitter
            .records
            .push_str("    use napi::bindgen_prelude::Float64Array;\n");
    }
    let mut names = HashSet::new();
    let mut wrappers = String::new();
    let mut workers = 0;
    let mut tasks = 0;
    let mut immediate: HashSet<_> = options.sync.iter().map(String::as_str).collect();
    for (i, public_name) in exported(program) {
        let f = &program.functions[i];
        let name = &f.name;
        let js = js_name(public_name.rsplit("::").next().unwrap());
        let error = |detail: String| {
            PruvError::new(
                "codegen",
                f.line,
                f.col,
                "napi_glue",
                format!("cannot export {public_name} to Node-API: {detail}"),
                "use a supported checked Rust entry signature",
            )
        };
        let Some(header) = headers.get(name) else {
            return Err(error(format!(
                "no checked public Rust header for ({}) -> {}",
                f.params
                    .iter()
                    .map(|p| p.ty.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                f.ret
            )));
        };
        if js.is_empty() || !names.insert(js.clone()) {
            return Err(error(format!("ambiguous JS name {js:?}")));
        }
        emitter.taking = f.params.first().is_some_and(|p| p.take);
        if options.asynchronous.contains(name) {
            emitter.proc_output = false;
            tasks += 1;
            wrappers.push_str(
                &emitter
                    .async_wrapper(header, &js)
                    .map_err(|ty| error(format!("unsupported type {ty}")))?,
            );
            continue;
        }
        let proc = f.effects.iter().any(|e| e == "proc");
        emitter.proc_output = options.external_string && options.uses_proc_run && proc;
        let inline = immediate.remove(public_name.as_ref());
        let sync_fs = inline && f.effects.iter().any(|e| e == "fs");
        if inline
            && (!(proc || sync_fs)
                || f.effects
                    .iter()
                    .any(|e| !matches!(e.as_str(), "proc" | "fs" | "alloc")))
        {
            return Err(error(
                "--napi-sync requires proc or fs with no other effects except alloc".into(),
            ));
        }
        let worker = !inline && f.effects.iter().any(|e| e != "alloc");
        workers += usize::from(worker);
        let cancel = proc && f.params.get(1).is_some_and(|p| emitter.cancel(&p.ty));
        let proc_state = proc
            && f.effects
                .iter()
                .all(|e| matches!(e.as_str(), "proc" | "alloc") || cancel && e == "fs");
        wrappers.push_str(
            &emitter
                .wrapper(
                    header,
                    &js,
                    worker,
                    proc,
                    sync_fs,
                    proc_state,
                    leases.contains(name.as_str()),
                )
                .map_err(|ty| error(format!("unsupported type {ty}")))?,
        );
    }
    // Byte-only wrappers also build against napi4. Their legacy mapping
    // treats a detached zero-length byte view like an empty Uint8Array.
    if emitter.emitted.contains("#typed_view") && !emitter.emitted.contains("#numbers") {
        emitter.records.push_str(
            "    fn attached(_: napi::sys::napi_env, _: napi::sys::napi_value) -> bool { true }\n",
        );
    }
    if emitter.emitted.contains("#process") {
        use crate::foreign_shim::{walk_stmts, Node};
        let mut interactive = false;
        for f in &program.functions {
            walk_stmts(&f.body, &mut |node| {
                if let Node::Expr(crate::ast::Expr::Call(c)) = node {
                    interactive |=
                        matches!(c.name.as_str(), "proc_spawn_stream" | "proc_spawn_pty");
                }
            });
        }
        if interactive {
            emitter.records.push_str(PROCESS_IO);
        }
    }
    let bytes = emitter.emitted.contains("#bytes");
    let reader = bytes && options.fs_reader;
    let generated = [
        ("PruvCancel", emitter.emitted.contains("#cancel")),
        ("ProcessHandle", emitter.emitted.contains("#process")),
        ("PruvBytes", bytes),
        ("emptyPruvBytes", bytes),
        ("copyPruvBytes", bytes),
        ("readPruvBytes", reader),
    ];
    let classes: Vec<_> = emitter
        .states
        .iter()
        .filter(|(ty, _)| emitter.emitted.contains(&format!("PruvState_{ty}")))
        .map(|(_, js)| (js.as_str(), true))
        .collect();
    if let Some((_, js)) = emitter
        .states
        .iter()
        .find(|(ty, _)| !emitter.emitted.contains(&format!("PruvState_{ty}")))
    {
        return Err(PruvError::new(
            "codegen",
            0,
            0,
            "napi_glue",
            format!("--napi-state {js}: no exported entry creates or receives it"),
            "return the struct from an exported entry",
        ));
    }
    let handles: Vec<_> = emitter
        .emitted
        .iter()
        .filter(|name| name.starts_with("PruvHandle_"))
        .map(|name| (name.as_str(), true))
        .collect();
    // Generated exports, state and handle classes share the JS namespace with the entries.
    for (class, used) in generated.into_iter().chain(classes).chain(handles) {
        if used && !names.insert(class.to_string()) {
            return Err(PruvError::new(
                "codegen",
                0,
                0,
                "napi_glue",
                format!("ambiguous JS name {class}"),
                "rename the entry or state type that conflicts with this export",
            ));
        }
    }
    if let Some(name) = immediate.into_iter().min() {
        return Err(PruvError::new(
            "codegen",
            0,
            0,
            "napi_glue",
            format!("--napi-sync: no exported entry named {name}"),
            "use the public Pruv function name",
        ));
    }
    if emitter.emitted.contains("#external_string") {
        let alarm = emitter.emitted.contains("#output_alarm");
        if alarm {
            emitter.records.push_str(OUTPUT_ALARM);
        }
        emitter.records.push_str(EXTERNAL_STRING);
        if alarm {
            emitter.records.push_str(
                r#"            let mut value = value;
            if let Some(recycle) = value.recycle {
                output_alarm::schedule(env);
                if matches!(value.encoding, Encoding::Wide(_)) {
                    value.recycle = None;
                    recycle(std::mem::take(&mut value.bytes));
                }
            }
"#,
            );
        }
        emitter.records.push_str(EXTERNAL_DELIVERY);
    }
    if workers != 0 {
        emitter.records.push_str(TASK);
        if emitter.emitted.contains("#submit") {
            emitter.records.push_str(SUBMIT_JOB);
        }
        if emitter.emitted.contains("#submit_output") {
            emitter.records.push_str(SUBMIT_OUTPUT);
        }
        emitter.records.push_str(SCHEDULE);
        if emitter.emitted.contains("#submit") {
            // Share tasks by result type across ordinary exports.
            emitter.records.push_str(if workers == 1 {
                "    use self::submit_job as submit;\n"
            } else {
                SHARED_SUBMIT
            });
        }
    }
    let proc_state = emitter.emitted.contains("#proc_state");
    let cooperative = emitter.emitted.contains("#cancel");
    if tasks != 0 || proc_state || cooperative {
        emitter.records.push_str(ASYNC);
        if proc_state {
            emitter.records.push_str(SERIAL_STATE);
        }
        if cooperative {
            emitter.records.push_str(COOPERATIVE);
        }
        if bytes {
            emitter.records.push_str(BYTES);
        }
        if reader {
            emitter.records.push_str(READER);
        }
        emitter.records.push_str("    }\n");
    }
    Ok(format!("{PRELUDE}{}{wrappers}}}\n", emitter.records))
}

// Only read projections may observe a lazy row. A whole-row use, a call from
// another Pruv function, or an argument that could borrow JS memory keeps the
// native Vec ABI. In particular a getter may reenter the addon.
fn record_input<'a>(
    f: &crate::ast::Function,
    program: &'a Program,
) -> Option<&'a crate::ast::StructDecl> {
    use crate::ast::Expr;
    use crate::foreign_shim::{walk_stmts, Node};
    let [p] = f.params.as_slice() else {
        return None;
    };
    let ty = p.ty.strip_prefix("vec<")?.strip_suffix('>')?;
    if p.take
        || p.mode_pos.is_some()
        || p.nominal_slice
        || p.refine.is_some()
        || f.borrow_from.is_some()
        || f.borrowed_result
        || f.cost.is_some()
        || !f.requires.is_empty()
        || !f.ensures.is_empty()
        || f.effects.iter().any(|e| e != "alloc")
    {
        return None;
    }
    let TypeDecl::Struct(r) = program.types.iter().find(|d| d.name() == ty)? else {
        return None;
    };
    if r.sealed
        || r.host.is_some()
        || !r.invariants.is_empty()
        || !r.fields.iter().any(|field| field.ty == "string")
        || r.fields
            .iter()
            .any(|field| field.borrowed || !matches!(field.ty.as_str(), "string" | "bool"))
    {
        return None;
    }
    let root = |e: &Expr| matches!(e, Expr::Var(v) if v.name == p.name);
    let get = |e: &Expr| matches!(e, Expr::Call(c) if c.name == "vec_get" && c.args.first().is_some_and(root));
    let mut aliases = HashSet::new();
    walk_stmts(&f.body, &mut |node| {
        if let Node::Let(l) = node {
            if l.borrowed && !l.mutable && get(&l.value) {
                aliases.insert(l.name.clone());
            }
        }
    });
    let alias = |e: &Expr| matches!(e, Expr::Var(v) if aliases.contains(&v.name));
    let mut other = 0i64;
    walk_stmts(&f.body, &mut |node| match node {
        Node::Expr(e) if root(e) || alias(e) => other += 1,
        Node::Expr(Expr::Call(c)) if c.name == "len" && c.args.first().is_some_and(root) => {
            other -= 1
        }
        Node::Let(l) if aliases.contains(&l.name) && get(&l.value) => other -= 1,
        Node::Expr(Expr::FieldAccess(x)) if get(&x.base) || alias(&x.base) => other -= 1,
        _ => {}
    });
    (other == 0).then_some(r)
}

const ROWS: &str = "&super::pruv_node::Rows_";

// Specialize only the concrete Rust ABI produced by the checked backend.
// Match complete declarations and the exact per-field representation guard.
// The outer length guard stays in the checked entry. Each string now checks
// the same bound on first use. Unknown layouts keep the eager ABI intact.
pub fn specialize_rows(rs: &mut String, program: &Program, asynchronous: &HashSet<String>) {
    use crate::ast::Expr;
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};
    // Match Gen::unchecked_collections: trusted functions also switch the
    // backend to checked indexing, which requires the native Vec layout.
    if crate::foreign::first_g6_use(program).is_none()
        || program.functions.iter().any(|f| f.trusted())
    {
        return;
    }
    let mut candidates = HashMap::new();
    for (i, _) in exported(program) {
        let f = &program.functions[i];
        if !asynchronous.contains(&f.name) {
            if let Some(r) = record_input(f, program) {
                candidates.insert(f.name.as_str(), (&f.params[0].name, r));
            }
        }
    }
    if candidates.is_empty() {
        return;
    }
    let mut remove = |node: Node<'_>| {
        if let Node::Expr(Expr::Call(c)) = node {
            candidates.remove(c.name.as_str());
        }
    };
    for f in &program.functions {
        walk_stmts(&f.body, &mut remove);
        for e in f.requires.iter().chain(&f.ensures) {
            walk_expr(e, &mut remove);
        }
    }
    let mut edits = Vec::new();
    let mut functions = HashMap::new();
    let mut offset = 0;
    for line in rs.split_inclusive('\n') {
        if let Some(head) = line
            .strip_prefix("fn ")
            .or_else(|| line.strip_prefix("pub fn "))
        {
            if let Some((name, _)) = head.split_once('(') {
                functions.insert(name, offset);
            }
        }
        offset += line.len();
    }
    for (name, (p, r)) in candidates {
        let ty = &r.name;
        let param = format!("{p}: &::std::vec::Vec<{ty}>");
        let view = format!("{p}: {ROWS}{ty}<'_>");
        let body = format!("{name}__pruv_body");
        let (Some(&start), Some(&entry)) = (functions.get(body.as_str()), functions.get(name))
        else {
            continue;
        };
        let Some(end) = rs[entry..].find("\n}") else {
            continue;
        };
        let checked = &rs[entry..entry + end];
        if !checked.starts_with(&format!("pub fn {name}({param})"))
            || !rs[start..].starts_with(&format!("fn {body}({param})"))
            || start >= entry
        {
            continue;
        }
        let mut guards = vec![];
        for field in r.fields.iter().filter(|x| x.ty == "string") {
            let k = &field.name;
            guards.push(format!(r#"if (pruv_elem.{k}.len() as u64) > (1u64 << 40) {{ panic!("pruv: invalid representation: {{}} (str length)", pruv_elem.{k}.len()); }}"#));
        }
        let prefix = format!("    for pruv_elem in {p}.iter() {{ ");
        let guard = checked.lines().find(|line| line.starts_with(&prefix));
        if let Some(line) = guard {
            let Some(mut rest) = line
                .strip_prefix(&prefix)
                .and_then(|s| s.strip_suffix(" }"))
            else {
                continue;
            };
            // The entry touch analysis may have omitted unused fields.
            for check in &guards {
                if let Some(tail) = rest.strip_prefix(check) {
                    rest = tail.trim_start();
                }
            }
            if !rest.is_empty() {
                continue;
            }
        }
        let mut replacement = String::new();
        let binding = format!("&{ty} = &(*unsafe {{ ({p}).get_unchecked(");
        for (i, line) in rs[start..entry].split_inclusive('\n').enumerate() {
            if i == 0 {
                replacement.push_str(&line.replacen(&param, &view, 1));
            } else if line.trim_start().starts_with("let ")
                && line
                    .split_once(": ")
                    .is_some_and(|(lhs, rhs)| !lhs.contains('=') && rhs.starts_with(&binding))
            {
                replacement.push_str(&line.replacen(
                    &binding,
                    &binding.replacen(&format!("&{ty}"), "&_", 1),
                    1,
                ));
            } else {
                replacement.push_str(line);
            }
        }
        let mut entry_text = checked.replacen(&param, &view, 1);
        if let Some(line) = guard {
            entry_text = entry_text.replacen(&format!("{line}\n"), "", 1);
        }
        replacement.push_str(&entry_text);
        edits.push((start..entry + end, replacement));
    }
    edits.sort_by_key(|(range, _)| range.start);
    for (range, new) in edits.into_iter().rev() {
        rs.replace_range(range, &new);
    }
}

// All entries sharing a record share one row layout. Only inline fields
// whose every use is a byte comparison or a direct str borrow. Other
// projections may need an actual &String, even through a private helper.
fn row_string_fields<'a>(program: &Program, r: &'a crate::ast::StructDecl) -> HashSet<&'a str> {
    use crate::ast::Expr;
    use crate::foreign_shim::{walk_stmts, Node};
    let ty = format!("vec<{}>", r.name);
    let mut uses: HashMap<_, _> = r
        .fields
        .iter()
        .filter(|f| f.ty == "string")
        .map(|f| (f.name.as_str(), 0i64))
        .collect();
    let mut count = |e: &Expr, delta| {
        if let Expr::FieldAccess(x) = e {
            if let Some(n) = uses.get_mut(x.field.as_str()) {
                *n += delta;
            }
        }
    };
    for f in &program.functions {
        if !matches!(f.params.as_slice(), [p] if p.ty == ty) {
            continue;
        }
        walk_stmts(&f.body, &mut |node| match node {
            Node::Expr(Expr::Call(c)) if c.name == "string_eq" => {
                for arg in &c.args {
                    count(arg, -1);
                }
            }
            Node::Let(l) if l.borrowed && l.ty == "str" => count(&l.value, -1),
            Node::Expr(e) => count(e, 1),
            _ => {}
        });
    }
    uses.into_iter()
        .filter_map(|(k, n)| (n != 0).then_some(k))
        .collect()
}

const ROW_STRING: &str = r#"
    pub struct RowString<'a>(RowObject<'a>, &'static std::ffi::CStr, OnceCell<String>);
    impl AsRef<str> for RowString<'_> {
        fn as_ref(&self) -> &str { self }
    }
    impl std::ops::Deref for RowString<'_> {
        type Target = String;
        fn deref(&self) -> &String {
            self.2.get_or_init(|| {
                let text: String = read_field(self.0, self.1);
                assert!((text.len() as u64) <= (1u64 << 40), "pruv: invalid representation: str length");
                text
            })
        }
    }
"#;

const LAZY_ROWS: &str = r#"
    use std::{cell::{OnceCell, RefCell}, rc::Rc};
    use napi::bindgen_prelude::{JsObjectValue, Object as RowObject};

    fn read_field<T: napi::bindgen_prelude::FromNapiValue>(row: RowObject<'_>, key: &std::ffi::CStr) -> T {
        row.get_c_named_property_unchecked(key).unwrap_or_else(|_| std::panic::resume_unwind(
            Box::new(format!("pruv: invalid representation: field {key:?}"))))
    }

    pub struct Text<'a>(RowObject<'a>, &'static std::ffi::CStr, OnceCell<InputText>);
    impl AsRef<str> for Text<'_> {
        fn as_ref(&self) -> &str { self }
    }
    impl Text<'_> {
        #[allow(dead_code)]
        pub fn as_str(&self) -> &str { self }
    }
    impl std::ops::Deref for Text<'_> {
        type Target = str;
        fn deref(&self) -> &str {
            self.2.get_or_init(|| {
                let text: InputText = read_field(self.0, self.1);
                assert!((text.as_str().len() as u64) <= (1u64 << 40), "pruv: invalid representation: str length");
                text
            }).as_str()
        }
    }

    pub struct Rows<'a, R> {
        array: napi::bindgen_prelude::Array<'a>,
        // A short scan can retain both the fallback and the selected row
        // without allocating a map or initializing its random state.
        inline: [OnceCell<(usize, R)>; 2],
        rest: OnceCell<RefCell<std::collections::HashMap<usize, Rc<R>>>>,
    }
    pub enum RowRef<'a, R> { Inline(&'a R), Other(Rc<R>) }
    impl<R> std::ops::Deref for RowRef<'_, R> {
        type Target = R;
        fn deref(&self) -> &R {
            match self { Self::Inline(r) => r, Self::Other(r) => r }
        }
    }
    impl<'a, R: From<RowObject<'a>>> Rows<'a, R> {
        pub fn len(&self) -> usize { self.array.len() as usize }
        // The backend emits a dereferenced get_unchecked. The array can change
        // inside a getter, so still use a checked JS read at the snapshot index.
        pub unsafe fn get_unchecked(&self, i: usize) -> RowRef<'_, R> {
            let load = || {
                let obj = self.array.get::<RowObject<'a>>(i as u32).ok().flatten().unwrap_or_else(||
                    std::panic::resume_unwind(Box::new(format!("pruv: invalid representation: row {i}"))));
                R::from(obj)
            };
            for slot in &self.inline {
                let (index, row) = slot.get_or_init(|| (i, load()));
                if *index == i { return RowRef::Inline(row); }
            }
            let rest = self.rest.get_or_init(Default::default);
            RowRef::Other(rest.borrow_mut().entry(i).or_insert_with(|| Rc::new(load())).clone())
        }
    }
"#;

// Use the same checked entry and the same lazy element-length checks as Rust.
// A JS getter can run arbitrary code. Only fetch each index once, and never
// stream alongside a second argument (which might borrow mutable JS storage).
pub(crate) fn streams(
    program: &Program,
    lazy: &HashSet<(String, String)>,
) -> HashMap<String, String> {
    use crate::ast::{Expr, Stmt};
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};

    // The first let below always consumes this iteration's element. After it,
    // a branch may finish the entry, but cannot skip or repeat a later read.
    fn scan_body(body: &[Stmt], result: bool) -> bool {
        body.iter().all(|s| match s {
            Stmt::Let(_) | Stmt::Assign(_) | Stmt::ExprStmt(_) => true,
            // Plain return values may encode a sentinel (e.g. an empty byte buffer).
            // For Result, require an explicit error rather than skipping checks on success.
            Stmt::Return(r) => {
                !result || matches!(&r.value, Some(Expr::Ctor(c)) if c.name == "Err")
            }
            Stmt::If(i) => scan_body(&i.then, result) && scan_body(&i.els, result),
            _ => false,
        })
    }

    let mut candidates = HashMap::new();
    for f in &program.functions {
        let [p] = f.params.as_slice() else { continue };
        // Conversion can still fail on a later element. Do not expose effects
        // (for example, printing) before all argument checks have succeeded.
        if f.effects.iter().any(|effect| effect != "alloc") {
            continue;
        }
        let key = (f.name.clone(), p.name.clone());
        if p.ty != "vec<string>" || !lazy.contains(&key) || f.borrow_from.is_some() {
            continue;
        }
        let input = |e: &Expr| matches!(e, Expr::Var(v) if v.name == p.name);
        // Count every occurrence, including contracts and loop annotations.
        // Only len(input) and one executable vec_get(input, i) may mention it.
        let (mut uses, mut lengths) = (0, 0);
        let mut visit = |n: Node<'_>| {
            if let Node::Expr(e) = n {
                uses += usize::from(input(e));
                if matches!(e, Expr::Call(c) if c.name == "len" && c.args.first().is_some_and(input))
                {
                    lengths += 1;
                }
            }
        };
        for e in f.requires.iter().chain(&f.ensures) {
            walk_expr(e, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        if uses != lengths + 1 {
            continue;
        }
        // Simple statements, then a complete ascending range. The read's
        // temporary lives through its consuming call, never beyond the let.
        let Some(Stmt::If(i)) = f
            .body
            .iter()
            .find(|s| !matches!(s, Stmt::Let(_) | Stmt::Assign(_) | Stmt::ExprStmt(_)))
        else {
            continue;
        };
        let Some(w) = crate::check::for_loop_of(i) else {
            continue;
        };
        let Some(head) = &w.for_head else { continue };
        let [Stmt::Let(lo), Stmt::Let(hi), Stmt::Let(_), Stmt::While(_)] = i.then.as_slice() else {
            continue;
        };
        if head.slice
            || head.rev
            || !matches!(&lo.value, Expr::IntLit(n) if n.value == "0")
            || !matches!(&hi.value, Expr::Call(c) if c.name == "len" && c.args.first().is_some_and(input))
            || !scan_body(&w.body, f.ret == "result" || f.ret.starts_with("result<"))
        {
            continue;
        }
        let Some(Stmt::Let(first)) = w.body.first() else {
            continue;
        };
        let Expr::Call(call) = &first.value else {
            continue;
        };
        if first.ghost
            || first.borrowed
            || crate::intwidth::of(&first.ty).is_none()
            || (call.name != "len"
                && !program
                    .functions
                    .iter()
                    .any(|callee| callee.name == call.name))
        {
            continue;
        }
        if call.args.iter().any(|a| matches!(a, Expr::Call(get) if get.name == "vec_get"
            && get.ty.as_deref() == Some("str")
            && matches!(get.args.as_slice(), [v, Expr::Var(index)] if input(v) && index.name == head.var)))
        {
            candidates.insert(key.0, key.1);
        }
    }
    // Internal calls still pass native Vecs, including calls from other entries.
    if !candidates.is_empty() {
        let mut remove = |n: Node<'_>| {
            if let Node::Expr(Expr::Call(c)) = n {
                candidates.remove(&c.name);
            }
        };
        for f in &program.functions {
            walk_stmts(&f.body, &mut remove);
            for e in f.requires.iter().chain(&f.ensures) {
                walk_expr(e, &mut remove);
            }
        }
    }
    candidates
}

pub(crate) const STRINGS: &str = "&super::pruv_node::Strings<'_>";
const STREAM: &str = r#"
    pub struct Strings<'a>(Array<'a>);

    impl Strings<'_> {
        pub fn len(&self) -> usize { self.0.len() as usize }

        #[inline]
        pub fn read(&self, i: u32) -> String {
            match self.0.get::<String>(i) {
                Ok(Some(s)) => s,
                // Unwind to checked() without running the host's panic hook.
                _ => std::panic::resume_unwind(Box::new(format!(
                    "pruv: invalid representation: expected string at index {i}"))),
            }
        }
    }
"#;

// Env::spawn schedules a napi-rs Task on libuv. Only the active call occupies
// a worker. A queued promise adopts the next task's promise on the JS thread.
const TASK: &str = r#"
    use napi::{Env, JsValue, bindgen_prelude::{PromiseRaw, ToNapiValue, TypeName}};
    type Start = Box<dyn FnOnce(&Env) -> (bool, napi::Result<()>)>;
    type Queue = std::cell::RefCell<Option<std::collections::VecDeque<Start>>>;
    type Lane = &'static std::thread::LocalKey<Queue>;

    struct Job<F> {
        run: Option<F>,
        queue: Option<Lane>,
    }

    impl<T: Send + ToNapiValue + TypeName + 'static, F: FnOnce() -> napi::Result<T> + Send + 'static> napi::Task for Job<F> {
        type Output = T;
        type JsValue = T;
        fn compute(&mut self) -> napi::Result<T> { self.run.take().unwrap()() }
        fn resolve(&mut self, _: Env, value: T) -> napi::Result<T> { Ok(value) }
        fn finally(self, env: Env) -> napi::Result<()> {
            if let Some(q) = self.queue { advance(q, &env)?; }
            Ok(())
        }
    }

    fn advance(queue: Lane, env: &Env) -> napi::Result<()> {
        let mut result = Ok(());
        loop {
            let next = queue.with(|q| {
                let mut state = q.borrow_mut();
                let next = state.as_mut()?.pop_front();
                if next.is_none() { *state = None; }
                next
            });
            let Some(start) = next else { return result };
            // A failed submission has no finally callback. Keep draining even if
            // rejecting the deferred also failed. A started task owns the lane.
            let (started, settled) = start(env);
            result = result.and(settled);
            if started { return result; }
        }
    }

"#;

const SUBMIT_JOB: &str = r#"    fn submit_job<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let job = Job { run: Some(run), queue };
        schedule(env, queue, move |env| env.spawn(job).map(|work| work.promise_object()))
    }

"#;

const SUBMIT_OUTPUT: &str = r#"
    // The default task promise doubles as the async resource. Node keeps it through the await
    // continuation, even after JS has let go of the string. Deferred mode uses it only as a
    // completion signal. A null result keeps the task's own promise in workers and embedders.
    struct OutputJob<F> { job: Job<F>, result: napi::sys::napi_deferred }
    // As with the queue, compute never touches the JS-thread-only deferred.
    unsafe impl<F: Send> Send for OutputJob<F> {}

    impl<T: Send + ToNapiValue + TypeName + 'static, F: FnOnce() -> napi::Result<T> + Send + 'static> napi::Task for OutputJob<F> {
        type Output = T;
        type JsValue = napi::bindgen_prelude::Either<T, ()>;
        fn compute(&mut self) -> napi::Result<T> { self.job.compute() }
        fn resolve(&mut self, env: Env, value: T) -> napi::Result<Self::JsValue> {
            if self.result.is_null() { return Ok(Self::JsValue::A(value)); }
            // Close the temporary string handle before Node runs microtasks.
            env.run_in_scope(|| {
                let converted = unsafe { ToNapiValue::to_napi_value(env.raw(), value) };
                // A JS exception takes precedence over the conversion status.
                let mut pending = false;
                napi::check_status!(unsafe { napi::sys::napi_is_exception_pending(env.raw(), &mut pending) })?;
                if pending {
                    let mut reason = std::ptr::null_mut();
                    napi::check_status!(unsafe { napi::sys::napi_get_and_clear_last_exception(env.raw(), &mut reason) })?;
                    napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), self.result, reason) })?;
                    return Ok(Self::JsValue::B(()));
                }
                match converted {
                    Ok(v) => napi::check_status!(unsafe { napi::sys::napi_resolve_deferred(env.raw(), self.result, v) }).map(Self::JsValue::B),
                    Err(e) => self.reject(Env::from_raw(env.raw()), e),
                }
            })
        }
        fn reject(&mut self, env: Env, error: napi::Error) -> napi::Result<Self::JsValue> {
            if self.result.is_null() { return Err(error); }
            let reason = unsafe { ToNapiValue::to_napi_value(env.raw(), error) }?;
            napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), self.result, reason) }).map(Self::JsValue::B)
        }
        fn finally(self, env: Env) -> napi::Result<()> { self.job.finally(env) }
    }

    fn submit_output<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let job = Job { run: Some(run), queue };
        schedule(env, queue, move |env| {
            let (mut result, mut promise) = (std::ptr::null_mut(), std::ptr::null_mut());
            if napi::bindgen_prelude::async_task_promise_settle_mode(env.raw()) == "deferred" {
                napi::check_status!(unsafe { napi::sys::napi_create_promise(env.raw(), &mut result, &mut promise) })?;
            }
            // Share napi-rs's execute and complete callbacks across both modes.
            match env.spawn(OutputJob { job, result }) {
                Ok(work) if result.is_null() => Ok(PromiseRaw::new(env.raw(), work.promise_object().raw())),
                Ok(_) => Ok(PromiseRaw::new(env.raw(), promise)),
                Err(error) if result.is_null() => Err(error),
                Err(error) => {
                    // No caller received this promise. Release its deferred.
                    let mut nil = std::ptr::null_mut();
                    if unsafe { napi::sys::napi_get_undefined(env.raw(), &mut nil) } == napi::sys::Status::napi_ok {
                        unsafe { napi::sys::napi_resolve_deferred(env.raw(), result, nil) };
                    }
                    Err(error)
                }
            }
        })
    }

"#;

const SCHEDULE: &str = r#"    fn schedule<T: ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        spawn: impl FnOnce(&Env) -> napi::Result<PromiseRaw<'static, T>> + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        if let Some(q) = queue {
            let busy = q.with(|q| {
                let mut state = q.borrow_mut();
                if state.is_some() { return true; }
                *state = Some(Default::default());
                false
            });
            if busy {
                let mut deferred = std::ptr::null_mut();
                let mut promise = std::ptr::null_mut();
                // Only the deferred handle survives this callback, in the JS
                // thread's FIFO. No JS references cross to the pool.
                napi::check_status!(unsafe { napi::sys::napi_create_promise(env.raw(), &mut deferred, &mut promise) })?;
                q.with(|q| q.borrow_mut().as_mut().unwrap().push_back(Box::new(move |env| {
                    match spawn(env) {
                        Ok(work) => {
                            let p = work.value().value;
                            (true, napi::check_status!(unsafe { napi::sys::napi_resolve_deferred(env.raw(), deferred, p) }))
                        }
                        Err(e) => {
                            let rejected = unsafe { ToNapiValue::to_napi_value(env.raw(), e) }.and_then(|err| {
                                napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), deferred, err) })
                            });
                            (false, rejected)
                        }
                    }
                })));
                return Ok(PromiseRaw::new(env.raw(), promise));
            }
        }
        match spawn(&env) {
            Ok(work) => Ok(work),
            Err(e) => {
                if let Some(q) = queue { advance(q, &env)?; }
                Err(e)
            }
        }
    }
"#;

const SHARED_SUBMIT: &str = r#"
    fn submit<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let run: Box<dyn FnOnce() -> napi::Result<T> + Send> = Box::new(run);
        submit_job(env, queue, run)
    }
"#;

// R-7-9d: a native state class owns its Pruv value between calls. Each call
// leases the value: a take consumes it, a borrow returns it after the call. A
// call that fails or is cancelled after it received a mutable borrow leaves the
// state failed. A call that never started gives the value back. An asynchronous
// call drops its lease on the JS thread, after its Promise settles.
const STATE: &str = r#"
    mod pruv_state {
        use std::sync::{Arc, Mutex, MutexGuard};

        pub enum Slot<S> { Ready(S), Busy, Failed, Consumed }
        pub type Shared<S> = Arc<Mutex<Slot<S>>>;

        #[derive(Clone, Copy, PartialEq)]
        pub enum Access { Take, Read, Write }

        pub fn new<S>(value: S) -> Shared<S> {
            Arc::new(Mutex::new(Slot::Ready(value)))
        }

        fn lock<S>(slot: &Shared<S>) -> MutexGuard<'_, Slot<S>> {
            slot.lock().unwrap_or_else(|e| e.into_inner())
        }

        pub struct Lease<S> {
            slot: Shared<S>,
            value: Option<S>,
            access: Access,
            lent: bool,
        }

        pub fn lease<S>(slot: &Shared<S>, access: Access) -> napi::Result<Lease<S>> {
            let mut guard = lock(slot);
            let held = if access == Access::Take { Slot::Consumed } else { Slot::Busy };
            match std::mem::replace(&mut *guard, held) {
                Slot::Ready(value) => Ok(Lease { slot: slot.clone(), value: Some(value), access, lent: false }),
                other => {
                    let reason = match &other {
                        Slot::Busy => "state busy",
                        Slot::Failed => "state failed",
                        _ => "state consumed",
                    };
                    *guard = other;
                    Err(napi::Error::new(napi::Status::InvalidArg, reason.to_owned()))
                }
            }
        }

        impl<S> Lease<S> {
            pub fn get(&mut self) -> &mut S {
                self.lent = true;
                self.value.as_mut().unwrap()
            }
            pub fn take(&mut self) -> S {
                self.lent = true;
                self.value.take().unwrap()
            }
            pub fn restore(&mut self) {
                if let Some(value) = self.value.take() {
                    *lock(&self.slot) = Slot::Ready(value);
                }
            }
        }

        impl<S> Drop for Lease<S> {
            fn drop(&mut self) {
                if let Some(value) = self.value.take() {
                    let intact = !self.lent || self.access == Access::Read;
                    *lock(&self.slot) = if intact { Slot::Ready(value) } else { Slot::Failed };
                }
            }
        }

        // Convert under the lease, so re-entry sees Busy and a conversion
        // error drops a lent writer as Failed. Only pass the JS handle on.
        pub fn settle<J: napi::bindgen_prelude::ToNapiValue, S>(env: &napi::Env, value: J, lease: &mut Lease<S>)
            -> napi::Result<napi::bindgen_prelude::Unknown<'static>>
        {
            use napi::bindgen_prelude::{FromNapiValue, Unknown};
            let raw = unsafe { J::to_napi_value(env.raw(), value)? };
            let converted = unsafe { Unknown::from_napi_value(env.raw(), raw)? };
            lease.restore();
            Ok(converted)
        }
    }
"#;

// R-7-9a/c: each --napi-async call is one libuv task with no FIFO. A per-call
// AbortSignal.any keeps the caller's onabort. The flag only controls delivery:
// a checked call that has started runs to completion, then its result is dropped.
const ASYNC: &str = r#"
    pub mod pruv_async {
        use napi::bindgen_prelude::{AbortSignal, AsyncTask, FromNapiValue, JsObjectValue, Object, PromiseRaw, ToNapiValue, TypeName, Unknown};
        use napi::{check_status, sys, Env, JsValue};
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

        // `hold` (a state lease or ()) lives in the task, so napi-rs drops it on the JS
        // thread after settling. A state never looks free while its Promise is pending.
        pub struct Call<H, T, J, F> {
            run: Option<F>,
            hold: H,
            deliver: fn(&Env, T, &mut H) -> napi::Result<J>,
            cancelled: Arc<AtomicBool>,
            signal: SignalRef,
            finish: Option<fn(&Env) -> napi::Result<()>>,
        }

        // The derived signal. Only the JS thread creates or deletes this reference.
        struct SignalRef(sys::napi_ref);
        unsafe impl Send for SignalRef {}

        fn cancelled() -> napi::Error {
            napi::Error::new(napi::Status::Cancelled, "AbortError".to_owned())
        }

        // The same shape as napi-rs's rejection for work cancelled before it ran.
        fn abort_value(env: sys::napi_env) -> napi::Result<sys::napi_value> {
            let env = Env::from_raw(env);
            let mut error = env.create_error(cancelled())?;
            error.set_named_property("name", "AbortError")?;
            Ok(error.raw())
        }

        fn abort_error(env: &Env) -> napi::Error {
            match abort_value(env.raw()).and_then(|v| unsafe { Unknown::from_napi_value(env.raw(), v) }) {
                Ok(error) => napi::Error::from(error),
                Err(e) => e,
            }
        }

        impl<H: Send, T: Send + 'static, J: ToNapiValue + TypeName, F: FnOnce(&mut H) -> napi::Result<T> + Send> napi::Task for Call<H, T, J, F> {
            type Output = T;
            type JsValue = J;
            fn compute(&mut self) -> napi::Result<T> {
                let run = self.run.take().unwrap();
                if self.cancelled.load(Ordering::Acquire) {
                    return Err(cancelled());
                }
                let value = run(&mut self.hold);
                if self.cancelled.load(Ordering::Acquire) {
                    return Err(cancelled());
                }
                value
            }
            fn resolve(&mut self, env: Env, value: T) -> napi::Result<J> {
                if self.cancelled.load(Ordering::Acquire) {
                    drop(value);
                    return Err(abort_error(&env));
                }
                (self.deliver)(&env, value, &mut self.hold)
            }
            fn reject(&mut self, env: Env, error: napi::Error) -> napi::Result<J> {
                Err(if self.cancelled.load(Ordering::Acquire) { abort_error(&env) } else { error })
            }
            fn finally(self, env: Env) -> napi::Result<()> {
                release(env.raw(), &self.signal);
                let finish = self.finish;
                drop(self);
                if let Some(next) = finish { next(&env)?; }
                Ok(())
            }
        }

        fn event(env: sys::napi_env, signal: sys::napi_value, method: &std::ffi::CStr) -> napi::Result<()> {
            unsafe {
                let mut function = std::ptr::null_mut();
                let mut args = [std::ptr::null_mut(); 2];
                check_status!(sys::napi_get_named_property(env, signal, method.as_ptr(), &mut function))?;
                check_status!(sys::napi_create_string_utf8(env, c"abort".as_ptr(), 5, &mut args[0]))?;
                check_status!(sys::napi_get_named_property(env, signal, c"onabort".as_ptr(), &mut args[1]))?;
                check_status!(sys::napi_call_function(env, signal, function, args.len(), args.as_ptr(), std::ptr::null_mut()))?;
            }
            Ok(())
        }

        // Node keeps the EventHandler wrapper even after onabort = null.
        // Capture napi-rs's function in an own data property on our private
        // signal so add/removeEventListener receive the very same function.
        fn listen(env: sys::napi_env, signal: sys::napi_value) -> napi::Result<(AbortSignal, SignalRef)> {
            unsafe {
                let mut null = std::ptr::null_mut();
                check_status!(sys::napi_get_null(env, &mut null))?;
                let slot = sys::napi_property_descriptor {
                    utf8name: c"onabort".as_ptr(), name: std::ptr::null_mut(), method: None,
                    getter: None, setter: None, value: null, attributes: sys::PropertyAttributes::writable,
                    data: std::ptr::null_mut(),
                };
                check_status!(sys::napi_define_properties(env, signal, 1, &slot))?;
                let listener = AbortSignal::from_napi_value(env, signal)?;
                let mut reference = std::ptr::null_mut();
                check_status!(sys::napi_create_reference(env, signal, 1, &mut reference))?;
                let reference = SignalRef(reference);
                if let Err(e) = event(env, signal, c"addEventListener") {
                    release(env, &reference);
                    return Err(e);
                }
                Ok((listener, reference))
            }
        }

        fn release(env: sys::napi_env, signal: &SignalRef) {
            if signal.0.is_null() {
                return;
            }
            unsafe {
                let mut value = std::ptr::null_mut();
                let mut null = std::ptr::null_mut();
                if sys::napi_get_reference_value(env, signal.0, &mut value) == sys::Status::napi_ok && !value.is_null()
                    && sys::napi_get_null(env, &mut null) == sys::Status::napi_ok
                {
                    let _ = event(env, value, c"removeEventListener");
                    sys::napi_set_named_property(env, value, c"onabort".as_ptr(), null);
                }
                sys::napi_delete_reference(env, signal.0);
            }
        }

        pub fn keep<T, H>(_: &Env, value: T, _: &mut H) -> napi::Result<T> {
            Ok(value)
        }

        fn rejected<J>(env: sys::napi_env) -> napi::Result<PromiseRaw<'static, J>> {
            let mut deferred = std::ptr::null_mut();
            let mut promise = std::ptr::null_mut();
            check_status!(unsafe { sys::napi_create_promise(env, &mut deferred, &mut promise) })?;
            let reason = abort_value(env)?;
            check_status!(unsafe { sys::napi_reject_deferred(env, deferred, reason) })?;
            Ok(PromiseRaw::new(env, promise))
        }

        // AbortSignal.any returns a per-call signal that napi-rs may own. Its TypeError for
        // anything but an AbortSignal becomes InvalidArg, with no exception left pending.
        fn derive(env: sys::napi_env, signal: sys::napi_value) -> napi::Result<sys::napi_value> {
            unsafe {
                let mut global = std::ptr::null_mut();
                let mut class = std::ptr::null_mut();
                let mut any = std::ptr::null_mut();
                let mut list = std::ptr::null_mut();
                let mut derived = std::ptr::null_mut();
                check_status!(sys::napi_get_global(env, &mut global))?;
                check_status!(sys::napi_get_named_property(env, global, c"AbortSignal".as_ptr(), &mut class))?;
                check_status!(sys::napi_get_named_property(env, class, c"any".as_ptr(), &mut any))?;
                check_status!(sys::napi_create_array_with_length(env, 1, &mut list))?;
                check_status!(sys::napi_set_element(env, list, 0, signal))?;
                if sys::napi_call_function(env, class, any, 1, &list, &mut derived) != sys::Status::napi_ok {
                    let mut error = std::ptr::null_mut();
                    sys::napi_get_and_clear_last_exception(env, &mut error);
                    return Err(napi::Error::new(napi::Status::InvalidArg, "expected an AbortSignal".to_owned()));
                }
                Ok(derived)
            }
        }

        fn aborted(env: sys::napi_env, signal: sys::napi_value) -> napi::Result<bool> {
            let mut value = std::ptr::null_mut();
            let mut flag = false;
            check_status!(unsafe { sys::napi_get_named_property(env, signal, c"aborted".as_ptr(), &mut value) })?;
            check_status!(unsafe { sys::napi_get_value_bool(env, value, &mut flag) })?;
            Ok(flag)
        }

        pub fn start<H, T, J, F>(env: Env, signal: Option<Object<'_>>, hold: H, run: F, deliver: fn(&Env, T, &mut H) -> napi::Result<J>)
            -> napi::Result<PromiseRaw<'static, J>>
        where
            H: Send + 'static,
            T: Send + 'static,
            J: ToNapiValue + TypeName + 'static,
            F: FnOnce(&mut H) -> napi::Result<T> + Send + 'static,
        {
            let raw = env.raw();
            let derived = signal.map(|s| derive(raw, s.raw())).transpose()?;
            if let Some(v) = derived {
                if aborted(raw, v)? { return rejected(raw); }
            }
            launch(raw, derived, hold, run, deliver, None)
        }

        fn launch<H, T, J, F>(raw: sys::napi_env, signal: Option<sys::napi_value>, hold: H, run: F,
            deliver: fn(&Env, T, &mut H) -> napi::Result<J>, finish: Option<fn(&Env) -> napi::Result<()>>)
            -> napi::Result<PromiseRaw<'static, J>>
        where
            H: Send + 'static,
            T: Send + 'static,
            J: ToNapiValue + TypeName + 'static,
            F: FnOnce(&mut H) -> napi::Result<T> + Send + 'static,
        {
            let cancelled = Arc::new(AtomicBool::new(false));
            let (abort, reference) = match signal {
                None => (None, SignalRef(std::ptr::null_mut())),
                Some(derived) => {
                    // Callers have checked cancellation. An Ok here must
                    // own a submitted task and its finally callback.
                    let (abort, reference) = listen(raw, derived)?;
                    let flag = cancelled.clone();
                    abort.on_abort(move || flag.store(true, Ordering::Release));
                    (Some(abort), reference)
                }
            };
            let call = Call { run: Some(run), hold, deliver, cancelled, signal: SignalRef(reference.0), finish };
            match unsafe { ToNapiValue::to_napi_value(raw, AsyncTask::with_optional_signal(call, abort)) } {
                Ok(promise) => Ok(PromiseRaw::new(raw, promise)),
                Err(e) => {
                    release(raw, &reference);
                    Err(e)
                }
            }
        }
"#;

// R-7-9e. Never pass the cooperative signal to AsyncTask: it only changes
// the value observed by checked code, independently of delivery cancellation.
const COOPERATIVE: &str = r#"
        #[napi_derive::napi]
        pub struct PruvCancel {
            flag: Arc<::pruv_fs::Cancel>,
        }

        #[napi_derive::napi]
        impl PruvCancel {
            #[napi(constructor)]
            pub fn new() -> Self {
                Self { flag: Arc::new(::pruv_fs::new_cancel(-1)) }
            }
            #[napi]
            pub fn cancel(&self) { self.flag.cancel(); }
        }

        pub(super) type StopInput<'a> = napi::bindgen_prelude::Either<
            napi::bindgen_prelude::ClassInstance<'a, PruvCancel>, Object<'a>>;

        pub(super) struct Watch {
            pub(super) flag: Arc<::pruv_fs::Cancel>,
            env: sys::napi_env,
            signal: SignalRef,
        }
        // Only the task's hold owns this guard. Compute borrows the flag.
        // Submission failures, skipped FIFO entries and finally all drop
        // the hold on the originating JS thread, never on a pool thread.
        unsafe impl Send for Watch {}
        impl Drop for Watch {
            fn drop(&mut self) { release(self.env, &self.signal); }
        }

        pub(super) fn watch(env: &Env, input: StopInput<'_>) -> napi::Result<Watch> {
            let raw = env.raw();
            let signal = match input {
                StopInput::A(token) => return Ok(Watch {
                    flag: token.flag.clone(), env: raw, signal: SignalRef(std::ptr::null_mut()),
                }),
                StopInput::B(signal) => signal,
            };
            let derived = derive(raw, signal.raw())?;
            let (listener, signal) = listen(raw, derived)?;
            let watch = Watch { flag: Arc::new(::pruv_fs::new_cancel(-1)), env: raw, signal };
            let flag = watch.flag.clone();
            listener.on_abort(move || flag.cancel());
            Ok(watch)
        }
"#;

// Hold a derived signal only on the JS thread until the proc lane is free.
// Install napi-rs's cancellation handler only when libuv receives the work.
const SERIAL_STATE: &str = r#"
        struct PendingSignal(sys::napi_env, sys::napi_ref);
        impl Drop for PendingSignal {
            fn drop(&mut self) { unsafe { sys::napi_delete_reference(self.0, self.1); } }
        }
        impl PendingSignal {
            fn value(&self) -> napi::Result<sys::napi_value> {
                let mut v = std::ptr::null_mut();
                check_status!(unsafe { sys::napi_get_reference_value(self.0, self.1, &mut v) })?;
                Ok(v)
            }
        }

        pub fn serial<H, T, J, F>(env: Env, lane: super::Lane, finish: fn(&Env) -> napi::Result<()>,
            signal: Option<Object<'_>>, hold: H, run: F, deliver: fn(&Env, T, &mut H) -> napi::Result<J>)
            -> napi::Result<PromiseRaw<'static, J>>
        where
            H: Send + 'static,
            T: Send + 'static,
            J: ToNapiValue + TypeName + 'static,
            F: FnOnce(&mut H) -> napi::Result<T> + Send + 'static,
        {
            let raw = env.raw();
            let pending = if let Some(signal) = signal {
                let derived = derive(raw, signal.raw())?;
                if aborted(raw, derived)? { return rejected(raw); }
                let mut reference = std::ptr::null_mut();
                check_status!(unsafe { sys::napi_create_reference(raw, derived, 1, &mut reference) })?;
                Some(PendingSignal(raw, reference))
            } else { None };
            super::schedule(env, Some(lane), move |env| {
                let derived = pending.as_ref().map(PendingSignal::value).transpose()?;
                // A skipped call has no finally callback. Let advance drain the FIFO.
                if let Some(v) = derived {
                    if aborted(env.raw(), v)? { return Err(abort_error(env)); }
                }
                launch(env.raw(), derived, hold, run, deliver, Some(finish))
            })
        }
"#;

// R-7-9b: immutable native bytes. Instances are frozen, type-tagged (Node-API 8)
// and expose only byteLength. Every empty value is one shared object per env.
const BYTES: &str = r#"
        use napi_derive::napi;
        // PruvBytes needs object type tags: build the addon with napi8 or later.
        #[allow(unused_imports)]
        use napi::sys::napi_check_object_type_tag as _;

        #[napi]
        pub struct PruvBytes {
            pub(super) bytes: Arc<Vec<u8>>,
        }

        #[napi]
        impl PruvBytes {
            #[napi(getter, js_name = "byteLength")]
            pub fn byte_length(&self) -> f64 {
                self.bytes.len() as f64
            }
        }

        thread_local! { static SHARED: std::cell::RefCell<Vec<(usize, usize)>> = const { std::cell::RefCell::new(Vec::new()) }; }

        unsafe extern "C" fn forget(env: *mut std::ffi::c_void) {
            let _ = SHARED.try_with(|s| s.borrow_mut().retain(|&(e, _)| e != env as usize));
        }

        fn instance(env: sys::napi_env, bytes: Arc<Vec<u8>>) -> napi::Result<sys::napi_value> {
            let value = unsafe { ToNapiValue::to_napi_value(env, PruvBytes { bytes }) }?;
            check_status!(unsafe { sys::napi_object_freeze(env, value) })?;
            Ok(value)
        }

        fn empty(env: sys::napi_env) -> napi::Result<sys::napi_value> {
            let mut value = std::ptr::null_mut();
            if let Some(r) = SHARED.with(|s| s.borrow().iter().find(|&&(e, _)| e == env as usize).map(|&(_, r)| r)) {
                check_status!(unsafe { sys::napi_get_reference_value(env, r as sys::napi_ref, &mut value) })?;
                return Ok(value);
            }
            value = instance(env, Arc::new(Vec::new()))?;
            let mut r = std::ptr::null_mut();
            check_status!(unsafe { sys::napi_create_reference(env, value, 1, &mut r) })?;
            check_status!(unsafe { sys::napi_add_env_cleanup_hook(env, Some(forget), env.cast()) })?;
            SHARED.with(|s| s.borrow_mut().push((env as usize, r as usize)));
            Ok(value)
        }

        pub fn bytes(env: sys::napi_env, bytes: Arc<Vec<u8>>) -> napi::Result<sys::napi_value> {
            if bytes.is_empty() { empty(env) } else { instance(env, bytes) }
        }

        fn invalid(message: &str) -> napi::Error {
            napi::Error::new(napi::Status::InvalidArg, message.to_owned())
        }

        // A non-negative safe integer, or None for undefined.
        pub fn count(value: Option<f64>, what: &str) -> napi::Result<Option<u64>> {
            match value {
                None => Ok(None),
                Some(n) if (0.0..=9007199254740991.0).contains(&n) && n as u64 as f64 == n => Ok(Some(n as u64)),
                Some(_) => Err(invalid(&format!("expected a non-negative safe integer {what}"))),
            }
        }

        #[napi(js_name = "emptyPruvBytes", ts_return_type = "PruvBytes")]
        pub fn empty_pruv_bytes(env: Env) -> napi::Result<Unknown<'static>> {
            let value = empty(env.raw())?;
            unsafe { Unknown::from_napi_value(env.raw(), value) }
        }

        // The one explicit copy. Only the caller's limit caps the length.
        #[napi(js_name = "copyPruvBytes", ts_return_type = "PruvBytes")]
        pub fn copy_pruv_bytes(env: Env, #[napi(ts_arg_type = "Uint8Array")] source: Unknown<'_>, limit: Option<f64>) -> napi::Result<Unknown<'static>> {
            let limit = count(limit, "limit")?;
            let a = source.value();
            let mut kind = 0;
            let mut len = 0;
            let mut data = std::ptr::null_mut();
            let mut buffer = std::ptr::null_mut();
            let mut ordinary = false;
            let valid = unsafe {
                sys::napi_get_typedarray_info(a.env, a.value, &mut kind, &mut len, &mut data,
                    &mut buffer, std::ptr::null_mut()) == sys::Status::napi_ok
                    && kind == sys::TypedarrayType::uint8_array
                    && sys::napi_is_arraybuffer(a.env, buffer, &mut ordinary) == sys::Status::napi_ok
                    && ordinary
            };
            if !valid || len > isize::MAX as usize || (len != 0 && data.is_null()) {
                return Err(invalid("expected a non-shared Uint8Array"));
            }
            if limit.is_some_and(|limit| len as u64 > limit) {
                return Err(invalid("byte length exceeds the limit"));
            }
            let mut copy = Vec::new();
            copy.try_reserve_exact(len).map_err(|_| invalid("byte length exceeds available memory"))?;
            // No JS runs between reading the view and this copy.
            copy.extend_from_slice(if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data.cast::<u8>(), len) } });
            let value = bytes(env.raw(), Arc::new(copy))?;
            unsafe { Unknown::from_napi_value(env.raw(), value) }
        }
"#;

// readPruvBytes reuses pruv_fs's no-follow open and handle stat. One buffer of the
// final size receives positional reads of both spans from that same handle.
const READER: &str = r#"
        pub enum Source {
            Path(String),
            File(std::fs::File),
        }

        pub struct Read {
            bytes: Arc<Vec<u8>>,
            size: u64,
            mtime_ms: f64,
            dev: u64,
            ino: u64,
        }

        type ReadResult = Result<Read, (&'static str, String)>;

        fn os_code(err: i64) -> (&'static str, String) {
            match err {
                ::pruv_fs::NOT_FOUND => ("NotFound", "file not found".into()),
                ::pruv_fs::IS_LINK => ("IsLink", "refusing to follow a final link".into()),
                _ => ("ReadFailed", "file read failed".into()),
            }
        }

        // pread leaves a caller's descriptor position alone. On Windows the reader owns
        // the handle it opened, so seek_read moving its position is not observable.
        fn read_at(file: &std::fs::File, mut buf: &mut [u8], mut offset: u64) -> Result<(), (&'static str, String)> {
            while !buf.is_empty() {
                #[cfg(unix)]
                let read = std::os::unix::fs::FileExt::read_at(file, buf, offset);
                #[cfg(windows)]
                let read = std::os::windows::fs::FileExt::seek_read(file, buf, offset);
                match read {
                    Ok(0) => return Err(("ShortRead", "file ended before the requested span".into())),
                    Ok(n) => {
                        buf = &mut buf[n..];
                        offset += n as u64;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => return Err(("ReadFailed", "file read failed".into())),
                }
            }
            Ok(())
        }

        pub fn read(source: Source, expect: Option<(u64, u64)>, head: Option<u64>, tail: Option<u64>) -> ReadResult {
            let mut err = 0;
            let file = match source {
                Source::Path(path) => ::pruv_fs::open_read(&path, &mut err).ok_or_else(|| os_code(err))?,
                Source::File(file) => file,
            };
            let info = ::pruv_fs::stat(&file, &mut err).ok_or_else(|| os_code(err))?;
            let dev = (info.dev_hi as u64) << 32 | info.dev_lo as u64;
            let ino = (info.ino_hi as u64) << 32 | info.ino_lo as u64;
            if info.kind != ::pruv_fs::FILE {
                return Err(("NotAFile", "not a regular file".into()));
            }
            if expect.is_some_and(|id| id != (dev, ino)) {
                return Err(("IdentityMismatch", "file identity does not match expectId".into()));
            }
            let size = info.size as u64;
            // Spans come from the open handle's size. When small, they do not overlap.
            let (head, tail) = match (head, tail) {
                (None, None) => (size, 0),
                (head, tail) => {
                    let head = head.unwrap_or(0).min(size);
                    (head, tail.unwrap_or(0).min(size - head))
                }
            };
            let total = usize::try_from(head + tail).ok().filter(|&n| n <= isize::MAX as usize)
                .ok_or(("OutOfMemory", "span length exceeds the address space".to_string()))?;
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(total).map_err(|_| ("OutOfMemory", "span length exceeds available memory".to_string()))?;
            bytes.resize(total, 0);
            let (front, back) = bytes.split_at_mut(head as usize);
            read_at(&file, front, 0)?;
            read_at(&file, back, size - tail)?;
            Ok(Read { bytes: Arc::new(bytes), size, mtime_ms: info.mtime_ms, dev, ino })
        }

        fn deliver(env: &Env, result: ReadResult, _: &mut ()) -> napi::Result<Unknown<'static>> {
            let raw = env.raw();
            let read = match result {
                Ok(read) => read,
                Err((code, message)) => {
                    let mut error = std::ptr::null_mut();
                    let code = unsafe { napi::bindgen_prelude::ToNapiValue::to_napi_value(raw, code) }?;
                    let message = unsafe { ToNapiValue::to_napi_value(raw, message) }?;
                    check_status!(unsafe { sys::napi_create_error(raw, code, message, &mut error) })?;
                    return Err(napi::Error::from(unsafe { Unknown::from_napi_value(raw, error) }?));
                }
            };
            let mut id = Object::new(env)?;
            id.set_named_property("dev", napi::bindgen_prelude::BigInt::from(read.dev))?;
            id.set_named_property("ino", napi::bindgen_prelude::BigInt::from(read.ino))?;
            let mut out = Object::new(env)?;
            out.set_named_property("bytes", unsafe { Unknown::from_napi_value(raw, bytes(raw, read.bytes)?) }?)?;
            out.set_named_property("size", read.size as f64)?;
            out.set_named_property("mtimeMs", read.mtime_ms)?;
            out.set_named_property("id", id)?;
            unsafe { Unknown::from_napi_value(raw, out.raw()) }
        }

        fn property<'a>(options: &Option<Object<'a>>, key: &str) -> napi::Result<Option<Unknown<'a>>> {
            let Some(options) = options else { return Ok(None) };
            let value: Unknown<'a> = options.get_named_property(key)?;
            Ok(match value.get_type()? {
                napi::ValueType::Undefined => None,
                _ => Some(value),
            })
        }

        fn number(value: Option<Unknown<'_>>, what: &str) -> napi::Result<Option<u64>> {
            match value {
                None => Ok(None),
                Some(v) if v.get_type()? == napi::ValueType::Number => count(Some(unsafe { f64::from_napi_value(v.value().env, v.raw()) }?), what),
                Some(_) => Err(invalid(&format!("expected a non-negative safe integer {what}"))),
            }
        }

        fn identity(value: Unknown<'_>, what: &str) -> napi::Result<u64> {
            if value.get_type()? != napi::ValueType::BigInt {
                return number(Some(value), what)?.ok_or_else(|| invalid(what));
            }
            let mut n = 0;
            let mut lossless = false;
            check_status!(unsafe { sys::napi_get_value_bigint_uint64(value.value().env, value.raw(), &mut n, &mut lossless) })?;
            if !lossless {
                return Err(invalid(&format!("expected an unsigned 64-bit {what}")));
            }
            Ok(n)
        }

        // A Node descriptor duplicated into a handle the reader owns and closes. Only
        // Unix: on Windows a Node fd lives in node.exe's C runtime, not the addon's.
        #[cfg(unix)]
        fn descriptor(fd: u64) -> napi::Result<std::fs::File> {
            unsafe extern "C" { fn fcntl(fd: i32, cmd: i32, ...) -> i32; }
            const F_GETFD: i32 = 1;
            let fd = i32::try_from(fd).map_err(|_| invalid("expected an open file descriptor"))?;
            // borrow_raw requires an open descriptor.
            if unsafe { fcntl(fd, F_GETFD) } == -1 {
                return Err(invalid("expected an open file descriptor"));
            }
            unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()
                .map(std::fs::File::from).map_err(|_| invalid("expected an open file descriptor"))
        }

        #[cfg(windows)]
        fn descriptor(_: u64) -> napi::Result<std::fs::File> {
            Err(invalid("a file descriptor is not accepted on Windows; pass a path"))
        }

        // path or (Unix) descriptor -> { bytes, size, mtimeMs, id }. Argument errors are synchronous.
        #[napi(js_name = "readPruvBytes", ts_args_type = "source: string | number, options?: { expectId?: { dev: bigint | number, ino: bigint | number }, head?: number, tail?: number, signal?: AbortSignal }",
            ts_return_type = "Promise<{ bytes: PruvBytes, size: number, mtimeMs: number, id: { dev: bigint, ino: bigint } }>")]
        pub fn read_pruv_bytes(env: Env, source: Unknown<'_>, options: Option<Object<'_>>) -> napi::Result<PromiseRaw<'static, Unknown<'static>>> {
            let source = match source.get_type()? {
                napi::ValueType::String => Source::Path(unsafe { String::from_napi_value(env.raw(), source.raw()) }?),
                napi::ValueType::Number => Source::File(descriptor(number(Some(source), "descriptor")?.unwrap())?),
                _ => return Err(invalid("expected a path or a file descriptor")),
            };
            let expect = match property(&options, "expectId")? {
                None => None,
                Some(id) if id.get_type()? == napi::ValueType::Object => {
                    let id = unsafe { Object::from_napi_value(env.raw(), id.raw()) }?;
                    Some((identity(id.get_named_property("dev")?, "expectId.dev")?, identity(id.get_named_property("ino")?, "expectId.ino")?))
                }
                Some(_) => return Err(invalid("expected expectId to be { dev, ino }")),
            };
            let head = number(property(&options, "head")?, "head")?;
            let tail = number(property(&options, "tail")?, "tail")?;
            let signal = match property(&options, "signal")? {
                None => None,
                Some(s) if s.get_type()? == napi::ValueType::Object => Some(unsafe { Object::from_napi_value(env.raw(), s.raw()) }?),
                Some(_) => return Err(invalid("expected an AbortSignal")),
            };
            start(env, signal, (), move |_| Ok(read(source, expect, head, tail)), deliver)
        }
"#;

// The Node finalizer must not block on Windows if termination failed.
// Windows releases the child handle on drop. Unix still needs a reaper.
pub(crate) fn process_runtime(mut runtime: String) -> String {
    let wait = runtime
        .find("            let _ = c.wait();")
        .expect("process Drop wait");
    runtime.insert_str(wait, "            #[cfg(not(windows))]\n");
    runtime
}

// Keep the native child and the Job private to the generated implementation.
pub(crate) fn process_access(has_loop: bool, direct: bool) -> String {
    if direct {
        return [DIRECT_PROCESS, CLOSE_DIRECT].concat();
    }
    let start = if has_loop {
        "if !pruv_proc_start(q) { return Err(3); }"
    } else {
        ""
    };
    r#"
#[allow(non_camel_case_types, dead_code)]
pub(super) type pruv_NodeProcess = pruv_Process;
#[allow(dead_code)]
impl pruv_Process {
    pub(super) fn node_transfer(mut self) -> ::std::result::Result<Self, i64> {
        if self.error != 0 { return Err(self.error); }
        self.node_pid()?;
        if self.session.is_some() { return Ok(self); }
        // Legacy handles close input, discard output and start any
        // deferred readers before publishing the handle.
        self.stdin = None;
        self.stdin_open = false;
        for q in [&mut self.outq, &mut self.errq].into_iter().flatten() {
            pruv_proc_discard(q);
            START_READER
        }
        Ok(self)
    }
    pub(super) fn node_pid(&self) -> ::std::result::Result<u32, i64> {
        if let Some(s) = &self.session { return Ok(s.pid()); }
        self.child.as_ref().map(|c| c.id()).ok_or(self.error)
    }
    fn node_stream(&mut self) -> ::std::io::Result<&mut pruv_interactive::Session> {
        self.session.as_deref_mut().ok_or(::std::io::ErrorKind::Unsupported.into())
    }
    pub(super) fn node_read(&mut self, stream: i64, max: usize) -> ::std::io::Result<Option<Vec<u8>>> {
        let session = self.session.as_deref_mut().ok_or(::std::io::ErrorKind::Unsupported)?;
        // Keep the high-water buffer on the handle. A short JS read owns only
        // its returned bytes, even when the caller requested a large maximum.
        let buf = if stream == 1 { &mut self.stdout_buf } else { &mut self.stderr_buf };
        if buf.len() < max { buf.resize(max, 0); }
        match session.read(stream, &mut buf[..max], false) {
            Ok(n) => Ok(Some(buf[..n].to_vec())),
            Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
        }
    }
    pub(super) fn node_write(&mut self, data: &[u8]) -> ::std::io::Result<u32> {
        match self.node_stream()?.write(&data[..data.len().min(65536)], false) {
            Ok(n) => Ok(n as u32),
            Err(e) if e.kind() == ::std::io::ErrorKind::WouldBlock => Ok(0),
            Err(e) => Err(e),
        }
    }
    pub(super) fn node_close_stdin(&mut self) -> ::std::io::Result<()> {
        let session = self.node_stream()?;
        session.close_stdin();
        let result = session.write_status();
        self.stdin_open = false;
        result
    }
    pub(super) fn node_resize(&self, cols: i64, rows: i64) -> bool {
        pruv_proc_resize(self, cols, rows)
    }
    pub(super) fn node_poll(&mut self) -> ::std::io::Result<bool> {
        pruv_proc_poll(self)
    }
    pub(super) fn node_finish(self, kill: bool) -> ::std::result::Result<i64, i64> {
        #[cfg(windows)]
        let mut this = self;
        #[cfg(not(windows))]
        let this = self;
        #[cfg(windows)]
        if kill && this.error == 0 && this.session.is_none() && this.tree.is_none()
            && this.outq.is_none() && this.errq.is_none() {
            if let Some(child) = this.child.take() { return pruv_close_direct(child); }
        }
        pruv_proc_finish(this, kill)
    }
}
"#.replace("START_READER", start) + CLOSE_DIRECT
}

// TerminateProcess can fail or return before the process has stopped. Never
// pin an async worker in wait() on the close path. Dropping the Windows handle
// requires no further reaper. Report an unconfirmed close on timeout.
const CLOSE_DIRECT: &str = r#"
#[cfg(windows)]
fn pruv_close_direct(mut child: ::std::process::Child) -> ::std::result::Result<i64, i64> {
    if let Ok(Some(status)) = child.try_wait() { return Ok(pruv_proc_status(status)); }
    let failed = child.kill().is_err();
    let start = ::std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(pruv_proc_status(status)),
            _ if failed => return Err(6),
            Err(_) => return Err(5),
            Ok(None) => {}
        }
        if start.elapsed().as_millis() >= 250 { return Err(6); }
        ::std::thread::sleep(::std::time::Duration::from_millis(5));
    }
}
"#;

// A successful direct spawn has no streams, pending error or tree. Keep the
// fallback kill/reap guard until compute, including when JS loses the handle.
const DIRECT_PROCESS: &str = r#"
#[allow(non_camel_case_types, dead_code)]
pub(super) struct pruv_NodeProcess(::std::option::Option<::std::process::Child>);

#[allow(non_camel_case_types, dead_code)]
struct pruv_ProcessArgs { args: pruv_ArgStorage }

// Direct children have no streams. Keep the public state for contract
// observers and --foreign-checks all, without any queues or buffer owners.
#[allow(non_camel_case_types, dead_code)]
pub(crate) struct pruv_Process {
    child: pruv_NodeProcess,
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: [u8; 0],
    stderr_buf: [u8; 0],
}

#[inline(always)]
fn pruv_proc_spawn_direct(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    use ::std::process::Stdio;
    let (child, error) = match pruv_proc_command(program, args.args.iter(), cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY) {
        Err(code) => (None, code),
        Ok(mut cmd) => {
            cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            match cmd.spawn() {
                Ok(child) => (Some(child), 0),
                Err(_) => (None, 2),
            }
        }
    };
    pruv_Process { child: pruv_NodeProcess(child), error, stdin_open: false,
        stdout_eof: false, stderr_eof: false, stdout_buf: [], stderr_buf: [] }
}

#[allow(dead_code)]
fn pruv_proc_pid(p: &pruv_Process) -> i64 {
    p.child.0.as_ref().map_or(0, |c| c.id() as i64)
}

#[allow(dead_code)]
impl pruv_Process {
    pub(super) fn node_transfer(self) -> ::std::result::Result<pruv_NodeProcess, i64> {
        if self.error == 0 { Ok(self.child) } else { Err(self.error) }
    }
}

impl ::std::ops::Drop for pruv_NodeProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            #[cfg(not(windows))]
            let _ = child.wait();
        }
    }
}

#[allow(dead_code)]
impl pruv_NodeProcess {
    pub(super) fn node_pid(&self) -> ::std::result::Result<u32, i64> {
        Ok(self.0.as_ref().unwrap().id())
    }
    pub(super) fn node_poll(&mut self) -> ::std::io::Result<bool> {
        Ok(self.0.as_mut().unwrap().try_wait()?.is_some())
    }
    #[inline(always)]
    pub(super) fn node_finish(mut self, kill: bool) -> ::std::result::Result<i64, i64> {
        let mut child = self.0.take().unwrap();
        #[cfg(windows)]
        if kill { return pruv_close_direct(child); }
        // Tolerate an exit racing the kill.
        let failed = kill && !matches!(child.try_wait(), Ok(Some(_)))
            && child.kill().is_err() && !matches!(child.try_wait(), Ok(Some(_)));
        let status = child.wait();
        if failed { Err(6) } else { status.map(pruv_proc_status).map_err(|_| 5) }
    }
}
"#;

const PROCESS: &str = r#"
    #[napi]
    pub struct ProcessHandle {
        child: Option<super::pruv_impl::pruv_NodeProcess>,
    }

    // Share one async-work implementation. Wait resolves to a number and close to undefined.
    // The async work itself owns the child until compute takes it.
    type ProcessCompletion = napi::bindgen_prelude::Either<f64, ()>;
    struct ProcessTask { child: Option<super::pruv_impl::pruv_NodeProcess>, kill: bool }

    impl napi::Task for ProcessTask {
        type Output = i64;
        type JsValue = ProcessCompletion;
        fn compute(&mut self) -> napi::Result<i64> {
            self.child.take().unwrap().node_finish(self.kill).map_err(|e| {
                let op = if self.kill { "close" } else { "wait" };
                napi::Error::from_reason(format!("Process {op} error: {e}"))
            })
        }
        fn resolve(&mut self, _: napi::Env, code: i64) -> napi::Result<ProcessCompletion> {
            Ok(if self.kill { ProcessCompletion::B(()) } else { ProcessCompletion::A(code as f64) })
        }
    }

    fn closed() -> napi::Error {
        napi::Error::new(napi::Status::InvalidArg, "Process handle is closed")
    }

    impl ProcessHandle {
        // Keep submission and its error paths shared between both napi callbacks.
        #[inline(never)]
        fn finish(&mut self, env: napi::Env, kill: bool) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            let child = self.child.take().ok_or_else(closed)?;
            let task = ProcessTask { child: Some(child), kill };
            Ok(env.spawn(task)?.promise_object())
        }
    }

    #[napi]
    impl ProcessHandle {
        #[napi]
        pub fn pid(&self) -> napi::Result<u32> {
            self.child.as_ref().ok_or_else(closed)?.node_pid().map_err(|_| closed())
        }

        #[napi]
        pub fn poll(&mut self) -> napi::Result<bool> {
            self.child.as_mut().ok_or_else(closed)?.node_poll()
                .map_err(|e| napi::Error::from_reason(e.to_string()))
        }

        // Each wait owns its child and bypasses the per-entry submission queue.
        #[napi(ts_return_type = "Promise<number>")]
        pub fn wait(&mut self, env: napi::Env) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            self.finish(env, false)
        }

        #[napi(ts_return_type = "Promise<void>")]
        pub fn close(&mut self, env: napi::Env) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            self.finish(env, true)
        }
    }
"#;

const PROCESS_IO: &str = r#"
    #[napi]
    impl ProcessHandle {
        #[napi]
        pub fn try_read(&mut self, stream: f64, max: f64) -> napi::Result<Option<Buffer>> {
            let child = self.child.as_mut().ok_or_else(closed)?;
            let stream = integer(stream, 1., 2.)? as i64;
            let max = integer(max, 1., 65536.)? as usize;
            child.node_read(stream, max).map(|bytes| bytes.map(Buffer::from))
                .map_err(|e| napi::Error::from_reason(e.to_string()))
        }
        #[napi]
        pub fn try_write(&mut self, data: Buffer) -> napi::Result<u32> {
            self.child.as_mut().ok_or_else(closed)?.node_write(&data)
                .map_err(|e| napi::Error::from_reason(e.to_string()))
        }
        #[napi]
        pub fn close_stdin(&mut self) -> napi::Result<()> {
            self.child.as_mut().ok_or_else(closed)?.node_close_stdin()
                .map_err(|e| napi::Error::from_reason(e.to_string()))
        }
        #[napi]
        pub fn resize(&self, cols: f64, rows: f64) -> napi::Result<bool> {
            let child = self.child.as_ref().ok_or_else(closed)?;
            Ok(child.node_resize(integer(cols, 1., 32767.)? as i64, integer(rows, 1., 32767.)? as i64))
        }
    }
"#;
