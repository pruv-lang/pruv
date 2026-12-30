//! Slice and list statements: array statement arity and the operations on lists of Copy records.

use super::*;

/// List operations that are whole statements and take the list itself inout.
pub(super) fn is_vec_statement(n: &str) -> bool {
    matches!(
        n,
        "vec_clear"
            | "vec_reverse"
            | "vec_truncate"
            | "vec_sort_by"
            | "vec_sort_by_key"
            | "vec_sort_unstable_by"
            | "vec_sort_unstable_by_key"
            | "vec_drain"
            | "vec_reserve"
            | "vec_extend_from_slice"
            | "vec_resize"
    )
}

/// Argument count of an array statement; `given` picks among the forms of `arr_push`.
pub(super) fn array_stmt_arity(builtin: &str, given: usize) -> usize {
    match builtin {
        "pruv_copy_slices" => 6,
        "arr_sort" => 1,
        "pruv_slice_fill" | "arr_reserve" | "arr_truncate" => 2,
        "copy_within" | "arr_append" => 4,
        "arr_push" if (3..=ARR_PUSH_MAX + 1).contains(&given) => given,
        "arr_push" => 2,
        _ => 5,
    }
}

/// copy_within takes a whole array name, or a field holding a list of Copy records.
pub(super) fn whole_name_err(line: i64, col: i64) -> PruvError {
    terr(
        line,
        col,
        "inout_argument",
        "an inout argument must be the whole name of a local array or an inout parameter",
        "name a `let mut` local array or an inout parameter of this function",
    )
}

/// The list operations that also edit a `VecDeque` place in place.
pub(super) fn is_deque_edit(name: &str) -> bool {
    matches!(
        name,
        "vec_at_mut"
            | "vec_clear"
            | "vec_drain"
            | "vec_truncate"
            | "vec_remove"
            | "vec_insert"
            | "vec_pop_owned"
    )
}

impl Checker {
    /// A struct of plain values that no module seals: both back ends copy it as bytes.
    pub(super) fn copy_record(&self, t: &GType) -> bool {
        self.is_struct(t)
            && !self.resource(t)
            && !matches!(self.decls.get(&t.name), Some(TypeDecl::Struct(s)) if s.sealed)
            && is_value(t, &|n| self.value_decl(n))
    }

    /// `Vec<R>` with a Copy record `R`: fill, copy_within and copy_range work on it as on `[T]`.
    pub(super) fn record_list(&self, t: &GType) -> bool {
        t.owner.is_none()
            && t.name == "vec"
            && matches!(t.args.as_slice(), [e] if self.copy_record(e))
    }

    /// `[R]` as the copy source of a `Vec<R>`.
    pub(super) fn record_view(&self, dst: &GType, got: &GType) -> bool {
        self.record_list(dst) && got.name == "array" && got.args == dst.args
    }

    /// vec_resize and vec_from_elem repeat one value, so the element must be Copy.
    pub(super) fn record_list_elem(
        &self,
        line: i64,
        col: i64,
        name: &str,
        elem: &GType,
    ) -> Res<()> {
        if self.copy_record(elem) {
            return Ok(());
        }
        Err(terr(
            line,
            col,
            "type_mismatch",
            format!(
                "{name} requires a record element of plain values, found {}",
                tn(elem)
            ),
            "push the elements one by one",
        ))
    }
}
