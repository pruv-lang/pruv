use super::*;

/// The zeroed array that receives old elements for the joining thread to drop.
struct Park {
    field: usize,
    elem: String,
    lt: String,
    data: String,
    bytes: String,
    align: String,
}

/// The destination of `par for`: a scalar array view, or the address of a `Vec` of owned values.
enum Dst {
    Scalar(V),
    Owned {
        ptr: String,
        elem: String,
        len: String,
    },
}

impl<'a> FnGen<'a> {
    pub(super) fn parallel_for(&mut self, p: &ParFor) -> R<()> {
        self.begin_temps();
        let count = self.ev(&p.end, false)?.a;
        let workers = self.ev(&p.workers, false)?.a;
        let (limit, weights, weight_len) = if let Some((b, weights)) = &p.budget {
            let b = self.ev(b, false)?;
            let ws = self.ev(weights, false)?;
            (b.a, ws.a, Some(ws.b))
        } else {
            ("1".into(), "null".into(), None)
        };
        let id = self.m.par_types.len();
        let ctx_ty = format!("%pruv_for_ctx_{id}");
        let local_ty = format!("%pruv_for_local_{id}");
        let prefix = format!("@pruv_for_{id}");
        let rt = self.f.ret.clone();
        let fallible = p.try_pos.is_some();
        let result_ty = if fallible { lty(&rt) } else { "i8".into() };
        let mut fields = vec![result_ty.clone()];
        let mut captures = Vec::new();
        let mut names = HashSet::new();
        for e in p.scratch.iter().map(|s| &s.init).chain([&p.call]) {
            let Expr::Call(c) = e else {
                return Err("expected worker call".into());
            };
            for arg in &c.args {
                if let Expr::Var(v) = arg {
                    if v.name == p.binder || !names.insert(v.name.clone()) {
                        continue;
                    }
                    let ty = need_ty(&v.ty)?;
                    if let Some(TypeDecl::Struct(s)) = self.tt.decl(ty) {
                        if let Some(path) = &s.host {
                            self.m.par_sync.insert(path.clone());
                        }
                    }
                    let value = self.ev(arg, false)?;
                    let raw = self.pack(&value, ty, false)?;
                    fields.push(lty(ty));
                    captures.push((&v.name, ty, raw, value.layout));
                }
            }
        }
        let dst = p
            .slot_name()
            .map(|name| self.par_for_dst(name, &mut fields))
            .transpose()?;
        let dst_len = dst.as_ref().map(|d| match d {
            Dst::Scalar(a) => a.b.clone(),
            Dst::Owned { len, .. } => len.clone(),
        });
        for (message, len) in crate::parallel_shim::length_checks(weight_len, dst_len) {
            let fits = self.op(format!("icmp ule i64 {count}, {len}"))?;
            self.guard(
                &fits,
                Fail::Panic1("pruv_panic_undefined", message.into()),
                false,
            )?;
        }
        let dst_field = fields.len().wrapping_sub(1);
        let park = self.par_for_park(dst.as_ref(), &count, &mut fields)?;
        let ty = need_ty(expr_ty(&p.call))?;
        let element = if !fallible {
            ty
        } else if ty == "result" {
            "i64"
        } else {
            g_arg(ty)
        };
        let error = if fallible && rt != "result" {
            g_error(&rt)
        } else {
            "i64"
        };
        for ty in [element, error] {
            if let Some(TypeDecl::Struct(s)) = self.tt.decl(ty) {
                if let Some(path) = &s.host {
                    self.m.par_send.insert(path.clone());
                }
            }
        }
        let mut locals = vec![result_ty.clone()];
        locals.extend(p.scratch.iter().map(|s| lty(&s.ty)));
        self.m.par_types.push(format!(
            "{ctx_ty} = type {{ {} }}\n{local_ty} = type {{ {} }}",
            fields.join(", "),
            locals.join(", ")
        ));
        let ctx = self.tmp();
        self.allocas.push(format!("{ctx} = alloca {ctx_ty}"));
        for (i, (_, ty, raw, _)) in captures.iter().enumerate() {
            let ptr = g9_gep(self, &ctx_ty, &ctx, i + 1)?;
            self.ins(format!("store {} {raw}, ptr {ptr}", lty(ty)))?;
        }
        if let Some(dst) = &dst {
            let (ty, raw) = match dst {
                Dst::Scalar(a) => (ARR, self.agg(a)?),
                Dst::Owned { ptr, .. } => ("ptr", ptr.clone()),
            };
            let ptr = g9_gep(self, &ctx_ty, &ctx, dst_field)?;
            self.ins(format!("store {ty} {raw}, ptr {ptr}"))?;
        }
        if let Some(park) = &park {
            let ptr = g9_gep(self, &ctx_ty, &ctx, park.field)?;
            self.ins(format!("store ptr {}, ptr {ptr}", park.data))?;
        }
        for (step, ret, extra) in [
            ("init", "void", ""),
            ("item", "i8", ", i64 %index"),
            ("take_err", "void", ", i8 %action"),
            ("fini", "void", ""),
        ] {
            let mut g = FnGen::new(self.m, self.tt, self.funcs, self.f, self.verified);
            g.place("start");
            g.push_scope();
            g.begin_temps();
            if step == "init" || step == "item" {
                for (i, (name, ty, _, layout)) in captures.iter().enumerate() {
                    let ptr = g9_gep(&mut g, &ctx_ty, "%ctx", i + 1)?;
                    let raw = g.op(format!("load {}, ptr {ptr}", lty(ty)))?;
                    let mut v = g.unpack(&raw, ty, false)?;
                    v.layout = *layout;
                    if v.k == Kind::Agg {
                        v.p = Some(ptr);
                    }
                    g.scopes
                        .last_mut()
                        .unwrap()
                        .names
                        .insert((*name).clone(), Bind::Ssa(v));
                }
            }
            if step != "take_err" {
                for (i, s) in p.scratch.iter().enumerate() {
                    let ptr = g9_gep(&mut g, &local_ty, "%local", i + 1)?;
                    let slot = match vkind(&s.ty) {
                        Kind::Arr => g.array_slot(ptr, &s.ty)?,
                        Kind::Opt => {
                            let payload = g9_gep(&mut g, OPT, &ptr, 1)?;
                            V::with_b(Kind::Opt, ptr, payload)
                        }
                        kind => V {
                            ty: Some(s.ty.clone()),
                            ..V::new(kind, ptr)
                        },
                    };
                    if step == "init" {
                        let value = g.ev(&s.init, true)?;
                        g.store(&slot, &value)?;
                    }
                    if step == "fini" && g.owned_field(&s.ty) {
                        g.scopes.last_mut().unwrap().arrays.push(slot.clone());
                    }
                    g.scopes
                        .last_mut()
                        .unwrap()
                        .names
                        .insert(s.name.clone(), Bind::Slot(slot));
                }
            }
            if step == "item" {
                let index = V::new(Kind::I64, "%index");
                g.scopes
                    .last_mut()
                    .unwrap()
                    .names
                    .insert(p.binder.clone(), Bind::Ssa(index.clone()));
                let mut value = g.ev(&p.call, true)?;
                g.end_temps()?;
                g.begin_temps();
                if fallible {
                    let ty = need_ty(expr_ty(&p.call))?;
                    let ok = if ty == "result" {
                        value.a.clone()
                    } else {
                        g.unpack_sum_tag(ty, false, &value.a)?
                    };
                    g.condbr(&ok, "ok", "error")?;
                    g.place("error");
                    let error = if ty == "result" {
                        V::new(Kind::I64, value.b.clone())
                    } else {
                        g.get(&value, ty, 2, g_error(ty), false)?
                    };
                    let raw = if rt == "result" {
                        g.agg(&V::with_b(Kind::Opt, "false", error.a))?
                    } else {
                        g.put("zeroinitializer", &rt, 2, &error, g_error(&rt), false)?
                    };
                    g.ins(format!("store {result_ty} {raw}, ptr %local"))?;
                    g.term("ret i8 0".into())?;
                    g.place("ok");
                    if dst.is_some() {
                        value = if ty == "result" {
                            V::new(Kind::I64, value.b)
                        } else {
                            g.get(&value, ty, 1, g_arg(ty), false)?
                        };
                    }
                }
                if let Some(dst) = &dst {
                    let ptr = g9_gep(&mut g, &ctx_ty, "%ctx", dst_field)?;
                    let park = park.as_ref().map(|park| (ctx_ty.as_str(), park.field));
                    g.par_for_store(dst, &ptr, park, &index, value)?;
                }
            } else if step == "take_err" && fallible {
                let keep = g.op("icmp ne i8 %action, 0".into())?;
                g.condbr(&keep, "keep", "discard")?;
                g.place("discard");
                if g.is_ext(&rt) {
                    g.drop_agg_slot(&rt, "%local")?;
                }
                g.term("ret void".into())?;
                g.place("keep");
                if g.is_ext(&rt) {
                    let replace = g.op("icmp eq i8 %action, 2".into())?;
                    g.condbr(&replace, "release", "save")?;
                    g.place("release");
                    g.drop_agg_slot(&rt, "%ctx")?;
                    g.br("save")?;
                    g.place("save");
                }
                let raw = g.op(format!("load {result_ty}, ptr %local"))?;
                g.ins(format!("store {result_ty} {raw}, ptr %ctx"))?;
            }
            g.end_temps()?;
            g.pop_scope()?;
            g.term(
                (if step == "item" {
                    "ret i8 1"
                } else {
                    "ret void"
                })
                .into(),
            )?;
            let text = g.render(&format!(
                "define private {ret} {prefix}_{step}(ptr %ctx, ptr %local{extra})"
            ));
            self.m.par_trampolines.push(text);
        }
        self.m.par_trampolines.push(format!("{prefix}_cbs = private constant [4 x ptr] [ptr {prefix}_init, ptr {prefix}_item, ptr {prefix}_take_err, ptr {prefix}_fini]\n"));
        let size = self.op(format!(
            "ptrtoint ptr getelementptr ({local_ty}, ptr null, i32 1) to i64"
        ))?;
        let rounded = self.op(format!("add i64 {size}, 7"))?;
        let words = self.op(format!("lshr i64 {rounded}, 3"))?;
        let status = self.op(format!("call i8 @pruv_g7_v2_for(ptr {prefix}_cbs, ptr {ctx}, i64 {count}, i64 {workers}, i64 {words}, ptr {weights}, i64 {limit})"))?;
        self.end_temps()?;
        if let Some(park) = park {
            self.par_for_drop_park(&park, &count)?;
        }
        if fallible {
            let ok = self.op(format!("icmp ne i8 {status}, 0"))?;
            let success = self.label("joined");
            let error = self.label("failed");
            self.condbr(&ok, &success, &error)?;
            self.place(&error);
            let raw = self.op(format!("load {result_ty}, ptr {ctx}"))?;
            let v = self.unpack(&raw, &rt, false)?;
            self.release_return_scopes()?;
            self.emit_ret(&v)?;
            self.place(&success);
        }
        Ok(())
    }

