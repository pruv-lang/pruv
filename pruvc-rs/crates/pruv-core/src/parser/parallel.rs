use super::*;

impl Parser<'_> {
    /// Contextual `par {`: members must be semicolon-terminated calls, with no trailing semicolon.
    pub(super) fn par_stmt(&mut self) -> R<Stmt> {
        if self.at("for", 1) {
            return self.par_for_stmt().map_err(|e| *e);
        }
        let t = self.peek(0).clone();
        self.bump();
        self.bump(); // opening brace
        let mut calls = Vec::new();
        while !self.at("}", 0) {
            let m = self.peek(0).clone();
            if m.kind == Kind::Eof {
                return Err(PruvError::new(
                    "parse",
                    m.line,
                    m.col,
                    "parallel_syntax",
                    "unclosed par block",
                    "add '}'",
                ));
            }
            let e = self.expr().map_err(|ex| {
                if ex.code == "syntax" {
                    PruvError::new(
                        "parse",
                        ex.line,
                        ex.col,
                        "parallel_syntax",
                        format!("malformed par block: {}", ex.message),
                        "write semicolon-terminated calls: `par { f(inout a); g(inout b); }`",
                    )
                } else {
                    ex
                }
            })?;
            if !matches!(e, Expr::Call(_)) && !matches!(&e, Expr::Unary(u) if u.op == "?") {
                return Err(PruvError::new(
                    "parse",
                    m.line,
                    m.col,
                    "parallel_syntax",
                    "a par block member must be a call",
                    "write only calls, e.g. `f(inout a);`",
                ));
            }
            if !self.at(";", 0) {
                let m = self.peek(0);
                return Err(PruvError::new(
                    "parse",
                    m.line,
                    m.col,
                    "parallel_syntax",
                    "a par block call must end with ';'",
                    "insert ';' after the call",
                ));
            }
            self.bump();
            calls.push(e);
        }
        self.bump(); // closing brace
        if self.at(";", 0) {
            let m = self.peek(0);
            return Err(PruvError::new(
                "parse",
                m.line,
                m.col,
                "parallel_syntax",
                "a par block takes no trailing ';'",
                "remove the ';' after '}'",
            ));
        }
        Ok(Stmt::Par(Par {
            line: t.line,
            col: t.col,
            calls,
        }))
    }

    fn par_for_stmt(&mut self) -> Result<Stmt, Box<PruvError>> {
        let t = self.next();
        self.expect("for")?;
        let parsed = (|| -> Result<Stmt, Box<PruvError>> {
            let binder = self.ident()?.val;
            self.expect("in")?;
            if self.peek(0).kind != Kind::Int || self.peek(0).val != "0" {
                return Err(self
                    .err("expected zero lower bound", "use 0..n", None)
                    .into());
            }
            self.bump();
            self.expect("..")?;
            let end = self.for_operand()?;
            if !self.at_ident("workers", 0) {
                return Err(self.err("expected workers", "insert workers", None).into());
            }
            self.bump();
            let workers = self.for_operand()?;
            let mut scratch = Vec::new();
            while self.at_ident("scratch", 0) {
                self.bump();
                let name = self.ident()?.val;
                self.expect(":")?;
                let ty = self.type_()?;
                self.expect("=")?;
                let init = self.expr()?;
                if !matches!(init, Expr::Call(_)) {
                    return Err(self
                        .err("expected a scratch initializer call", "use g(args)", None)
                        .into());
                }
                scratch.push(ParScratch { name, ty, init });
            }
            let budget = if self.at_ident("budget", 0) {
                self.bump();
                let limit = self.for_operand()?;
                if !self.at_ident("weight", 0) {
                    return Err(self.err("expected weight", "insert weight", None).into());
                }
                self.bump();
                Some((limit, self.for_operand()?))
            } else {
                None
            };
            self.expect("{")?;
            let slot = if self.peek(0).kind == Kind::Id && self.at("[", 1) {
                let name = self.ident()?.val;
                self.bump();
                let index = self.expr()?;
                self.expect("]")?;
                self.expect("=")?;
                Some((name, index))
            } else {
                None
            };
            let (call, try_pos) = match self.expr()? {
                e @ Expr::Call(_) => (e, None),
                Expr::Unary(u) if u.op == "?" && matches!(*u.operand, Expr::Call(_)) => {
                    (*u.operand, Some((u.line, u.col)))
                }
                _ => {
                    return Err(self
                        .err("expected a par for call", "use f(args) or f(args)?", None)
                        .into())
                }
            };
            self.expect(";")?;
            self.expect("}")?;
            if self.at(";", 0) {
                return Err(self
                    .err(
                        "unexpected trailing semicolon",
                        "remove ';' after '}'",
                        None,
                    )
                    .into());
            }
            Ok(Stmt::ParFor(Box::new(ParFor {
                line: t.line,
                col: t.col,
                binder,
                end,
                workers,
                scratch,
                budget,
                elem_refine: None,
                slot,
                call,
                try_pos,
            })))
        })();
        parsed.map_err(|e| {
            if e.code == "syntax" {
                Box::new(PruvError::new(
                    "parse",
                    e.line,
                    e.col,
                    "parallel_syntax",
                    e.message,
                    "write par for i in 0..n workers w { dst[i] = f(i); }",
                ))
            } else {
                e
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn par_for_forms() {
        let p = parse_source("fn run() -> () { let par: i64 = 1; par for i in 0..par workers 1 { f(i); } par for j in 0..par workers 1 { f(j); } }").unwrap();
        assert!(matches!(
            &p.functions[0].body[..],
            [Stmt::Let(_), Stmt::ParFor(_), Stmt::ParFor(_)]
        ));
        for body in ["f(i)", "f(i)?", "dst[i] = f(i)", "dst[i] = f(i)?"] {
            let p = parse_source(&format!(
                "fn run() -> () {{ par for i in 0..n workers w {{ {body}; }} }}"
            ))
            .unwrap();
            let Stmt::ParFor(p) = &p.functions[0].body[0] else {
                panic!()
            };
            assert_eq!(p.slot.is_some(), body.starts_with("dst"));
            assert_eq!(p.try_pos.is_some(), body.ends_with('?'));
        }
        let p = parse_source("fn run() -> () { par for i in 0..n workers 2 scratch a: i64 = g() scratch b: i64 = g() budget cap weight ws { dst[i] = f(i, inout a, inout b)?; } }").unwrap();
        let Stmt::ParFor(p) = &p.functions[0].body[0] else {
            panic!()
        };
        assert_eq!(p.scratch.len(), 2);
        assert_eq!(p.exprs().count(), 8);
        assert!(p.budget.is_some());
    }

    #[test]
    fn par_for_rejects_malformed_headers_and_bodies() {
        for tail in [
            "1..n workers w { f(i); }",
            "0..n { f(i); }",
            "0..n workers w budget cap { f(i); }",
            "0..n workers w scratch x: i64 = 1 { f(i); }",
            "0..n workers w {}",
            "0..n workers w { f(i); g(i); }",
            "0..n workers w { dst[i] = i; }",
            "0..n workers w { f(i) };",
            "0..n workers w { f(i); };",
        ] {
            let err =
                parse_source(&format!("fn run() -> () {{ par for i in {tail} }}")).unwrap_err();
            assert_eq!(err.code, "parallel_syntax", "{tail}");
        }
    }
}
