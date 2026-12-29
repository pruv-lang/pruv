use super::{handle_lost, must_kind, Ownership, Par, ParFor, Program, PruvError, Res, St, Stmt, V};

/// Native targets cannot link the Rust scoped-thread bridge.
pub fn parallel_error((line, col): (i64, i64)) -> PruvError {
    PruvError::new(
        "codegen",
        line,
        col,
        "parallel_target",
        "native obj/exe emission is unavailable for par",
        "emit LLVM IR with --rust-bindings and link using Rust",
    )
}
pub fn first_par(stmts: &[Stmt]) -> Option<(i64, i64)> {
    stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::Par(_) | Stmt::ParFor(_) => Some(s.position()),
            Stmt::If(x) => [first_par(&x.then), first_par(&x.els)]
                .into_iter()
                .flatten()
                .min(),
            Stmt::While(x) => first_par(&x.body),
            Stmt::ForMap(x) => first_par(&x.body),
            Stmt::Match(x) => x.arms.iter().filter_map(|a| first_par(&a.body)).min(),
            Stmt::Let(_)
            | Stmt::Assign(_)
            | Stmt::IndexAssign(_)
            | Stmt::FieldAssign(_)
            | Stmt::Return(_)
            | Stmt::Assert(_)
            | Stmt::ExprStmt(_)
            | Stmt::Break(_)
            | Stmt::Continue(_) => None,
        })
        .min()
}
pub fn g7_target_error(prog: &Program) -> Option<PruvError> {
    prog.functions
        .iter()
        .find_map(|f| first_par(&f.body))
        .map(parallel_error)
}

impl Ownership<'_> {
    /// G10: leaving the function at (line, col) must not lose a must-consume duty.
    pub(super) fn live_handle(
        &self,
        st: &St,
        line: i64,
        col: i64,
        exit: &str,
    ) -> Option<PruvError> {
        for (n, v) in st.iter() {
            if let Some(kind) = self.proc.get(n) {
                if *v != V::Dead {
                    let msg = format!("{} {} is not consumed before {}", kind, n, exit);
                    return Some(handle_lost(kind, line, col, msg));
                }
            }
        }
        None
    }

    pub(super) fn parallel_for(
        &mut self,
        p: &ParFor,
        mut st: St,
    ) -> Result<Option<St>, Box<PruvError>> {
        // R-6i-1: nothing after the join can consume a worker's scratch, so it cannot carry that duty.
        for s in &p.scratch {
            if let Some(kind) = must_kind(&s.ty, &self.linear) {
                let msg = format!("{} scratch {} is never consumed", kind, s.name);
                return Err(handle_lost(kind, p.line, p.col, msg).into());
            }
        }
        for c in p.exprs() {
            self.expr(c, &mut st)?;
        }
        // R-6i-1: a `?` leaves the function after the join, like a `return`.
        if let Some((line, col)) = p.try_pos {
            if let Some(e) = self.live_handle(&st, line, col, "the `?` of a par for") {
                return Err(e.into());
            }
        }
        if let Some(name) = p.slot_name() {
            self.use_(name, p.line, p.col, &st)?;
        }
        Ok(Some(st))
    }
    pub(super) fn parallel(&mut self, p: &Par, mut st: St) -> Result<Option<St>, Box<PruvError>> {
        for c in &p.calls {
            self.expr(c, &mut st)?;
        }
        Ok(Some(st))
    }
}
