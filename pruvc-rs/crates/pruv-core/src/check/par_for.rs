//! Parallel calls and worker loops share argument, alias and effect checks.

use super::*;

impl Checker {
    pub(super) fn par_positions<'a>(
        exprs: impl IntoIterator<Item = &'a Expr>,
    ) -> Result<(), Box<PruvError>> {
        for e in exprs {
            Self::check_try_position(e, e.line(), e.col())?;
        }
        Ok(())
    }

    fn par_borrow(&self, a: &Expr, scope: &Scope) -> Result<(), Box<PruvError>> {
        let value = match a {
            Expr::InoutArg(arg) => &*arg.expr,
            _ => a,
        };
        let place_binding = place_root(value)
            .and_then(|name| scope.get(name))
            .is_some_and(|entry| entry.kind == "inout" && entry.mutable);
        if place_binding
            || matches!(a, Expr::Var(x) if scope.get(&x.name).is_some_and(|e| e.kind == "ref_local"))
            || matches!(a, Expr::FieldAccess(x) if self.is_borrowed_field(&x.base, &x.field))
        {
            return Err(terr(
                a.line(),
                a.col(),
                "borrow_signature",
                "borrowed values cannot cross a par branch boundary",
                "",
            )
            .into());
        }
        Ok(())
    }

    fn par_for_call(
        &mut self,
        e: &mut Expr,
        scope: &Scope,
        slot: Option<&str>,
        scratch: &[ParScratch],
        item: bool,
    ) -> Result<GType, Box<PruvError>> {
        let c = self.par_target(e, true)?;
        let local = |name: &str| scratch.iter().any(|x| x.name == name);
        let takes = self.takes.get(&c.name);
        for (index, arg) in c.args.iter().enumerate() {
            self.par_borrow(arg, scope)?;
            if takes.and_then(|modes| modes.get(index)) == Some(&true) {
                return Err(terr(
                    arg.line(),
                    arg.col(),
                    "parallel_argument",
                    "worker arguments cannot consume a shared value",
                    "pass a read-only argument",
                )
                .into());
            }
            let bad = |code, msg| terr(arg.line(), arg.col(), code, msg, "");
            match arg {
                Expr::Var(v) if slot == Some(&v.name) => {
                    return Err(bad("parallel_alias", "the destination cannot be shared").into())
                }
                Expr::Var(v) if local(&v.name) => {
                    return Err(bad("parallel_scratch", "pass scratch only as inout").into())
                }
                Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_) | Expr::StrLit(_) => {}
                Expr::InoutArg(a) => {
                    if matches!(&*a.expr, Expr::Var(v) if slot == Some(&v.name)) {
                        return Err(bad(
                            "parallel_alias",
                            "the destination cannot be passed inout",
                        )
                        .into());
                    }
                    if !item || !matches!(&*a.expr, Expr::Var(v) if local(&v.name)) {
                        return Err(bad(
                            "parallel_scratch",
                            "only worker scratch may be passed inout",
                        )
                        .into());
                    }
                }
                _ => {
                    return Err(bad(
                        "parallel_argument",
                        "expected a name, literal or inout scratch",
                    )
                    .into())
                }
            }
        }
        self.ckind = "par";
        self.boundary = boundary_of(e);
        let ty = self.expr(e, scope, false);
        self.ckind = "code";
        self.boundary = None;
        let ty = ty?;
        if let Expr::Call(call) = e {
            for arg in &call.args {
                // The handle is not `Sync`: two workers cannot read one Process.
                if self.par_arg_type(arg)?.is_some_and(|t| t.name == "process") {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "parallel_argument",
                        "a Process cannot be shared between workers",
                        "spawn and wait for it inside the worker call",
                    )
                    .into());
                }
            }
        }
        Ok(ty)
    }

    pub(super) fn par_for(&mut self, p: &mut ParFor, scope: &Scope) -> Result<(), Box<PruvError>> {
        let (line, col) = (p.line, p.col);
        if self.cur_cost {
            return Err(PruvError::new(
                "effect",
                line,
                col,
                "cost_unsupported",
                "cost functions cannot contain par for",
                "",
            )
            .into());
        }
        self.expect(&mut p.end, &i64t(), scope, false, None)?;
        self.expect(&mut p.workers, &i64t(), scope, false, None)?;
        let slot = p.slot.as_ref().map(|(name, _)| name.as_str());
        if let Some((limit, weights)) = &mut p.budget {
            self.expect(limit, &i64t(), scope, false, None)?;
            if !matches!(weights, Expr::Var(_)) {
                return Err(terr(
                    line,
                    col,
                    "parallel_argument",
                    "expected a weight array name",
                    "",
                )
                .into());
            }
            if matches!(weights, Expr::Var(v) if slot == Some(&v.name)) {
                return Err(terr(
                    line,
                    col,
                    "parallel_alias",
                    "weights cannot be the destination",
                    "",
                )
                .into());
            }
            self.par_borrow(weights, scope)?;
            self.expect(weights, &GType::array(), scope, false, None)?;
        }
        let context = slot.map_or(InoutContext::Value, |name| {
            InoutContext::PlaceAssignment(name, &[])
        });
        if let Some((limit, weights)) = &p.budget {
            self.check_inout_context(&[&p.end, &p.workers, limit, weights], context)?;
        } else {
            self.check_inout_context(&[&p.end, &p.workers], context)?;
        }
        let mut inner = scope.clone();
        if inner
            .insert(
                p.binder.clone(),
                Entry {
                    ty: i64t(),
                    mutable: false,
                    kind: "local",
                },
            )
            .is_some()
        {
            return Err(terr(
                line,
                col,
                "shadow",
                "parallel binder shadows an existing name",
                "",
            )
            .into());
        }
        let mut calls = Vec::with_capacity(p.scratch.len() + 1);
        for s in &mut p.scratch {
            let ty = GType::from_key(&s.ty);
            self.check_type(line, col, &ty)?;
            if inner.contains_key(&s.name)
                || self.par_for_call(&mut s.init, scope, slot, &[], false)? != ty
            {
                return Err(terr(
                    line,
                    col,
                    "parallel_scratch",
                    "scratch needs a fresh name and matching initializer type",
                    "",
                )
                .into());
            }
            inner.insert(
                s.name.clone(),
                Entry {
                    ty,
                    mutable: true,
                    kind: "local",
                },
            );
            calls.push(s.init.clone());
        }
        let mut ty = self.par_for_call(&mut p.call, &inner, slot, &p.scratch, true)?;
        calls.push(p.call.clone());
        if let Some((line, col)) = p.try_pos {
            self.check_try_result(&ty, line, col)?;
            ty = ty.args.first().cloned().unwrap_or_else(i64t);
        }
        if let Some((name, index)) = &mut p.slot {
            self.check_iteration_borrow(line, col, name, &[])?;
            self.check_borrow(line, col, name, &[])?;
            let dst = self.lookup(line, col, name, scope, &[])?;
            let owned = dst.ty.name == "vec"
                && dst.ty.owner.is_none()
                && dst.ty.args.as_slice() == std::slice::from_ref(&ty)
                && self.par_owned_slot(&ty);
            if !matches!(index, Expr::Var(v) if v.name == p.binder)
                || !dst.mutable && dst.kind != "inout"
                || !owned && dst.ty.array_elem().as_ref() != Some(&ty)
            {
                return Err(terr(line, col, "parallel_slot", "expected a writable array, or a Vec of String or plain records, indexed by the parallel binder with matching element type", "").into());
            }
            self.expect_index(index, &inner, false)?;
        } else if ty != unitt() {
            return Err(terr(
                line,
                col,
                "parallel_call",
                "a discarded parallel call must return unit",
                "",
            )
            .into());
        }
        self.par_groups.push((true, calls));
        Ok(())
    }

    // G7: preserve Python's validation order and source-order alias witnesses.
    pub(super) fn par(&mut self, p: &mut Par, scope: &Scope) -> Res<()> {
        if p.calls.len() < 2 {
            return Err(terr(
                p.line,
                p.col,
                "parallel_arity",
                format!(
                    "a par group needs at least two branch calls, found {}",
                    p.calls.len()
                ),
                "write a single ordinary call instead of a par group",
            ));
        }
        for e in &p.calls {
            self.par_target(e, false)?;
        }
        for e in &mut p.calls {
            self.ckind = "par";
            self.boundary = boundary_of(e);
            self.expr(e, scope, false)?;
        }
        self.ckind = "code";
        self.boundary = None;
        for e in &p.calls {
            if let Expr::Call(c) = e {
                for a in &c.args {
                    self.par_borrow(a, scope).map_err(|e| *e)?;
                }
            }
            self.par_args(e)?;
        }
        Self::par_overlap(&p.calls)?;
        self.par_groups.push((false, p.calls.clone()));
        Ok(())
    }

    fn par_target<'a>(&self, e: &'a Expr, is_for: bool) -> Res<&'a Call> {
        let c = match e {
            Expr::Call(c) => c,
            _ => {
                return Err(terr(
                    e.line(),
                    e.col(),
                    "parallel_call",
                    "a par branch must be a call to a Pruv function",
                    "call a unit Pruv helper that takes the arrays as inout parameters",
                ))
            }
        };
        let n = &c.name;
        if let Some(f) = self.funcs.get(n) {
            if f.foreign {
                return Err(terr(
                    c.line,
                    c.col,
                    "parallel_call",
                    format!("{} is a trusted rust fn: it cannot be a par branch", n),
                    "call a unit Pruv helper, and keep trusted rust fns outside the par group",
                ));
            }
            if is_for && (f.lemma || f.pred) {
                return Err(terr(
                    c.line,
                    c.col,
                    "parallel_call",
                    "expected an ordinary Pruv function",
                    "",
                ));
            }
            if !is_for && f.ret != unitt() {
                return Err(terr(
                    c.line,
                    c.col,
                    "parallel_call",
                    format!("{} returns {}: a par branch must return ()", n, tn(&f.ret)),
                    "call a unit Pruv helper and pass results back through whole inout arrays",
                ));
            }
        } else if is_for {
            return Err(terr(
                c.line,
                c.col,
                "parallel_call",
                "expected an ordinary Pruv function",
                "",
            ));
        } else if [
            "len",
            "alloc",
            "copy",
            "print",
            "is_char_boundary",
            "substr",
            "utf8_valid",
            "utf8_valid_span",
            "sha256",
            "str_from_utf8_view",
            "str_from_utf8",
            "truncate",
            "eq_range",
            "find_byte",
            "floor_char_boundary",
            "resize",
            "copy_range",
            "copy_within",
            "arr_reserve",
            "arr_push",
            "arr_append",
            "arr_truncate",
            "arr_sort",
            "arr_binary_search",
            "subview",
            "str_into_bytes",
            "str_bytes",
            "div_euclid",
            "rem_euclid",
            "trailing_zeros",
        ]
        .contains(&n.as_str())
            || is_bit_builtin(n)
            || is_word_builtin(n)
            || crate::intwidth::of(n).is_some()
            || contract_only(n).is_some()
            || is_catalog(n)
            || (n == "old" && self.uses_inout)
        {
            return Err(terr(
                c.line,
                c.col,
                "parallel_call",
                format!(
                    "{} is a builtin or catalog operation: it cannot be a par branch",
                    n
                ),
                "call a unit Pruv helper that performs the operation",
            ));
        }
        Ok(c)
    }

    /// R-6i-1: owned values a worker may hand back into a `Vec` slot: a String, or a record made of
    /// scalars, Strings, scalar buffers and such records. Host handles and borrows cannot cross threads.
    fn par_owned_slot(&self, t: &GType) -> bool {
        if *t == GType::from_key("string") {
            return true;
        }
        if !t.args.is_empty() || t.owner.is_some() {
            return false;
        }
        let Some(TypeDecl::Struct(s)) = self.decls.get(&t.name) else {
            return false;
        };
        !s.is_handle()
            && s.host.is_none()
            && !crate::borrowed::borrowing_decl(&self.decls[&t.name])
            && s.fields.iter().all(|f| {
                let ft = GType::from_key(&f.ty);
                matches!(ft.name.as_str(), "i64" | "bool" | "f64") && ft.args.is_empty()
                    || crate::intwidth::of(&ft.name).is_some()
                    || ft.is_array() && ft.args.is_empty()
                    || self.par_owned_slot(&ft)
            })
    }

    fn par_type_ok(&self, t: &GType) -> bool {
        is_element(t, &self.elem_params)
            || (t.args.is_empty() && t.is_array())
            || (t.name == "array"
                && t.args.len() == 1
                && t.args[0].owner.is_some()
                && is_element(&t.args[0], &self.elem_params))
    }

    // Call only after expression checking has resolved the argument types.
    fn par_arg_type(&self, arg: &Expr) -> Result<Option<GType>, Box<PruvError>> {
        let t = expr_ty(arg).as_ref().map(|k| GType::from_key(k));
        if t.as_ref()
            .and_then(|t| self.decls.get(&t.name))
            .is_some_and(crate::borrowed::borrowing_decl)
        {
            return Err(terr(
                arg.line(),
                arg.col(),
                "borrow_signature",
                "borrowed values cannot cross a par branch boundary",
                "",
            )
            .into());
        }
        Ok(t)
    }

    fn par_args(&self, e: &Expr) -> Res<()> {
        if let Expr::Call(c) = e {
            for arg in &c.args {
                if !matches!(
                    arg,
                    Expr::InoutArg(_) | Expr::Var(_) | Expr::IntLit(_) | Expr::BoolLit(_)
                ) || matches!(arg, Expr::InoutArg(a) if !matches!(&*a.expr, Expr::Var(_)))
                {
                    return Err(terr(arg.line(), arg.col(), "parallel_argument",
                        "a par branch argument must be a binding name, an integer or bool literal, or `inout name`",
                        "bind the value before the group, e.g. `let n: i64 = len(a);`, and pass n"));
                }
                let t = self.par_arg_type(arg).map_err(|e| *e)?;
                if !t.as_ref().is_some_and(|t| self.par_type_ok(t)) {
                    return Err(terr(
                        arg.line(),
                        arg.col(),
                        "parallel_argument",
                        format!(
                            "an argument of type {} cannot cross a par branch boundary",
                            t.as_ref().map(tn).unwrap_or("?".into())
                        ),
                        "bind a scalar first, or pass whole [i64], [u8], [u16] or [bool] arrays",
                    ));
                }
            }
        }
        Ok(())
    }

    fn par_overlap(calls: &[Expr]) -> Res<()> {
        // Vectors preserve Python dict insertion order and the first operand at each binding.
        let sets: Vec<_> = calls
            .iter()
            .map(|e| {
                let mut w: Vec<(&str, &Expr)> = Vec::new();
                let mut r: Vec<(&str, &Expr)> = Vec::new();
                if let Expr::Call(c) = e {
                    for a in &c.args {
                        match a {
                            Expr::InoutArg(x) => {
                                if let Expr::Var(v) = x.expr.as_ref() {
                                    if !w.iter().any(|(n, _)| *n == v.name) {
                                        w.push((&v.name, a));
                                    }
                                }
                            }
                            Expr::Var(v) if !r.iter().any(|(n, _)| *n == v.name) => {
                                r.push((&v.name, a));
                            }
                            _ => {}
                        }
                    }
                }
                (w, r)
            })
            .collect();
        for j in 1..sets.len() {
            for i in 0..j {
                for (name, node) in &sets[j].0 {
                    for (set, theirs) in [(&sets[i].0, "also writes"), (&sets[i].1, "reads")] {
                        if set.iter().any(|(n, _)| n == name) {
                            return Err(Self::par_alias(node, name, j, i, "writes", theirs));
                        }
                    }
                }
                for (name, node) in &sets[j].1 {
                    if sets[i].0.iter().any(|(n, _)| n == name) {
                        return Err(Self::par_alias(node, name, j, i, "reads", "writes"));
                    }
                }
            }
        }
        Ok(())
    }

    fn par_alias(
        node: &Expr,
        name: &str,
        j: usize,
        i: usize,
        mine: &str,
        theirs: &str,
    ) -> PruvError {
        terr(
            node.line(),
            node.col(),
            "parallel_alias",
            format!(
                "branch {} {} `{}`, which branch {} {}",
                j + 1,
                mine,
                name,
                i + 1,
                theirs
            ),
            "use separate bindings for the two branches, or call the helpers one after another",
        )
    }

    pub(super) fn check_par_eligibility(&self, functions: &[Function]) -> Res<()> {
        if self.par_groups.is_empty() {
            return Ok(());
        }
        let infos: HashMap<_, _> = functions
            .iter()
            .map(|f| (f.name.clone(), par_info(f, &self.funcs)))
            .collect();
        for (is_for, calls) in &self.par_groups {
            for e in calls {
                if let Expr::Call(c) = e {
                    // At each branch, effect witnesses take precedence over foreign and nesting witnesses.
                    for kind in 0..3 {
                        if *is_for && kind == 1 {
                            continue;
                        }
                        if let Some(path) = par_witness(&c.name, kind, &infos, *is_for) {
                            let last = path.last().unwrap();
                            let info = &infos[last];
                            let (stage, code, msg, fix) = match kind {
                                0 => {
                                    let eff = info.forbidden_effect(*is_for).unwrap();
                                    ("effect", "parallel_effect",
                                        format!("par branch {} reaches {}, which declares the `{}` effect ({})",
                                            c.name, last, eff, path.join(" -> ")),
                                        format!("move the {} work outside the par group", if eff == "io" { "I/O" } else if eff == "fs" { "file" } else if eff == "async" { "async" } else if eff == "net" { "network" } else { "process" }))
                                }
                                1 => {
                                    let leaf = info.foreign.as_ref().unwrap();
                                    let mut chain = path.clone();
                                    if leaf != last { chain.push(leaf.clone()); }
                                    ("type", "parallel_foreign",
                                        format!("par branch {} reaches the trusted rust fn or catalog operation {} ({})",
                                            c.name, leaf, chain.join(" -> ")),
                                        "use Pruv computation below the par group, and keep foreign calls outside it".into())
                                }
                                _ => ("type", "parallel_nested",
                                    format!("par branch {} reaches {}, which contains a par group ({})",
                                        c.name, last, path.join(" -> ")),
                                    "keep only the outer par group; call the inner helpers one after another".into()),
                            };
                            return Err(PruvError::new(stage, c.line, c.col, code, msg, fix));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Executable calls only: contracts do not contribute to branch eligibility.
struct ParInfo {
    effects: Vec<String>,
    foreign: Option<String>,
    par: bool,
    callees: Vec<String>,
}

impl ParInfo {
    fn forbidden_effect(&self, is_for: bool) -> Option<&str> {
        self.effects
            .iter()
            .map(String::as_str)
            .find(|e| !is_for || !matches!(*e, "fs" | "proc"))
    }
}

fn par_info(f: &Function, funcs: &HashMap<String, Rc<FuncInfo>>) -> ParInfo {
    let mut info = ParInfo {
        effects: ["io", "fs", "proc", "net", "async"]
            .iter()
            .filter(|e| f.effects.iter().any(|x| x == **e))
            .map(|e| e.to_string())
            .collect(),
        foreign: f.trusted().then(|| f.name.clone()),
        par: false,
        callees: Vec::new(),
    };
    fn ex(e: &Expr, info: &mut ParInfo, funcs: &HashMap<String, Rc<FuncInfo>>) {
        if let Expr::Call(c) = e {
            if funcs.contains_key(&c.name) {
                if !info.callees.contains(&c.name) {
                    info.callees.push(c.name.clone());
                }
            } else if is_catalog(&c.name) && info.foreign.is_none() {
                info.foreign = Some(c.name.clone());
            }
        }
        for k in crate::refine::kids(e) {
            ex(k, info, funcs);
        }
    }
    fn walk(stmts: &[Stmt], info: &mut ParInfo, funcs: &HashMap<String, Rc<FuncInfo>>) {
        for st in stmts {
            match st {
                Stmt::Let(x) if x.ghost => {} // R-6-5: erased, never runs
                Stmt::Let(x) => ex(&x.value, info, funcs),
                Stmt::Assign(x) => ex(&x.value, info, funcs),
                Stmt::FieldAssign(x) => ex(&x.value, info, funcs),
                Stmt::IndexAssign(x) => {
                    ex(&x.index, info, funcs);
                    ex(&x.value, info, funcs);
                }
                Stmt::If(x) => {
                    ex(&x.cond, info, funcs);
                    walk(&x.then, info, funcs);
                    walk(&x.els, info, funcs);
                }
                Stmt::While(x) => {
                    ex(&x.cond, info, funcs);
                    walk(&x.body, info, funcs);
                }
                Stmt::ForMap(x) => {
                    ex(&x.place, info, funcs);
                    walk(&x.body, info, funcs);
                }
                Stmt::Break(_) | Stmt::Continue(_) => {}
                Stmt::Return(x) => {
                    if let Some(v) = &x.value {
                        ex(v, info, funcs);
                    }
                }
                Stmt::ExprStmt(x) => ex(&x.expr, info, funcs),
                Stmt::ParFor(x) => {
                    info.par = true;
                    for c in x.exprs() {
                        ex(c, info, funcs);
                    }
                }
                Stmt::Par(x) => {
                    info.par = true;
                    for c in &x.calls {
                        ex(c, info, funcs);
                    }
                }
                Stmt::Match(x) => {
                    ex(&x.scrutinee, info, funcs);
                    for a in &x.arms {
                        walk(&a.body, info, funcs);
                    }
                }
                Stmt::Assert(_) => {}
            }
        }
    }
    walk(&f.body, &mut info, funcs);
    info
}

/// Source-order DFS, including the starting function, with cycles visited only once.
fn par_witness(
    start: &str,
    kind: usize,
    infos: &HashMap<String, ParInfo>,
    is_for: bool,
) -> Option<Vec<String>> {
    let mut seen = HashSet::new();
    let mut stack = vec![(start.to_string(), vec![start.to_string()])];
    while let Some((n, path)) = stack.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        let info = &infos[&n];
        let found = match kind {
            0 => info.forbidden_effect(is_for).is_some(),
            1 => info.foreign.is_some(),
            _ => info.par,
        };
        if found {
            return Some(path);
        }
        for c in info.callees.iter().rev() {
            if !seen.contains(c) {
                let mut p = path.clone();
                p.push(c.clone());
                stack.push((c.clone(), p));
            }
        }
    }
    None
}