    /// The destination of `par for`; also adds its context field to `fields`.
    fn par_for_dst(&mut self, name: &str, fields: &mut Vec<String>) -> R<Dst> {
        let bind = self.lookup(name)?;
        // A Vec of owned values: items reach the header through its address.
        let owned = match &bind {
            Bind::Slot(sl) => sl
                .ty
                .as_deref()
                .and_then(native_vec_elem)
                .map(|elem| (sl.a.clone(), elem.to_string())),
            Bind::Ssa(_) => None,
        };
        Ok(match owned {
            Some((ptr, elem)) => {
                let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
                let len = NativeVec::unpack(self, &header, false)?.len;
                fields.push("ptr".into());
                Dst::Owned { ptr, elem, len }
            }
            None => {
                let a = match bind {
                    Bind::Slot(sl) => self.load(&sl)?,
                    Bind::Ssa(v) => v,
                };
                fields.push(ARR.into());
                Dst::Scalar(a)
            }
        })
    }

    /// Buffers handed over by the host are recorded per thread (R-6p-11), and a `par for`
    /// worker does not see this thread's records. In a module that tracks them, workers park the
    /// old elements in a zeroed array and this thread drops them after the join.
    fn par_for_park(
        &mut self,
        dst: Option<&Dst>,
        count: &str,
        fields: &mut Vec<String>,
    ) -> R<Option<Park>> {
        let Some(Dst::Owned { elem, .. }) = dst else {
            return Ok(None);
        };
        if !self.m.track_handoffs || !self.is_ext(elem) {
            return Ok(None);
        }
        let lt = lty(elem);
        let (size, align) = g9_node_layout(self, &lt)?;
        let none = self.op(format!("icmp eq i64 {count}, 0"))?;
        let slots = self.op(format!("select i1 {none}, i64 1, i64 {count}"))?;
        let bytes = self.op(format!("mul i64 {slots}, {size}"))?;
        let data = self.op(format!(
            "call ptr @pruv_node_realloc_v1(ptr null, i64 0, i64 {bytes}, i64 {align})"
        ))?;
        self.ins(format!(
            "call void @llvm.memset.p0.i64(ptr {data}, i8 0, i64 {bytes}, i1 false)"
        ))?;
        fields.push("ptr".into());
        Ok(Some(Park {
            field: fields.len() - 1,
            elem: elem.clone(),
            lt,
            data,
            bytes,
            align: align.to_string(),
        }))
    }

