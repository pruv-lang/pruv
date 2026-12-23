use super::{Ownership, Par, ParFor, Program, PruvError, St, Stmt};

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
    pub(super) fn parallel_for(
        &mut self,
        p: &ParFor,
        mut st: St,
    ) -> Result<Option<St>, Box<PruvError>> {
        for c in p.exprs() {
            self.expr(c, &mut st)?;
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
