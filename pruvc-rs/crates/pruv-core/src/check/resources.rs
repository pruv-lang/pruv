use super::*;

impl Checker {
    pub(super) fn resource(&self, t: &GType) -> bool {
        t.contains_resource(&self.resources)
    }

    // Conservatively charge ownership even on paths which later transfer the value.
    pub(super) fn use_drop_effects(&mut self, ty: &GType) {
        if self.resource(ty) {
            for name in dependencies(ty) {
                if let Some(effects) = self.drop_effects.get(&name) {
                    self.used_effects.extend(effects.iter().cloned());
                }
            }
        }
    }

    pub(super) fn check_resource_position(&self, line: i64, col: i64, t: &GType) -> Res<()> {
        if self.handles.is_empty() || t.args.is_empty() {
            return Ok(());
        }
        if self.resource(t) && t.contains_resource(&self.scoped_handles) {
            return Err(terr(
                line,
                col,
                "borrow_escape",
                "a scoped handle cannot be stored in an aggregate",
                "",
            ));
        }
        let direct = |a: &GType| self.is_plain_nominal(a) && self.resources.contains(&a.name);
        let allowed = match (t.name.as_str(), t.args.as_slice()) {
            ("option", [a]) => direct(a),
            ("vec", [a]) => {
                direct(a) && !self.handle(a)
                    || matches!((a.name.as_str(), a.args.as_slice()), ("option", [p]) if direct(p))
            }
            ("hashmap", [k, v, ..]) => (*k == i64t() || k.is_owned_text()) && direct(v),
            _ => false,
        };
        if allowed {
            Ok(())
        } else {
            self.reject_handle_args(line, col, &t.args)
        }
    }

    pub(super) fn compute_resources(
        &mut self,
        types: &[TypeDecl],
    ) -> impl Fn(&mut HashSet<String>) {
        // reverse dependency edges built once: mentioned name -> declaration names mentioning it
        let mut rev: HashMap<String, Vec<String>> = HashMap::new();
        for d in types {
            let mut mentioned: HashSet<String> = HashSet::new();
            for (_, fd) in decl_fields(d) {
                mentioned.extend(dependencies(&GType::from_key(&fd.ty)));
            }
            for n in mentioned {
                rev.entry(n).or_default().push(d.name().to_string());
            }
        }
        let propagate = move |marked: &mut HashSet<String>| {
            let mut queue: Vec<String> = marked.iter().cloned().collect();
            while let Some(n) = queue.pop() {
                if let Some(ms) = rev.get(&n) {
                    for m in ms {
                        if marked.insert(m.clone()) {
                            queue.push(m.clone());
                        }
                    }
                }
            }
        };
        // Classify resource records before field validation, including forward references.
        for d in types {
            if let TypeDecl::Struct(h) = d {
                if let Some(effects) = &h.drop_effects {
                    let mut owners = HashSet::from([h.name.clone()]);
                    propagate(&mut owners);
                    for owner in owners {
                        self.drop_effects
                            .entry(owner.clone())
                            .or_default()
                            .extend(effects.iter().cloned());
                        self.resources.insert(owner);
                    }
                }
            }
        }
        propagate
    }

    pub(super) fn mutable_option_type(
        &mut self,
        e: &mut Expr,
        scope: &Scope,
    ) -> Result<GType, Box<PruvError>> {
        let (line, col) = (e.line(), e.col());
        let (root, path) = field_place(option_receiver(e));
        let Expr::Var(v) = root else {
            return Err(Self::bad_place(line, col, "expected a mutable option place").into());
        };
        let entry = self.lookup(line, col, &v.name, scope, &path)?;
        if !(matches!(entry.kind, "inout" | "map_inout") || entry.kind == "local" && entry.mutable)
        {
            return Err(terr(
                line,
                col,
                "immutable",
                format!("{} is read-only", v.name),
                "",
            )
            .into());
        }
        self.check_borrow(line, col, &v.name, &path)?;
        let t = if let Expr::Index(ix) = e {
            let vec = self.expr(&mut ix.array, scope, false)?;
            if vec.name != "vec" || vec.args.len() != 1 {
                return Err(Self::bad_place(line, col, "expected a Vec of options").into());
            }
            self.expect_index(&mut ix.index, scope, false)?;
            ix.ty = Some(vec.args[0].to_key());
            vec.args[0].clone()
        } else {
            self.match_scrutinee(e, scope)?
        };
        if t.name != "option" || !self.resource(&t) {
            return Err(terr(
                line,
                col,
                "match_type",
                "expected an option containing a resource",
                "",
            )
            .into());
        }
        Ok(t)
    }

