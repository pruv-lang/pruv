//! Host operations and scalar/ABI conversions for path.pruv.
use super::{output, utf8};
use std::borrow::Cow;

#[rustfmt::skip]
#[allow(dead_code, unused_imports, unused_variables, unused_mut, unused_parens, non_snake_case, non_camel_case_types)]
#[path = "path_generated.rs"]
mod generated;
pub(crate) use generated::canonical;

pub(crate) fn has_parent(p: &str) -> bool {
    std::path::Path::new(p).parent().is_some()
}

pub use generated::{is_windows, separator};

// Convert host strings to the bounded str ABI before entering generated code.
fn text(s: &str) -> Option<&str> {
    generated::fits(s.len() as i64, 0, 0).then_some(s)
}

pub(crate) fn entry_path(p: &str) -> &str {
    text(p).map(generated::entry_path).unwrap_or(p)
}

/// The text Node hands Windows for a file path (`path.toNamespacedPath`).
#[allow(dead_code)]
pub(crate) fn namespaced(p: &str) -> Cow<'_, str> {
    text(p)
        .and_then(generated::namespaced)
        .map_or(Cow::Borrowed(p), Cow::Owned)
}

/// The text Node hands Windows for a symlink target.
#[allow(dead_code)]
pub(crate) fn link_target(p: &str) -> Cow<'_, str> {
    text(p)
        .and_then(generated::link_target)
        .map_or(Cow::Borrowed(p), Cow::Owned)
}

pub fn is_absolute(win: bool, p: &str) -> bool {
    text(p).is_some_and(|p| generated::is_absolute(win, p))
}

pub fn under_home(win: bool, home: &str, real: &str) -> bool {
    text(home)
        .zip(text(real))
        .is_some_and(|(home, real)| generated::under_home(win, home, real))
}

pub fn dirname(win: bool, p: &str) -> String {
    text(p)
        .map(|p| generated::dirname(win, p))
        .unwrap_or_default()
}

pub fn basename(win: bool, p: &str) -> String {
    text(p)
        .map(|p| generated::basename(win, p))
        .unwrap_or_default()
}

pub fn join(win: bool, a: &str, b: &str) -> String {
    text(a)
        .zip(text(b))
        .map(|(a, b)| generated::join(win, a, b))
        .unwrap_or_default()
}

/// The length of the root of `p` (path.pruv), for the walk of realpath.pruv.
#[allow(dead_code)]
pub(crate) fn root_end(win: bool, p: &str) -> i64 {
    text(p).map_or(0, |p| generated::root_end(win, p))
}

pub fn resolve(win: bool, a: &str, b: &str, err: &mut i64) -> String {
    let (text, code) = text(a)
        .zip(text(b))
        .map(|(a, b)| generated::resolved(win, a, b))
        .unwrap_or_else(|| (String::new(), super::READ_FAILED));
    *err = code;
    text
}

pub(crate) fn windows() -> bool {
    cfg!(windows)
}

pub(crate) fn current(err: &mut i64) -> String {
    output(
        std::env::current_dir().and_then(|p| utf8(p.into_os_string())),
        err,
    )
    .unwrap_or_default()
}

pub(crate) fn absolute(path: &str, err: &mut i64) -> String {
    output(
        std::path::absolute(path).and_then(|p| utf8(p.into_os_string())),
        err,
    )
    .unwrap_or_default()
}

// Convert the standard library iterator to the scalar values consumed by Pruv.
pub(crate) fn uppercase(p: &str, i: i64, original: &mut i64, multiple: &mut bool) -> i64 {
    let c = p[i as usize..].chars().next().unwrap();
    *original = c as i64;
    let mut mapping = c.to_uppercase();
    let first = mapping.next().unwrap();
    *multiple = mapping.next().is_some();
    first as i64
}
