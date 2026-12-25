use super::*;

impl FnVerifier<'_> {
    pub(super) fn live_call(
        &mut self,
        e: &Expr,
        args: &[Val],
        st: &mut State,
        g: &[Ast],
        code: bool,
        rty: Option<Ty>,
    ) -> R<Val> {
        let Expr::Call(call) = e else {
            return Err("expected process call".into());
        };
        let n = call.name.as_str();
        let z = self.z.clone();
        let what = format!("precondition of {n} (catalog)");
        let rt = rty.ok_or("missing live process result type")?;
        let res = self.try_fresh(n, &rt)?;
        if let Some(w) = self.wf_of_val(&rt, &res)? {
            self.assume(st, g, w);
        }
        let (idx, value) = match n {
            "proc_live_spawn" => {
                let (term, ty) = dt_arg(&res)?;
                let some = self.model.opt(Some(ty))?.is_some.apply1(term);
                let err = z.fresh_int_const("live_spawn_error");
                self.assume(
                    st,
                    g,
                    z.and(&[err.ge_i(0), err.le_i(2), some.eq(&err.eq(&z.int(0)))]),
                );
                (7, Val::Int(err))
            }
            "proc_live_end" => {
                let ms = args[1].try_ast()?;
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[ms.ge_i(0), ms.le_i(MAX_LEN)]),
                );
                let (term, ty) = dt_arg(&res)?;
                let result = self.model.res(Some(ty))?;
                let err = result.eval.apply1(term);
                self.assume(
                    st,
                    g,
                    result
                        .is_ok
                        .apply1(term)
                        .not()
                        .implies(&z.and(&[err.ge_i(5), err.le_i(6)])),
                );
                return Ok(res);
            }
            "proc_live_read" => {
                let old = args[1].try_arr()?;
                let start = args[2].try_ast()?;
                self.proc_need(
                    st,
                    g,
                    e,
                    code,
                    &what,
                    z.and(&[start.ge_i(0), start.lt(&old.n)]),
                );
                let ty = Ty::from_name("array_u8");
                let buf = self.try_fresh("live_buf", &ty)?;
                if let Some(w) = self.wf_of_val(&ty, &buf)? {
                    self.assume(st, g, w);
                }
                let new = buf.try_arr()?;
                let got = res.try_ast()?;
                let k = z.fresh_int_const("live_prefix");
                let prefix = z.and(&[k.ge_i(0), k.lt(start)]);
                let same = new.a.select(&k).eq(&old.a.select(&k));
                self.assume(
                    st,
                    g,
                    z.and(&[
                        got.ge_i(-2),
                        start.add(got).le(&old.n),
                        new.n.eq(&old.n),
                        z.forall(std::slice::from_ref(&k), &prefix.implies(&same), &[]),
                    ]),
                );
                (1, buf)
            }
            _ => return Err("unknown live process operation".into()),
        };
        let Expr::InoutArg(place) = &call.args[idx] else {
            return Err("missing process output".into());
        };
        self.store_collection_place(&place.expr, st, value, g)?;
        self.post_refine(e, &[idx], st, g)?;
        Ok(res)
    }
}
