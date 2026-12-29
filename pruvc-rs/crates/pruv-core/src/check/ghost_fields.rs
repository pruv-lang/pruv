//! Ghost `[u8]` fields of trusted handles (`trusted rust type H = "::p" ghost { fed: [u8] };`):
//! contract-only state that the trusted `ensures` describe. Nothing here exists at run time.

#![allow(clippy::result_large_err)] // Res, as the rest of the checker

use super::*;
use std::collections::HashSet;

/// The clause reads a ghost field. Decided by the checked type of the base, so a record field
/// that merely has a ghost field's name is an ordinary read.
pub(crate) fn reads(e: &Expr, types: &[TypeDecl]) -> bool {
    let ghost = |f: &FieldAccess| {
        let base = super::expr_ty(&f.base).as_deref();
        types.iter().any(|d| {
            matches!(d, TypeDecl::Struct(s) if base == Some(s.name.as_str())
                && s.ghost_fields.iter().any(|g| g.name == f.field))
        })
    };
    matches!(e, Expr::FieldAccess(f) if ghost(f))
        || crate::refine::kids(e).into_iter().any(|k| reads(k, types))
}

/// The clauses a runtime check can evaluate.
pub(crate) fn checkable<'e>(clauses: &'e [Expr], types: &[TypeDecl]) -> Vec<&'e Expr> {
    clauses.iter().filter(|e| !reads(e, types)).collect()
}

/// The clauses about ghost fields: assumed, never checked at run time.
pub(crate) fn unchecked<'e>(clauses: &'e [Expr], types: &[TypeDecl]) -> Vec<&'e Expr> {
    clauses.iter().filter(|e| reads(e, types)).collect()
}

/// A ghost field is a `[u8]` with a name of its own
pub(super) fn check_declaration(s: &StructDecl) -> Res<()> {
    let mut seen = HashSet::new();
    for f in &s.ghost_fields {
        if f.ty != "array_u8" || f.borrowed || !seen.insert(f.name.as_str()) {
            return Err(terr(
                f.line,
                f.col,
                "foreign_signature",
                format!(
                    "ghost field {}.{} must be a distinct `[u8]`",
                    s.name, f.name
                ),
                "a ghost field is a contract-only byte string",
            ));
        }
    }
    Ok(())
}

/// A trusted fn changes a handle with ghost fields only through `inout` or `take`, and keeps no view of it.
/// The `ensures` of a `take` parameter read its ghost fields only (the value before the call).
pub(crate) fn check_params(f: &Function, types: &TypeTable) -> Res<()> {
    for p in &f.params {
        let Some(TypeDecl::Struct(s)) = types.decl(&p.ty) else {
            continue;
        };
        if s.ghost_fields.is_empty() {
            continue;
        }
        let lent = f.borrow_from.iter().flatten().any(|from| {
            from == &p.name
                || from
                    .strip_prefix(&p.name)
                    .is_some_and(|r| r.starts_with('.'))
        });
        if p.mode_pos.is_none() && !p.take || lent {
            return Err(terr(
                f.line,
                f.col,
                "foreign_signature",
                format!(
                    "parameter {} has ghost fields, so a trusted rust fn takes it as `inout` or `take` only",
                    p.name
                ),
                "declare it `inout` (or `take`) and state what the call does to its ghost fields",
            ));
        }
    }
    Ok(())
}

/// The `ensures` reads a taken parameter other than through its ghost fields
pub(crate) fn reads_taken(e: &Expr, p: &Param, types: &TypeTable) -> bool {
    match e {
        Expr::Var(v) => v.name == p.name,
        Expr::FieldAccess(f)
            if matches!(&*f.base, Expr::Var(v) if v.name == p.name)
                && matches!(types.decl(&p.ty), Some(TypeDecl::Struct(s))
                    if s.ghost_fields.iter().any(|g| g.name == f.field)) =>
        {
            false
        }
        _ => crate::refine::kids(e)
            .iter()
            .any(|k| reads_taken(k, p, types)),
    }
}

impl Checker {
    fn ghost_field_of(&self, t: &GType, field: &str) -> bool {
        self.handle(t)
            && matches!(self.decls.get(&t.name), Some(TypeDecl::Struct(s))
                if s.ghost_fields.iter().any(|g| g.name == field))
    }

