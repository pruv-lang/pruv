//! Rust emit of the list operations that take a count: vec_reserve, vec_resize (`v.resize(n, x)`) and
//! vec_from_elem (`vec![x; n]`).

use super::{expr_ty, Expr, GType, Gen, R};
use crate::ast::Call;

impl Gen<'_> {
    pub(super) fn list_length_call(&mut self, x: &Call, src: &[GType]) -> R<Option<String>> {
        self.fg_mut()?.record_inline_catalog(&x.name, src);
        // A view list's reserve bound keys on `verified` only, like the other view list operations
        let unchecked = if x.name == "vec_reserve" && self.view_list_arg(x).is_some() {
            self.verified
        } else {
            self.unchecked_collections()
        };
        // vec_from_elem(n, x) has the count first; the others follow the list
        let at = usize::from(x.name != "vec_from_elem");
        let count = self.e(&x.args[at])?;
        let n = if unchecked { &count } else { "pruv_n" };
        let call = if x.name == "vec_from_elem" {
            // the count is bound first: arguments run left to right, and `vec![x; n]` runs x first
            let value = self.e(&x.args[1])?;
            if unchecked {
                return Ok(Some(format!(
                    "{{ let pruv_n: i64 = {count}; ::std::vec![{value}; pruv_n as usize] }}"
                )));
            }
            format!("::std::vec![{value}; (pruv_n) as usize]")
        } else {
            let Expr::InoutArg(place) = &x.args[0] else {
                return Ok(None);
            };
            let p = self.e(&place.expr)?;
            if x.name == "vec_reserve" {
                format!("{p}.reserve(({n}) as usize)")
            } else {
                format!("{p}.resize(({n}) as usize, {})", self.e(&x.args[2])?)
            }
        };
        if unchecked {
            return Ok(Some(call));
        }
        Ok(Some(format!(
            "{{ let pruv_n: i64 = {count}; if pruv_n < 0 || pruv_n > (1i64 << 40) {{ pruv_g6_req(\"{}\", \"0 <= n && n <= 2^40\"); }} {call} }}",
            x.name
        )))
    }
}

pub(super) fn is_deque_place(place: &Expr) -> bool {
    expr_ty(place)
        .as_deref()
        .is_some_and(|ty| ty.starts_with("vecdeque<"))
}

/// `VecDeque::remove` returns an Option; the index is in range (proved, or checked in `prep`).
pub(super) fn deque_remove(prep: &str, place: &str, unchecked: bool) -> String {
    if unchecked {
        format!("{{ {prep} unsafe {{ ({place}).remove(pruv_i as usize).unwrap_unchecked() }} }}")
    } else {
        format!("{{ {prep} ({place}).remove(pruv_i as usize).unwrap() }}")
    }
}