    pub(super) fn ownership_aggregates(&self, f: &Function, host: bool) -> HashSet<String> {
        let aggregates = self.decls.keys().filter(|n| {
            let ty = GType::from_key(n);
            self.collection_aggregate(&ty) || self.recursive_vec_element(&ty) || self.plain_collection_struct(&ty)
                // `Some(e)` of a plain owned enum moves it (a later use is a use after move)
                || self.is_extended(&ty) && self.plain_owned_enum(&ty)
                || host && f.params.iter().any(|p| p.ty == **n) && (crate::llvmgen::host_enum(&self.tt,n).is_some() || crate::llvmgen::host_tuple(&self.tt,n).is_some())
        }).cloned().collect();
        // R-6e-31g: an Option over an owned aggregate or plain collection struct is an owned local too (an alias
        // without `move` would copy a non-Copy Rust value)
        let mut aggregates: HashSet<String> = aggregates;
        let opts: Vec<String> = aggregates
            .iter()
            .filter(|n| {
                let t = GType::from_key(n);
                // a Copy record (no extended field, e.g. only `[i64; 2]`) stays a plain value inside the option
                self.is_extended(&t)
                    && (self.owned_aggregate(&t)
                        || self.plain_collection_struct(&t)
                        || self.plain_owned_enum(&t))
            })
            .map(|n| mk_option(GType::from_key(n)).to_key())
            .collect();
        aggregates.extend(opts);
        aggregates.extend(
            self.resources
                .iter()
                .map(|n| mk_option(GType::from_key(n)).to_key()),
        );
        if self.entry_owned_sum {
            aggregates.insert(f.ret.clone());
        }
        aggregates
    }
    pub(super) fn option_place(
        &self,
        m: &Match,
        scope: &Scope,
        record_payload_ok: bool,
    ) -> Option<(String, Vec<String>)> {
        if m.mutable_option {
            let (root, path) = field_place(option_receiver(&m.scrutinee));
            let Expr::Var(v) = root else { unreachable!() };
            Some((v.name.clone(), path))
        } else {
            match &m.scrutinee {
                Expr::Var(v)
                    if record_payload_ok
                        && self.value_arms.is_empty()
                        && scope.get(&v.name).is_some_and(|e| e.kind == "inout") =>
                {
                    Some((v.name.clone(), Vec::new()))
                }
                _ => None,
            }
        }
    }
    pub(super) fn check_comparable_resource(
        &self,
        lt: &GType,
        line: i64,
        col: i64,
    ) -> Result<(), Box<PruvError>> {
        if self.resource(lt) {
            return Err(terr(line, col, "eq_type", "resources cannot be compared", "").into());
        }
        if lt.is_collection_owner() {
            // G6
            return Err(terr(
                                line,
                                col,
                                "eq_type",
                                "collections cannot be compared with ==",
                                "compare lengths and elements: len(a) == len(b) && forall k in 0..len(a): a[k] == b[k]",
                            ).into());
        }
        Ok(())
    }
    pub(super) fn check_collection_copy(
        &self,
        n: &str,
        payload: &GType,
        string_element: bool,
        line: i64,
        col: i64,
    ) -> Result<(), Box<PruvError>> {
        if self.resource(payload) {
            return Err(terr(
                line,
                col,
                "foreign_move",
                format!("{n} cannot copy {}", tn(payload)),
                "borrow the element or remove it from the collection",
            )
            .into());
        }
        // R-6e-22b: a row of `Vec<Vec<T>>` is read in place too (`ref Vec<T>` local or read argument)
        if !string_element
            && (self.is_extended(payload)
                || nested_row(payload)
                || n == "vec_get" && payload.is_text_option()
                // a String map value is read as a borrowed view in a match scrutinee only
                || n == "map_get" && payload.is_owned_text())
        {
            return Err(terr(
                line,
                col,
                "foreign_owned_type",
                format!("{} cannot copy {}", n, tn(payload)),
                "",
            )
            .into());
        }
        Ok(())
    }
    pub(super) fn collection_drop_effects(&mut self, n: &str, targs: Option<&[GType]>) {
        if matches!(
            n,
            "vec_clear"
                | "vec_truncate"
                | "vec_retain"
                | "vec_drain"
                | "vec_remove"
                | "map_remove"
                | "map_insert"
        ) {
            if let Some(payload) = targs.and_then(|ts| ts.last()) {
                self.use_drop_effects(payload);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_insert_charges_replaced_value_without_expression_or_parameter_effects() {
        let p = crate::parse(r#"trusted rust type H = "::std::fs::File" drop ! fs;"#).unwrap();
        let mut checker = Checker::new(&p, &[], &[]).unwrap();
        let _ = checker.compute_resources(&p.types);
        let args = [i64t(), GType::from_key("H")];
        checker.collection_drop_effects("map_contains", Some(&args));
        assert!(checker.used_effects.is_empty());
        checker.collection_drop_effects("map_insert", Some(&args));
        assert_eq!(checker.used_effects, BTreeSet::from(["fs".to_string()]));
    }
}
