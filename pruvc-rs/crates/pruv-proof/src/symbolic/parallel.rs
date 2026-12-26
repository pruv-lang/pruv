use super::*;

impl<'a> FnVerifier<'a> {
    /// Only the initializer contract is stable across arbitrary worker assignments.
    fn scratch_invariant(&mut self, scratch: &ast::ParScratch, st: &mut State) -> R<Ast> {
        let Expr::Call(c) = &scratch.init else {
            return Err("expected scratch initializer call".into());
        };
        let f: &'a ast::Function = self
            .program
            .funcs
            .get(&c.name)
            .copied()
            .ok_or("unknown scratch initializer")?;
        let mut env = Env::default();
        for (pm, a) in f.params.iter().zip(&c.args) {
            env.set(&pm.name, self.ev0(a, st, &[], false)?);
        }
        env.set("result", st.env.get(&scratch.name).clone());
        let theta = self.call_mapping(c);
        let saved = std::mem::replace(&mut self.theta, theta);
        let invariant = (|| -> R<Ast> {
            let mut facts = Vec::new();
            for ic in self.call_inv_ensures(f) {
                facts.push(self.ev_ast(&ic.expr, st, &[], false, &env)?);
            }
            for en in &f.ensures {
                facts.push(self.ev_ast(en, st, &[], false, &env)?);
            }
            Ok(self.z.and(&facts))
        })();
        self.theta = saved;
        invariant
    }

    pub(super) fn par_for(&mut self, p: &ast::ParFor, mut st: State) -> R<State> {
        let n = self.ev0_ast(&p.end, &mut st, &[], true)?;
        let w = self.ev0_ast(&p.workers, &mut st, &[], true)?;
        let mut bounds = vec![n.ge_i(0), w.ge_i(1), w.le_i(256)];
        if let Some((limit, weights)) = &p.budget {
            let b = self.ev0_ast(limit, &mut st, &[], true)?;
            let ws = self.ev0(weights, &mut st, &[], true)?;
            bounds.extend([b.ge_i(1), n.le(&ws.try_arr()?.n)]);
        }
        let slot = if let Some(name) = p.slot_name() {
            let before = st.env.get(name).try_arr()?.clone();
            bounds.push(n.le(&before.n));
            let contents = self
                .try_fresh(name, &before.fresh_ty())?
                .try_arr()?
                .a
                .clone();
            let after = before.like(contents, before.n.clone(), name);
            Some((name, before, after))
        } else {
            None
        };
        let ob = self.z.and(&bounds);
        self.prove_core(
            &st,
            &[],
            &ob,
            mk_pos(p.line, p.col),
            "parallel_bounds",
            "parallel range, workers, destination and weight bounds",
            None,
        );
        st.pc.push(ob);
        for scratch in &p.scratch {
            self.ev0(&scratch.init, &mut st.fork(None), &[], true)?;
        }

        let k = self.fresh_int("par_index");
        let mut item = st.fork(Some(self.z.and(&[k.ge_i(0), k.lt(&n)])));
        item.env.set(&p.binder, Val::Int(k.clone()));
        for scratch in &p.scratch {
            let ty = Ty::from_name(&scratch.ty);
            let v = self.try_fresh(&scratch.name, &ty)?;
            if let Some(wf) = self.wf_of_val(&ty, &v)? {
                item.pc.push(wf);
            }
            item.env.set(&scratch.name, v);
            let inv = self.scratch_invariant(scratch, &mut item)?;
            item.pc.push(inv);
        }
        let result = self.ev0(&p.call, &mut item, &[], true)?;
        for scratch in &p.scratch {
            let inv = self.scratch_invariant(scratch, &mut item)?;
            self.prove_core(
                &item,
                &[],
                &inv,
                pos(&scratch.init),
                "parallel_scratch",
                "worker preserves its scratch initializer contract",
                Some(&scratch.name),
            );
        }
        let value = if let Some((line, col)) = p.try_pos {
            let (term, ty) = dt_arg(&result)?;
            let ops = self.model.res(Some(ty))?;
            let mut failed = item.fork(Some(ops.is_err.apply1(term)));
            // Any failing index is a conservative model of the first failure.
            // Only the destination length survives an early return.
            if let Some((name, _, after)) = &slot {
                self.store(&mut failed, name, Val::Arr(after.clone()), &[])?;
            }
            let ret = Ty::from_name(&self.f.ok_or("no enclosing function")?.ret);
            let err = self
                .model
                .res(Some(&ret))?
                .err
                .apply1(&ops.eval.apply1(term));
            self.check_exit(failed, Some(Val::Dt(err, ret)), mk_pos(line, col))?;
            item.pc.push(ops.is_ok.apply1(term));
            ops.oval.as_ref().map(|ov| ov.apply1(term))
        } else if let Some((_, before, _)) = &slot {
            // The same conversion an element store uses: a String or record result becomes a cell.
            Some(self.field_put(&before.elem_ty(), &result, &mut item.pc)?)
        } else {
            None
        };

        if let Some((name, before, after)) = slot {
            let cell = after.a.select(&k);
            let value = value.ok_or("missing slot result")?;
            self.prove_elem_range(
                &item,
                &[],
                pos(&p.call),
                before.elem,
                &value,
                "in parallel assignment",
            );
            self.prove_store_refinement(&item, pos(&p.call), &p.elem_refine, &value)?;
            item.pc.push(cell.eq(&value));
            let relation = self.z.and(&item.pc[st.pc.len()..]);
            // A worker can start each item in a different admissible scratch state.
            // Keep entry terms and the output shared, bind all call-local witnesses inside forall.
            let mut seen = HashSet::from([k.id(), after.a.id()]);
            let mut locals = Vec::new();
            n.free_constants(&mut seen, &mut locals);
            for (_, v) in &st.env.0 {
                if let Ok(parts) = opq_parts(std::slice::from_ref(v)) {
                    for part in parts {
                        part.free_constants(&mut seen, &mut locals);
                    }
                }
            }
            locals.clear();
            relation.free_constants(&mut seen, &mut locals);
            let body = if locals.is_empty() {
                relation
            } else {
                self.z.exists(&locals, &relation, &[])
            };
            st.pc.push(self.forall_q(&k, &self.z.int(0), &n, &body));
            st.pc
                .push(self.forall_q(&k, &n, &before.n, &cell.eq(&before.a.select(&k))));
            self.store(&mut st, name, Val::Arr(after), &[])?;
        }
        Ok(st)
    }