    /// In the item callback: store `value` at `index` of the destination whose context
    /// field is at `ptr`. `park` is the context type and field of the park array, if any.
    fn par_for_store(
        &mut self,
        dst: &Dst,
        ptr: &str,
        park: Option<(&str, usize)>,
        index: &V,
        value: V,
    ) -> R<()> {
        match dst {
            Dst::Scalar(dst) => {
                let sl = self.array_slot(ptr.to_string(), "array")?;
                let mut a = self.load(&sl)?;
                a.ty = dst.ty.clone();
                a.layout = dst.layout;
                self.store_index_value(&a, index, &value)
            }
            Dst::Owned { elem, .. } => {
                let header = self.op(format!("load ptr, ptr {ptr}"))?;
                let parked = match park {
                    Some((ctx_ty, field)) => {
                        let p = g9_gep(self, ctx_ty, "%ctx", field)?;
                        Some(self.op(format!("load ptr, ptr {p}"))?)
                    }
                    None => None,
                };
                self.vec_slot_replace(&header, elem, &index.a, value, parked.as_deref())
            }
        }
    }

    /// Drop the parked old elements on the joining thread and free the park array.
    fn par_for_drop_park(&mut self, park: &Park, count: &str) -> R<()> {
        g9_vec_each(self, count, &mut |g, i| {
            let cell = g.op(format!(
                "getelementptr inbounds {}, ptr {}, i64 {i}",
                park.lt, park.data
            ))?;
            g.drop_agg_slot(&park.elem, &cell)
        })?;
        self.ins(format!(
            "call void @pruv_node_free_v1(ptr {}, i64 {}, i64 {})",
            park.data, park.bytes, park.align
        ))
    }

