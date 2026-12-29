//! Proof encoding of trusted handles with `ghost { .. }` fields.
//!
//! A ghost field is a byte string that no run ever builds: it has no memory bound, and what a
//! deterministic function says about it depends on its contents only.
use super::*;

/// One argument of a deterministic application: a sequence is its contents and length.
enum Part {
    Seq(Ast, Ast),
    Scalar(Ast),
}

/// The deterministic `bool` / integer applications built so far, per function.
#[derive(Default)]
pub(super) struct Apps(HashMap<String, Vec<(Vec<Part>, Ast)>>);

/// Marks an application seen on a path in `State::app_ids`.
pub(super) const TAG: u32 = u32::MAX - 1;

impl FnVerifier<'_> {
    /// `0 <= len` and bytes for every ghost field. No `2^40` bound: nothing is stored, and with the
    /// bound a few large updates would contradict it and prove anything.
    pub(super) fn ghost_wf(&self, ty: &Ty, v: &Ast) -> R<Option<Ast>> {
        let bytes = Ty::Array(Elem::U8);
        let width = Model::buf_elem(&bytes)
            .narrow_width()
            .ok_or("ghost field without a byte width")?;
        let mut parts = Vec::new();
        for acc in &self.model.struct_info(ty)?.accs {
            let (a, n) = self.model.buf_parts(&bytes, &acc.apply1(v))?;
            parts.push(Some(n.ge_i(0)));
            parts.push(Some(self.narrow_elem_domain(&a, &n, width)));
        }
        Ok(conj(&self.z, parts))
    }

    /// What the proof of `f` may rely on about its parameters, asked of the arguments of an
    /// application in a program with ghost handles: ghost bytes have no `2^40` bound, so `f`'s
    /// ensures say nothing about longer ones.
    pub(super) fn ghost_domain(&self, f: &ast::Function, args: &[Val]) -> R<Vec<Ast>> {
        let mut out = Vec::new();
        if !self.model.has_ghost() {
            return Ok(out);
        }
        for (p, a) in f.params.iter().zip(args.iter()) {
            match a {
                Val::Arr(x) => out.push(x.n.le_i(MAX_LEN)),
                Val::Dt(..) => out.extend(self.wf_of_val(&Ty::from_name(&p.ty), a)?),
                _ => {}
            }
        }
        Ok(out)
    }

    /// The term mentions a variable bound by an enclosing quantifier
    pub(super) fn under_binder(&self, t: &Ast) -> bool {
        self.qstack.iter().any(|q| t.occurs(q))
    }

    /// In a program with ghost handles, two applications `F(x..)`, `F(y..)` on a path are equal or
    /// some argument differs: a sequence in length or at one index, a scalar in value. The index is
    /// a fresh constant, so the fact stays quantifier free.
    pub(super) fn content_lemma(
        &mut self,
        name: &str,
        args: &[Val],
        app: &Ast,
        st: &mut State,
    ) -> R<()> {
        let key = (app.id(), vec![TAG]);
        if st.app_ids.contains(&key) || !self.model.has_ghost() {
            return Ok(());
        }
        let mut parts = Vec::new();
        for a in args {
            parts.push(match a {
                Val::Arr(x) => Part::Seq(x.a.clone(), x.n.clone()),
                v => Part::Scalar(v.try_ast()?.clone()),
            });
        }
        if parts.iter().any(|p| match p {
            Part::Seq(a, n) => self.under_binder(a) || self.under_binder(n),
            Part::Scalar(v) => self.under_binder(v),
        }) {
            return Ok(());
        }
        let mut apps = std::mem::take(&mut self.ghost_apps);
        let list = apps.0.entry(name.to_string()).or_default();
        for (prior, res) in list.iter() {
            if res.id() == app.id() || !st.app_ids.contains(&(res.id(), vec![TAG])) {
                continue;
            }
            let mut either = vec![app.eq(res)];
            for pair in parts.iter().zip(prior) {
                match pair {
                    (Part::Seq(a, n), Part::Seq(b, m)) => {
                        let k = self.fresh_int("ghost!k");
                        either.push(n.ne(m));
                        let ne = a.select(&k).ne(&b.select(&k));
                        either.push(self.z.and(&[k.ge_i(0), k.lt(n), ne]));
                    }
                    (Part::Scalar(x), Part::Scalar(y)) => either.push(x.ne(y)),
                    _ => return Err(format!("arguments of '{name}' changed shape")),
                }
            }
            st.pc.push(self.z.or(&either));
        }
        if !list.iter().any(|(_, res)| res.id() == app.id()) {
            list.push((parts, app.clone()));
        }
        self.ghost_apps = apps;
        std::rc::Rc::make_mut(&mut st.app_ids).insert(key);
        Ok(())
    }
}
