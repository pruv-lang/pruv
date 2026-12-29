use super::*;

impl<'a> FnVerifier<'a> {
    /// R-6-2h, R-6-2i: the quantified facts of an applied text or view result; a `[u8]` view need not be UTF-8
    pub(super) fn ens_text_facts(&self, ty: &Ty, res: &Val) -> R<Vec<Ast>> {
        let mut facts: Vec<Ast> = self.wf_of_val(ty, res)?.into_iter().collect();
        if !matches!(ty, Ty::Array(_)) {
            facts.extend(self.str_utf8(&Ty::Str, res));
        }
        Ok(facts)
    }

    pub(super) fn exec_call(
        &mut self,
        e: &Expr,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let z = self.z.clone();
        let arg = |i: usize| {
            args.get(i)
                .ok_or_else(|| "missing proc_exec argument".to_string())
        };

        let Expr::Call(call) = e else {
            return Err("proc_exec: expected call".into());
        };
        let shape = pruv_core::foreign::exec_shape(&call.name).unwrap();
        let old_out = arg(shape.out)?.try_arr()?;
        let old_err = arg(shape.err)?.try_arr()?;
        let out_cap = arg(shape.out + 1)?.try_ast()?;
        let err_cap = arg(shape.err + 1)?.try_ast()?;
        let tail = match shape.tail {
            Some(i) => arg(i)?.try_ast()?.clone(),
            None => z.int(0),
        };
        let capacity = out_cap.add(&tail);
        let out_limit = old_out.n.add(&capacity);
        let err_limit = old_err.n.add(err_cap);

        self.proc_need(
            st,
            g,
            e,
            code,
            &format!("precondition of {} (catalog)", call.name),
            z.and(&[
                out_cap.ge_i(0),
                tail.ge_i(0),
                err_cap.ge_i(0),
                out_limit.le_i(MAX_LEN),
                err_limit.le_i(MAX_LEN),
            ]),
        );

        let rt = rty.ok_or("proc_exec: missing result type")?;
        let res = self.try_fresh("proc_exec", &rt)?;
        if let Some(wf) = self.wf_of_val(&rt, &res)? {
            self.assume(st, g, wf);
        }
        let (term, ty) = dt_arg(&res)?;
        let fields = self.model.struct_info(ty)?;
        let error = fields.accs[1].apply1(term);
        let out_len = fields.accs[7].apply1(term);

        let total = fields.accs[9].apply1(term);
        let retained = if shape.tail.is_some() {
            z.and(&[
                out_len.le(&total),
                total.le(&capacity).implies(&out_len.eq(&total)),
                total.gt(&capacity).implies(&out_len.eq(&capacity)),
            ])
        } else {
            total.eq(&out_len)
        };
        let bytes = Ty::from_name("array_u8");
        let out = self.try_fresh("proc_exec_out", &bytes)?;
        let err = self.try_fresh("proc_exec_err", &bytes)?;
        for value in [&out, &err] {
            if let Some(wf) = self.wf_of_val(&bytes, value)? {
                self.assume(st, g, wf);
            }
        }
        let new_out = out.try_arr()?;
        let new_err = err.try_arr()?;
        self.assume(
            st,
            g,
            z.and(&[
                error.ge_i(0),
                error.le_i(6),
                out_len.ge_i(0),
                out_len.le(&capacity),
                retained,
                new_out.n.eq(&old_out.n.add(&out_len)),
                new_err.n.le(&err_limit),
            ]),
        );

        for (old, new) in [(old_out, new_out), (old_err, new_err)] {
            self.assume(st, g, new.n.ge(&old.n));
            let i = z.fresh_int_const("proc_exec_prefix");
            let in_prefix = z.and(&[i.ge_i(0), i.lt(&old.n)]);
            let same_byte = new.a.select(&i).eq(&old.a.select(&i));
            self.assume(
                st,
                g,
                z.forall(
                    std::slice::from_ref(&i),
                    &in_prefix.implies(&same_byte),
                    &[],
                ),
            );
        }
        for (idx, value) in [(shape.out, out), (shape.err, err)] {
            let Some(Expr::InoutArg(place)) = call.args.get(idx) else {
                return Err("proc_exec: missing inout argument".into());
            };
            self.store_collection_place(&place.expr, st, value, g)?;
        }
        self.post_refine(e, &[shape.out, shape.err], st, g)?;
        Ok(res)
    }
}