    /// `h.fed`, `p.slot.fed`, `result.fed`, `some_val(o).fed` and the lowered `old(h).fed`; None for any other read
    pub(super) fn ghost_read(
        &mut self,
        x: &mut FieldAccess,
        scope: &Scope,
        c: bool,
        path: &[String],
    ) -> Res<Option<GType>> {
        if self.handles.is_empty() {
            return Ok(None);
        }
        let base = match &*x.base {
            Expr::Call(call) if call.name == "some_val" && call.args.len() == 1 => self
                .place_type(&call.args[0], scope)
                .filter(|t| t.name == "option" && t.args.len() == 1)
                .map(|t| t.args[0].clone()),
            Expr::Call(call) if call.name == "old" && call.old.is_some() => {
                call.ty.as_deref().map(GType::from_key)
            }
            other => self.place_type(other, scope),
        };
        if !base.is_some_and(|t| self.ghost_field_of(&t, &x.field)) {
            return Ok(None);
        }
        if !c {
            return Err(ghost_error(
                x.line,
                x.col,
                "runtime_use",
                format!(
                    "ghost field {} is only available in proof expressions",
                    x.field
                ),
            ));
        }
        if !self.x_busy.is_empty() || !matches!(self.ckind, "ensures" | "invariant" | "assert") {
            return Err(terr(
                x.line,
                x.col,
                "foreign_contract",
                format!("ghost field {} cannot be read here", x.field),
                "read it in an ensures, invariant or assert, or pass it to a pred from one",
            ));
        }
        if !matches!(&*x.base, Expr::Call(call) if call.name == "old") {
            // The handle itself stays unobservable: only the field read is typed
            let t = self.expr_inner(&mut x.base, scope, c, path)?;
            set_ty(&mut x.base, &t);
        }
        let ty = GType::from_key("array_u8");
        x.ty = Some(ty.to_key());
        Ok(Some(ty))
    }

    /// `old(h.fed)` and `old(len(h.fed))` on an `inout` parameter, lowered to `old(h).fed`
    pub(super) fn ghost_old(&mut self, e: &mut Call, scope: &Scope) -> Res<Option<GType>> {
        if self.handles.is_empty() || e.old.is_some() {
            return Ok(None);
        }
        let mut lowered = e.args[0].clone();
        let len = matches!(&lowered, Expr::Call(c) if c.name == "len" && c.args.len() == 1);
        let field = match &mut lowered {
            Expr::Call(c) if len => &mut c.args[0],
            other => other,
        };
        let Expr::FieldAccess(read) = field else {
            return Ok(None);
        };
        let Some(handle) = self.place_type(&read.base, scope) else {
            return Ok(None);
        };
        if !self.ghost_field_of(&handle, &read.field) {
            return Ok(None);
        }
        // The handle's place gets its checked types on the way to the root name
        let mut root = &mut *read.base;
        loop {
            if let Some(t) = self.place_type(root, scope) {
                set_ty(root, &t);
            }
            if !matches!(root, Expr::FieldAccess(_)) {
                break;
            }
            let Expr::FieldAccess(f) = root else {
                unreachable!()
            };
            root = &mut f.base;
        }
        let entry = match &*root {
            Expr::Var(v) if self.cur_params.contains(&v.name) => scope
                .get(&v.name)
                .filter(|p| p.kind == "inout")
                .map(|p| (v.name.clone(), p.ty.clone())),
            _ => None,
        };
        let Some((name, ty)) = entry else {
            return Err(terr(
                e.line,
                e.col,
                "old_argument",
                "old of a ghost field needs an inout parameter of this function",
                "write old(h.fed) where `inout h` is a parameter",
            ));
        };
        let index = self.cur_params.iter().position(|p| *p == name).unwrap_or(0);
        let mut call = e.clone();
        call.args[0] = root.clone();
        call.old = Some((name, index));
        call.ty = Some(ty.to_key());
        *root = Expr::Call(call);
        let out = if len {
            i64t()
        } else {
            GType::from_key("array_u8")
        };
        read.ty = Some(GType::from_key("array_u8").to_key());
        if len {
            set_ty(&mut lowered, &out);
        }
        self.x_pending = Some(lowered);
        Ok(Some(out))
    }
}
