use super::{Expr, GType, Gen, R};

impl Gen<'_> {
    pub(super) fn catalog_inout(&mut self, place: &Expr, ty: &GType, resize: bool) -> R<String> {
        let Expr::Var(v) = place else {
            // A field like state.line must borrow only that field, even if
            // another argument already holds a mutable loan of state.child.
            return self.place_ref(place);
        };
        if *ty == GType::i64() && !self.cost && self.inouts.contains(&v.name) {
            Ok(v.name.clone())
        } else {
            Ok(self.array_mut_arg(&v.name, resize))
        }
    }
}