    /// verify.py `par` (G7): entry actuals and requires, all finals, joined ensures,
    /// then refinements checked using only the corresponding branch's ensures.
    pub(super) fn par(&mut self, p: &ast::Par, st: &State) -> R<State> {
        let mut st = st.fork(None);
        let mut branches = Vec::new();
        for e in &p.calls {
            let c = match e {
                Expr::Call(c) => c,
                _ => return Err("par: not a call".into()),
            };
            let f: &'a ast::Function = self
                .program
                .funcs
                .get(&c.name)
                .copied()
                .ok_or_else(|| format!("'{}'", c.name))?;
            let mut args = Vec::new();
            for a in &c.args {
                args.push(self.ev0(a, &mut st, &[], true)?);
            }
            let mut cenv = Env::default();
            for (pm, a) in f.params.iter().zip(&args) {
                cenv.set(&pm.name, a.clone());
            }
            let ios: Vec<usize> = f
                .params
                .iter()
                .enumerate()
                .filter(|(_, pm)| pm.mode_pos.is_some())
                .map(|(i, _)| i)
                .collect();
            for &i in &ios {
                cenv.set(&old_key(&f.params[i].name), args[i].clone());
            }
            let theta: Mapping = match &c.inst {
                Some(i) => i
                    .subst
                    .iter()
                    .map(|(o, idx, t)| ((o.clone(), *idx), t.clone()))
                    .collect(),
                None => Mapping::new(),
            };
            branches.push((e, f, cenv, ios, theta));
        }
        for (e, f, cenv, _, theta) in &branches {
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                self.prove_call_inv_requires(e, f, &mut st, &[], cenv)?;
                for req in &f.requires {
                    let ob = self.ev_ast(req, &mut st, &[], false, cenv)?;
                    self.prove_core(
                        &st,
                        &[],
                        &ob,
                        pos(e),
                        "call_requires",
                        &format!(
                            "precondition of {} (line {})",
                            f.name,
                            pruv_core::diagnostic::plain_line(req.line())
                        ),
                        None,
                    );
                }
                self.termination(e, f, &mut st, &[], cenv)?;
                self.call_cost(e, f, &mut st, &[], cenv)
            })();
            self.theta = saved;
            r?;
        }
        for (e, f, cenv, ios, theta) in &mut branches {
            if !ios.is_empty() {
                // A generic resizable final takes the branch's element type
                let saved = std::mem::replace(&mut self.theta, theta.clone());
                let r = self.inout_finals(e, f, ios, cenv, &mut st, &[]);
                self.theta = saved;
                r?;
            }
        }
        let base = st.fork(None);
        for (_, f, cenv, _, theta) in &branches {
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                for ic in self.call_inv_ensures(f) {
                    let ob = self.ev_ast(&ic.expr, &mut st, &[], false, cenv)?;
                    self.assume(&mut st, &[], ob);
                }
                for en in &f.ensures {
                    let ob = self.ev_ast(en, &mut st, &[], false, cenv)?;
                    self.assume(&mut st, &[], ob);
                }
                Ok(())
            })();
            self.theta = saved;
            r?;
        }
        for (e, f, cenv, ios, theta) in &branches {
            let c = match e {
                Expr::Call(c) => c,
                _ => unreachable!(),
            };
            if !ios
                .iter()
                .any(|&i| matches!(&c.args[i], Expr::InoutArg(ia) if !ia.post_refine.is_empty()))
            {
                continue;
            }
            let mut b = base.fork(None);
            let saved = std::mem::replace(&mut self.theta, theta.clone());
            let r = (|| -> R<()> {
                for ic in self.call_inv_ensures(f) {
                    let ob = self.ev_ast(&ic.expr, &mut b, &[], false, cenv)?;
                    self.assume(&mut b, &[], ob);
                }
                for en in &f.ensures {
                    let ob = self.ev_ast(en, &mut b, &[], false, cenv)?;
                    self.assume(&mut b, &[], ob);
                }
                Ok(())
            })();
            self.theta = saved;
            r?;
            for &i in ios {
                if let Expr::InoutArg(ia) = &c.args[i] {
                    for a in &ia.post_refine {
                        st.pc.push(self.check_assert(a, &mut b)?);
                    }
                }
            }
        }
        Ok(st)
    }
}
