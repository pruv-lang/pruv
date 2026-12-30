//! List operations that set a length: vec_reserve, vec_resize (hand Rust `v.resize(n, x)`) and
//! vec_from_elem (hand Rust `vec![x; n]`).

use super::*;

impl<'a> FnVerifier<'a> {
    pub(super) fn list_length_call(
        &mut self,
        e: &Expr,
        x: &ast::Call,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
    ) -> R<Val> {
        let n = x.name.as_str();
        let z = self.z.clone();
        let arg = |i: usize| {
            args.get(i)
                .ok_or_else(|| "not enough values to unpack".to_string())
        };
        // vec_from_elem(n, x) has the count first; the others follow the list
        let count = arg(usize::from(n != "vec_from_elem"))?.try_ast()?.clone();
        if code {
            self.prove_core(
                st,
                g,
                &z.and(&[count.ge_i(0), count.le_i(MAX_LEN)]),
                pos(e),
                "call_requires",
                &format!("precondition of {} (catalog)", n),
                None,
            );
        }
        match n {
            // the length equals the count; every element is the value
            "vec_from_elem" => {
                let rt = self.t(x.ty.as_deref()).ok_or("fresh: None")?;
                let fresh = self.try_fresh(n, &rt)?;
                let v = fresh.try_arr()?;
                let value = self.field_put(&v.elem_ty(), arg(1)?, &mut st.pc)?;
                let all = z.const_array(&z.int_sort(), &value);
                Ok(Val::Arr(v.like(all, count, n)))
            }
            // the kept prefix stays; every element from the old length on is the value
            "vec_resize" => {
                let v = arg(0)?.try_arr()?.clone();
                let value = self.field_put(&v.elem_ty(), arg(2)?, &mut st.pc)?;
                let k = z.fresh_int_const("resize_index");
                let element = z.ite(&k.lt(&v.n), &v.a.select(&k), &value);
                let a = z.lambda(std::slice::from_ref(&k), &element);
                let Expr::InoutArg(place) = &x.args[0] else {
                    return Err("missing inout place".into());
                };
                let out = v.like(a, count, n);
                self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
                Ok(Val::Unit)
            }
            _ => Ok(Val::Unit), // vec_reserve changes capacity only
        }
    }
}
