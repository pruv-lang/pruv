//! A sync `inout [T]` numeric column borrows the caller's typed array for in-place
//! writes; a number[] has no storage to write back.
use std::fmt::Write;

// `&mut [T]` from a sync `inout [T]` numeric parameter (not bytes, which keep the Uint8Array path).
fn mut_column(ty: &str) -> Option<(&str, &'static str, &'static str)> {
    let rest = ty.strip_prefix("&mut ")?;
    rest.starts_with('[').then(|| super::column(rest)).flatten()
}

/// Whether a sync parameter of type `ty` reads its argument through a typed view
/// (entries with only read-only bytes keep the existing Uint8Array binding).
pub(super) fn borrows_view(ty: &str) -> bool {
    ty == "&mut [u8]"
        || ty.starts_with("&[") && super::column(ty).is_some()
        || mut_column(ty).is_some()
}

/// Emits the glue for parameter `n` when `ty` is an inout column; returns false otherwise.
pub(super) fn param(
    ty: &str,
    n: &str,
    worker: bool,
    params: &mut Vec<String>,
    pointers: &mut String,
    args: &mut Vec<String>,
) -> Result<bool, String> {
    let Some((item, js, kind)) = mut_column(ty) else {
        return Ok(false);
    };
    let element_ok = item == "f64" || crate::intwidth::of(item).is_some_and(|w| w.bits == 32);
    if worker || !element_ok {
        return Err(format!(
            "{ty} (an inout column needs a sync entry and a 32-bit or float element)"
        ));
    }
    params.push(format!(
        r#"#[napi(ts_arg_type = "{js}")] {n}: napi::bindgen_prelude::Unknown<'_>"#
    ));
    writeln!(pointers, r#"        let {n} = typed_view::<{item}>({n}, napi::sys::TypedarrayType::{kind}, "expected a non-shared {js}")?;"#).unwrap();
    args.push(format!(
        "unsafe {{ std::slice::from_raw_parts_mut({n}.0, {n}.1) }}"
    ));
    Ok(true)
}
