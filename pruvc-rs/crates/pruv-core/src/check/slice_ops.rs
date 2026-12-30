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
            | "vec_retain"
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
            | "vec_retain"
            | "vec_remove"
            | "vec_insert"
            | "vec_pop_owned"
    )
}

impl Checker {
    /// The callback of `vec_sort*` (an i64 result) and of `vec_retain` (a bool result).
    pub(super) fn check_list_callback(
        &mut self,
        arg: &mut Expr,
        elem: &GType,
        op: &str,
        scope: &Scope,
    ) -> Res<()> {
        let (line, col) = (arg.line(), arg.col());
        let retain = op == "vec_retain";
        let keyed = op.ends_with("_by_key");
        let count = if keyed || retain { 1 } else { 2 };
        let (ret, result) = if retain {
            (boolt(), "bool")
        } else {
            (i64t(), "i64")
        };
        let signature = || {
            terr(line, col, "closure_kind",
            format!("expected a non-generic function name or a closure literal with {count} read {} parameter(s) and a {result} result", tn(elem)), "")
        };
        if let Expr::Call(lit) = arg {
            // A lifted closure `pruv_cls<n>_<caller>(captures..)` (closures.rs sort_literal);
            // the captures are its first parameters (so the partial call maps onto them by position in every
            // analysis) and the list operation passes the elements after them
            let f = self
                .funcs
                .get(&lit.name)
                .filter(|_| is_sort_literal(&lit.name))
                .ok_or_else(signature)?
                .clone();
            let caps = lit.args.len();
            if f.params.len() != count + caps
                || f.params[caps..].iter().any(|ty| ty != elem)
                || f.ret != ret
                || f.inout.iter().any(|mode| *mode)
                || self.takes[&lit.name].iter().any(|take| *take)
            {
                return Err(signature());
            }
            if self.param_invariant_owner(&elem.to_key()).is_some() {
                return Err(terr(line, col, "callback_contract",
                    "a sort or retain callback cannot take an element type with a struct invariant: the list operation does not prove it per element", ""));
            }
            for (k, capture) in lit.args.iter_mut().enumerate() {
                let want = f.params[k].clone();
                // the lifted body assumes the invariants of its read parameters, which the sort call does not
                // prove (an invariant may be broken between field writes)
                if self.param_invariant_owner(&want.to_key()).is_some() {
                    return Err(terr(capture.line(), capture.col(), "callback_contract",
                        "a sort or retain closure cannot capture a value whose type has a struct invariant", ""));
                }
                self.expect(capture, &want, scope, false, None)?;
            }
            return Ok(());
        }
        let Expr::Var(callback) = arg else {
            return Err(signature());
        };
        if scope.get(&callback.name).is_some() {
            return Err(signature());
        }
        let name = match self.cur_name.rsplit_once("::") {
            Some((module, _)) => format!("{module}::{}", callback.name),
            None => callback.name.clone(),
        };
        let f = self.funcs.get(&name).ok_or_else(signature)?;
        if f.foreign
            || f.pred
            || f.lemma
            || !f.tparams.is_empty()
            || self.excluded_sort_callbacks.contains(&name)
            || f.params.len() != count
            || f.params.iter().any(|ty| ty != elem)
            || f.ret != ret
            || f.inout.iter().any(|mode| *mode)
            || self.takes[&name].iter().any(|take| *take)
        {
            return Err(signature());
        }
        if !f.effects.is_empty() {
            return Err(PruvError::new(
                "effect",
                line,
                col,
                "missing_effect",
                "a sort or retain callback must have an empty effect set",
                "",
            ));
        }
        if self.param_invariant_owner(&elem.to_key()).is_some() {
            return Err(terr(line, col, "callback_contract",
                "a sort or retain callback cannot take an element type with a struct invariant: the list operation does not prove it per element", ""));
        }
        if self.sort_callbacks_with_contract.contains(&name) {
            return Err(terr(
                line,
                col,
                "callback_contract",
                "a sort or retain callback must accept every element without a precondition",
                "",
            ));
        }
        if keyed {
            self.sort_keys.push(name.clone());
        }
        callback.name = name;
        Ok(())
    }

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
