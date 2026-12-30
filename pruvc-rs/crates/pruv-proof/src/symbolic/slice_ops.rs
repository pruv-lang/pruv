//! List operations that set a length: vec_reserve, vec_resize (hand Rust `v.resize(n, x)`) and
//! vec_from_elem (hand Rust `vec![x; n]`); and vec_retain (hand Rust `v.retain(..)`).

use super::*;

/// The arguments of a catalog call that have a value. A callback name is metadata, so a sort evaluates only
/// its list; a retain also evaluates the captures of its closure.
pub(super) fn catalog_operands(x: &ast::Call) -> Vec<&Expr> {
    if !pruv_core::foreign::is_vec_callback(&x.name) {
        return x.args.iter().collect();
    }
    let mut operands: Vec<&Expr> = x.args.iter().take(1).collect();
    if let (true, Some(Expr::Call(lit))) = (x.name == "vec_retain", x.args.get(1)) {
        operands.extend(&lit.args);
    }
    operands
}

impl<'a> FnVerifier<'a> {
    /// What a named list callback says about `result`, its value on these arguments: its automatic value
    /// and its `ensures`.
    pub(super) fn callback_facts(
        &mut self,
        name: &str,
        args: Vec<Val>,
        result: &Ast,
        st: &State,
    ) -> R<Ast> {
        let f = self.program.funcs[name];
        let z = self.z.clone();
        let mut env = Env::default();
        for (param, value) in f.params.iter().zip(args) {
            env.set(&param.name, value);
        }
        let mut scratch = st.fork(None);
        let boolean = f.ret == "bool";
        let mut facts = vec![];
        if !boolean {
            facts.push(in_range(&z, result));
        }
        if let Some(template) = &f.x_auto {
            facts.push(result.eq(&self.ev_ast(template, &mut scratch, &[], false, &env)?));
        }
        let value = if boolean {
            Val::Bool(result.clone())
        } else {
            Val::Int(result.clone())
        };
        env.set("result", value);
        for ensures in &f.ensures {
            facts.push(self.ev_ast(ensures, &mut scratch, &[], false, &env)?);
        }
        Ok(z.and(&facts))
    }

    /// R-6e-36: `vec_retain(inout v, keep)` leaves the elements on which the callback returned true, in their
    /// order. It runs once on every element, so `keep(i)` is its result on the old element `i`, deterministic
    /// or not.
    pub(super) fn vec_retain(
        &mut self,
        e: &Expr,
        x: &ast::Call,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
    ) -> R<Val> {
        let z = self.z.clone();
        let v = args
            .first()
            .ok_or_else(|| "not enough values to unpack".to_string())?
            .try_arr()?
            .clone();
        let Expr::InoutArg(place) = &x.args[0] else {
            return Err("missing inout place".into());
        };
        let name = match &x.args[1] {
            Expr::Var(f) => f.name.clone(),
            Expr::Call(lit) => lit.name.clone(),
            _ => return Err("missing retain callback".into()),
        };
        let mut values = args[1..].to_vec();
        let ty = self
            .t(place.ty.as_deref())
            .ok_or("missing collection place type")?;
        let fresh = self.try_fresh("vec_retain", &ty)?;
        let after = fresh.try_arr()?.a.clone();
        let len = z.fresh_int_const("vec_retain_len");
        self.assume(st, g, z.and(&[len.ge_i(0), len.le(&v.n)]));
        let int = z.int_sort();
        let p = z.func_decl(
            &format!("vec_retain!p{}", self.k),
            std::slice::from_ref(&int),
            &int,
        );
        let q = z.func_decl(
            &format!("vec_retain!q{}", self.k),
            std::slice::from_ref(&int),
            &int,
        );
        let keep = z.func_decl(
            &format!("vec_retain!keep{}", self.k),
            std::slice::from_ref(&int),
            &z.bool_sort(),
        );
        self.k += 1;
        let i = z.fresh_int_const("vec_retain_i");
        let j = z.fresh_int_const("vec_retain_j");
        let old = |index: &Ast| z.and(&[index.ge_i(0), index.lt(&v.n)]);
        let new = |index: &Ast| z.and(&[index.ge_i(0), index.lt(&len)]);
        let one = std::slice::from_ref(&i);

        // every kept element is an old one that passed, and the kept ones stay in order
        let (after_i, qi, qj) = (after.select(&i), q.apply1(&i), q.apply1(&j));
        let from = z.and(&[
            old(&qi),
            keep.apply1(&qi),
            p.apply1(&qi).eq(&i),
            after_i.raw_eq(&v.a.select(&qi)),
        ]);
        self.assume(
            st,
            g,
            z.forall_multi(one, &new(&i).implies(&from), std::slice::from_ref(&after_i)),
        );
        let ordered = z.and(&[new(&i), new(&j), i.lt(&j)]).implies(&qi.lt(&qj));
        let order = z.forall_multi(&[i.clone(), j.clone()], &ordered, &[qi, qj]);
        self.assume(st, g, order);

        // every old element that passed is kept
        let (before_i, pi) = (v.a.select(&i), p.apply1(&i));
        let to = z.and(&[
            new(&pi),
            q.apply1(&pi).eq(&i),
            before_i.raw_eq(&after.select(&pi)),
        ]);
        let kept = old(&i).implies(&keep.apply1(&i).implies(&to));
        let kept = if invalid_trigger_term(&v.a) {
            z.forall(one, &kept, &[])
        } else {
            z.forall_multi(one, &kept, std::slice::from_ref(&before_i))
        };
        self.assume(st, g, kept);

        // what the callback's contract says about each call
        let f = self.program.funcs[name.as_str()];
        let param = f.params[values.len()].ty.as_str();
        let elem = if matches!(param, "str" | "array_u8") {
            v.elem_ty()
        } else {
            Ty::from_name(param)
        };
        values.push(self.field_val(&elem, before_i, &v.name)?);
        let result = keep.apply1(&i);
        self.qstack.push(i.clone());
        let semantics = self.callback_facts(&name, values, &result, st);
        self.qstack.pop();
        let facts = z.forall_multi(
            one,
            &old(&i).implies(&semantics?),
            std::slice::from_ref(&result),
        );
        self.assume(st, g, facts);

        let out = v.like(after, len, &v.name);
        self.store_collection_place(&place.expr, st, Val::Arr(out), g)?;
        self.post_refine(e, &[0], st, g)?;
        Ok(Val::Unit)
    }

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
