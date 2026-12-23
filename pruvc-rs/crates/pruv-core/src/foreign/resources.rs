use super::*;

impl Ownership<'_> {
    pub(super) fn resource(&self, key: &str) -> bool {
        crate::gtype::key_contains_resource(key, self.resources)
    }

    pub(super) fn reject_resource_copy(&self, e: &Expr) -> Result<(), Box<PruvError>> {
        if (matches!(
            e,
            Expr::Var(_) | Expr::FieldAccess(_) | Expr::VariantField(_) | Expr::Index(_)
        ) || matches!(e, Expr::Call(c) if !self.funcs.contains_key(&c.name)
                && matches!(c.name.as_str(), "vec_get" | "map_get" | "vec_at_mut" | "map_get_mut" | "copy")))
            && crate::check::expr_ty(e)
                .as_deref()
                .is_some_and(|t| self.resource(t))
        {
            return Err(err(
                e.line(),
                e.col(),
                "foreign_move",
                "a value containing a droppable handle cannot be copied",
                "move an owned value, borrow the place or use replace to take its value",
            )
            .into());
        }
        Ok(())
    }

    pub(super) fn check_field_alias(e: &Expr) -> Res<()> {
        if matches!(e, Expr::FieldAccess(_) | Expr::VariantField(_))
            && is_coll(crate::llvmgen::expr_ty(e))
        {
            return Err(err(
                e.line(),
                e.col(),
                "foreign_borrow",
                "borrowed alias",
                "the field is a read view and cannot be aliased",
            ));
        }
        Ok(())
    }
}