    pub(super) fn parallel(&mut self, st: &Par) -> R<()> {
        // Entry storage can be reused after the synchronous bridge joins.
        let jobs = self.tmp();
        let jt = format!("[{} x %pruv_g7_job]", st.calls.len());
        self.allocas.push(format!("{} = alloca {}", jobs, jt));
        // Each branch thread gets this thread's handoff records (owned_handoff.ll).
        let handoffs = self
            .m
            .track_handoffs
            .then(|| self.op("call ptr @pruv_handoff_head()".into()));
        let handoffs = handoffs.transpose()?;
        for (i, call) in st.calls.iter().enumerate() {
            let Expr::Call(call) = call else {
                return Err("invalid par call".into());
            };
            let f = self.funcs[&call.name];
            let mut fields = Vec::new();
            let mut cost_args = Vec::new();
            for (j, x) in call.args.iter().enumerate() {
                let x = if let Expr::InoutArg(x) = x {
                    if inout_slot_param(
                        &f.params[j],
                        self.m.resize_params.contains(&(f.name.clone(), j)),
                    ) {
                        let ptr = self.inout_place_ptr(&x.expr)?;
                        if self.cost {
                            cost_args.push(format!("ptr {ptr}"));
                        }
                        fields.push(("ptr", ptr));
                        continue;
                    }
                    &*x.expr
                } else {
                    x
                };
                let v = self.ev(x, false)?;
                if self.cost {
                    if v.k == Kind::Arr {
                        cost_args.extend([format!("ptr {}", v.a), format!("i64 {}", v.b)]);
                    } else {
                        cost_args.push(format!("{} {}", v.k.name(), v.a));
                    }
                }
                if v.k == Kind::Arr {
                    fields.push(("ptr", v.a));
                    fields.push(("i64", v.b));
                } else if v.k == Kind::I1 {
                    fields.push(("i8", self.op(format!("zext i1 {} to i8", v.a))?));
                } else {
                    fields.push((v.k.name(), v.a));
                }
            }
            if self.cost {
                self.cost_call(&call.name, &cost_args)?;
            }
            let params = fields.len();
            fields.extend(handoffs.iter().map(|h| ("ptr", h.clone())));
            let n = self.m.par_types.len();
            let ct = format!("%pruv_g7_ctx_{}", n);
            let cb = format!("@pruv_g7_cb_{}", n);
            self.m.par_types.push(format!(
                "{} = type {{ {} }}",
                ct,
                fields
                    .iter()
                    .map(|(t, _)| *t)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            let ctx = self.tmp();
            self.allocas.push(format!("{} = alloca {}", ctx, ct));
            let mut tr = vec![
                format!("define private void {}(ptr %ctx) {{", cb),
                "entry:".into(),
            ];
            let mut args = Vec::new();
            for (j, (ty, value)) in fields.iter().enumerate() {
                let ptr = self.op(format!(
                    "getelementptr inbounds {}, ptr {}, i32 0, i32 {}",
                    ct, ctx, j
                ))?;
                self.ins(format!("store {} {}, ptr {}", ty, value, ptr))?;
                tr.push(format!(
                    "  %p{} = getelementptr inbounds {}, ptr %ctx, i32 0, i32 {}",
                    j, ct, j
                ));
                tr.push(format!("  %v{} = load {}, ptr %p{}", j, ty, j));
                if j == params {
                    tr.push(format!("  store ptr %v{j}, ptr @pruv_handoffs_outer"));
                } else if *ty == "i8" {
                    tr.push(format!("  %b{} = icmp ne i8 %v{}, 0", j, j));
                    args.push(format!("i1 %b{}", j));
                } else {
                    args.push(format!("{} %v{}", ty, j));
                }
            }
            let target = if !self.verified && !f.requires.is_empty() {
                "par_chk"
            } else {
                "body"
            };
            tr.push(format!(
                "  call void @{}__pruv_{}({})",
                mangle(&f.name),
                target,
                args.join(", ")
            ));
            tr.push("  ret void".into());
            tr.push("}".into());
            self.m.par_trampolines.push(tr.join("\n") + "\n");
            for (j, value) in [&cb, &ctx].iter().enumerate() {
                let ptr = self.op(format!(
                    "getelementptr inbounds {}, ptr {}, i32 0, i64 {}, i32 {}",
                    jt, jobs, i, j
                ))?;
                self.ins(format!("store ptr {}, ptr {}", value, ptr))?;
            }
        }
        self.ins(format!(
            "call void @pruv_g7_v1_run(ptr {}, i64 {})",
            jobs,
            st.calls.len()
        ))
    }
}
