//! The `type/borrow_signature` rejection of the borrow pass.
use crate::diagnostic::PruvError;

pub(super) fn signature(line: i64, col: i64) -> PruvError {
    PruvError::new(
        "type",
        line,
        col,
        "borrow_signature",
        "borrowed type or from-list is not allowed here",
        "a view borrows from a place, a subview, a borrowed result or a string literal, and a borrowed result names its sources in from(..)",
    )
}
