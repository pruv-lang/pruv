//! Which calls a scanned body applies as symbols instead of expanding.

use super::{Checker, FuncInfo};
use crate::determinism;

impl Checker {
    /// R-6-2h, R-6-2i: a function in x_sym that allocates, or (inside a pred) returns a view
    pub(super) fn x_applies(&self, name: &str, f: &FuncInfo) -> bool {
        self.x_sym.contains(name)
            && (determinism::alloc_only(&f.effects)
                || self.x_scan_pred && matches!(f.ret.to_key().as_str(), "str" | "array_u8"))
    }
}
