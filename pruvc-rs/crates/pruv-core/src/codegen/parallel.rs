use super::{expr_ty, is_array_name, rty, Call, Expr, Gen, Par, ParFor, R};

impl Gen<'_> {
    fn parallel_callee(&self, call: &Call) -> String {
        let mut n = if self.explicit {
            self.callee(&call.name)
        } else {
            call.name.clone()
        };
        if !self.explicit && self.body_named.contains(&call.name) {
            if self.verified {
                n.push_str("__pruv_body");
            } else if self.has_req.contains(&call.name)
                && self.trust
                && !call.args.iter().any(|x| matches!(x, Expr::InoutArg(_)))
            {
                n.push_str("__pruv_par_chk");
            }
        }
        n
    }

    fn parallel_call(&mut self, expr: &Expr) -> R<String> {
        let Expr::Call(call) = expr else {
            return Err("expected parallel call".into());
        };
        let callee = self.fmap.get(&call.name).copied();
        let args = self.user_call_args(&call.name, &call.args, callee)?;
        let mut name = self.parallel_callee(call);
        if self.vars.contains_key(&name) || self.bound.contains(&name) {
            name.insert_str(0, "self::");
        }
        Ok(format!("{name}({})", args.join(", ")))
    }

    pub(super) fn parallel_for(&mut self, p: &ParFor, ind: usize) -> R<()> {
        let n = self.e(&p.end)?;
        let workers = self.e(&p.workers)?;
        let (budget, weights) = match &p.budget {
            Some((b, ws)) => (self.e(b)?, format!("Some({})", self.arr_ref(ws)?)),
            None => ("1i64".to_string(), "None".to_string()),
        };
        self.emit(ind, "{");
        let d = ind + 1;
        self.emit(d, crate::parallel_shim::FOR_RUNTIME);
        self.emit(d, &format!("let pruv_count: i64 = {n};"));
        self.emit(d, &format!("let pruv_workers: i64 = {workers};"));
        self.emit(d, &format!("let pruv_budget: i64 = {budget};"));
        let weight_len = p
            .budget
            .as_ref()
            .map(|(_, ws)| self.arr_ref(ws).map(|v| format!("({v}).len()")))
            .transpose()?;
        for (message, len) in crate::parallel_shim::length_checks(
            weight_len,
            p.slot_name().map(|dst| format!("{dst}.len()")),
        ) {
            self.emit(
                d,
                &format!("assert!((pruv_count as u64) <= {len} as u64, \"{message}\");"),
            );
        }
        let output = p
            .slot_name()
            .map_or_else(|| "None".to_string(), |dst| format!("Some(&mut {dst}[..])"));
        self.emit(d, &format!("pruv_g7_for::run(pruv_count, pruv_workers, {weights}, pruv_budget, {output}, |pruv_queue| {{"));
        for scratch in &p.scratch {
            let init = self.parallel_call(&scratch.init)?;
            self.emit(d + 1, &format!("let mut {} = {init};", scratch.name));
            self.vars.insert(scratch.name.clone(), scratch.ty.clone());
        }
        self.vars.insert(p.binder.clone(), "i64".into());
        let mut item = self.parallel_call(&p.call)?;
        self.vars.remove(&p.binder);
        for scratch in &p.scratch {
            self.vars.remove(&scratch.name);
        }
        if p.try_pos.is_none() {
            item = format!("::std::result::Result::<_, ()>::Ok({item})");
        }
        let cast = self.store_cast(p);
        if !cast.is_empty() {
            item = format!("({item}).map(|value| value{cast})");
        }
        self.emit(d + 1, &format!("pruv_queue.items(|{}| {item})", p.binder));
        let finish = if p.try_pos.is_some() {
            "?"
        } else {
            ".unwrap()"
        };
        self.emit(d, &format!("}}){finish};"));
        self.emit(ind, "}");
        Ok(())
    }

    pub(super) fn parallel(&mut self, st: &Par, ind: usize) -> R<()> {
        self.emit(ind, "{");
        let hook = matches!(self.par_hook.as_str(), "spawn" | "panic" | "overlap");
        if hook {
            self.emit(ind + 1, "let pruv_gate = &(::std::sync::Mutex::new((false, 0usize, 0usize)), ::std::sync::Condvar::new());");
        }
        let ind = ind + 1;
        self.emit(ind, "::std::thread::scope(|pruv_scope| {");
        let d = ind + 1;
        let mut prepared = Vec::new();
        for (i, expr) in st.calls.iter().enumerate() {
            let call = match expr {
                Expr::Call(c) => c,
                _ => return Err("codegen: par branch is not a call".into()),
            };
            let mut args = Vec::new();
            for (j, x) in call.args.iter().enumerate() {
                let n = format!("pruv_arg_{}_{}", i, j);
                let (ty, val) = if let Expr::InoutArg(ia) = x {
                    let name = match ia.expr.as_ref() {
                        Expr::Var(v) => &v.name,
                        _ => return Err("codegen: inout operand is not a variable".into()),
                    };
                    let actual = &self.vars[name];
                    let array = is_array_name(actual);
                    let resize = array && self.resize_params.contains(&(call.name.clone(), j));
                    let rust_ty = rty(actual, array && !resize);
                    let pointee = if array && !resize {
                        &rust_ty[1..]
                    } else {
                        &rust_ty
                    };
                    let value = if array {
                        self.array_mut_arg(name, resize)
                    } else {
                        self.mut_ref(name)
                    };
                    (format!("&mut {}", pointee), value)
                } else {
                    let ty = expr_ty(x)
                        .as_deref()
                        .ok_or("codegen: par argument has no type")?;
                    if is_array_name(ty) {
                        (self.rt_width(ty, true, self.layout(x)), self.arr_ref(x)?)
                    } else {
                        (rty(ty, false), self.e(x)?)
                    }
                };
                self.emit(d, &format!("let {}: {} = {};", n, ty, val));
                args.push(n);
            }
            let n = self.parallel_callee(call);
            if self.cost {
                self.emit(d, &self.cost_call(&call.name, &args));
            }
            prepared.push(format!("{}({});", n, args.join(", ")));
        }
        self.emit(d, "let mut pruv_handles = ::std::vec::Vec::new();");
        self.emit(d, "let mut pruv_spawn_failed = false;");
        for (i, call) in prepared.iter().enumerate() {
            self.emit(d, "if !pruv_spawn_failed {");
            if self.par_hook == "spawn" && i == 1 {
                self.emit(d + 1, "pruv_spawn_failed = true;");
            } else {
                self.emit(
                    d + 1,
                    "match ::std::thread::Builder::new().spawn_scoped(pruv_scope, move || {",
                );
                if hook {
                    self.emit(d + 2, "let mut gate = pruv_gate.0.lock().unwrap();");
                    self.emit(d + 2, "gate.1 += 1; pruv_gate.1.notify_all();");
                    self.emit(d + 2, "while !gate.0 || gate.1 < gate.2 { gate = pruv_gate.1.wait(gate).unwrap(); }");
                    self.emit(d + 2, "::std::mem::drop(gate);");
                    if self.par_hook == "panic" && i == 0 {
                        self.emit(d + 2, "panic!(\"pruv test worker panic\");");
                    }
                }
                self.emit(d + 2, call);
                self.emit(d + 1, "}) {");
                self.emit(
                    d + 2,
                    "::std::result::Result::Ok(h) => pruv_handles.push(h),",
                );
                self.emit(
                    d + 2,
                    "::std::result::Result::Err(_) => pruv_spawn_failed = true,",
                );
                self.emit(d + 1, "}");
            }
            self.emit(d, "}");
        }
        if hook {
            self.emit(d, "{ let mut gate = pruv_gate.0.lock().unwrap(); gate.0 = true; gate.2 = pruv_handles.len(); pruv_gate.1.notify_all(); }");
        }
        self.emit(d, "let mut pruv_panicked = false;");
        self.emit(d, "for h in pruv_handles {");
        self.emit(d + 1, "if h.join().is_err() { pruv_panicked = true; }");
        if hook {
            self.emit(d + 1, "eprintln!(\"pruv test joined\");");
        }
        self.emit(d, "}");
        self.emit(d, "if pruv_spawn_failed { eprintln!(\"pruv: parallel spawn failed\"); ::std::process::exit(101); }");
        self.emit(d, "if pruv_panicked { ::std::process::exit(101); }");
        self.emit(ind, "});");
        self.emit(ind - 1, "}");
        Ok(())
    }
}

/// generated text reads the `pruv_budget` variable (a whole identifier, so a function name such
/// as `has_pruv_budget` in a message does not count)
pub(super) fn uses_budget(s: &str) -> bool {
    let b = s.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    s.match_indices("pruv_budget")
        .any(|(i, m)| (i == 0 || !word(b[i - 1])) && b.get(i + m.len()).map_or(true, |&c| !word(c)))
}
