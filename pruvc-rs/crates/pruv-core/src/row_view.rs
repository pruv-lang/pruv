//! R-6f-7: row views a trusted Rust fn lends its caller, the text (`ref str`) or the stored bytes
//! (`ref [u8]`, for a caller that validates what it parses in its own single pass), plain or optional.

use crate::ast::Function;
use crate::borrowed::option_view_result;

/// Before `borrowed::prepare` strips the annotation: a plain or optional row view result type.
pub(crate) fn annotated(ty: &str) -> bool {
    matches!(ty, "@ref<str>" | "@ref<array_u8>") || option_view_result(ty)
}

/// After prepare: a lent plain row view (text or bytes).
pub(crate) fn plain(f: &Function) -> bool {
    f.borrowed_result && plain_type(&f.ret)
}

/// The type of a plain row view once the annotation is stripped.
pub(crate) fn plain_type(ty: &str) -> bool {
    matches!(ty, "str" | "array_u8")
}

/// After prepare: a lent plain or optional row view.
pub(crate) fn lent(f: &Function) -> bool {
    plain(f) || f.borrowed_result && option_view_result(&f.ret)
}

/// The Rust result type the foreign call wrapper names for a view borrowed from a source parameter.
pub(crate) fn rust_type(f: &Function) -> Option<&'static str> {
    match f.ret.as_str() {
        "option<@ref<str>>" => Some("::std::option::Option<&'a str>"),
        "option<@ref<array_u8>>" => Some("::std::option::Option<&'a [u8]>"),
        "array_u8" if f.borrowed_result => Some("&'a [u8]"),
        _ if f.borrowed_result => Some("&'a str"),
        _ => None,
    }
}
