//! Rust emit of the list operations that take a count: vec_reserve, vec_resize (`v.resize(n, x)`) and
//! vec_from_elem (`vec![x; n]`), and of the word read from a byte slice (`load_le` / `load_be`).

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

/// The expression reading `nb` bytes of the slice `sl` in `order` ("le" or "be"). `ty` is the load's own type: a
/// typed load_be::<U> reads its word as load_le does, while the untyped big-endian form keeps its i64.
pub(super) fn word_read(ty: Option<&str>, order: &str, nb: i64, sl: &str) -> String {
    let typed = ty != Some("i64");
    if (order == "le" || typed) && matches!(nb, 1 | 2 | 4 | 8) {
        let word_ty = if nb == 8 && ty != Some("u64") {
            "i64".into()
        } else {
            format!("u{}", 8 * nb)
        };
        let word = format!("{word_ty}::from_{order}_bytes(<[u8; {nb}] as ::std::convert::TryFrom<&[u8]>>::try_from({sl}).unwrap())");
        if ty == Some("i64") && nb < 8 {
            format!("{word} as i64")
        } else {
            word
        }
    } else if nb == 8 {
        format!("i64::from_{order}_bytes(<[u8; 8] as ::std::convert::TryFrom<&[u8]>>::try_from({sl}).unwrap())")
    } else {
        let byte_range = if order == "le" {
            format!("..{nb}")
        } else {
            format!("{}..", 8 - nb)
        };
        format!("let mut pruv_w = [0u8; 8]; pruv_w[{byte_range}].copy_from_slice({sl}); u64::from_{order}_bytes(pruv_w) as i64")
    }
}
