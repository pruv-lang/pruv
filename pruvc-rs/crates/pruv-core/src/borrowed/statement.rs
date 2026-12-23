use super::{place_operands, Expr, Stmt};

pub(crate) fn walk_statement<'a>(
    st: &'a Stmt,
    expr: &mut impl FnMut(&'a Expr),
    write: &mut impl FnMut(&'a str, &'a [String], i64, i64),
    block: &mut impl FnMut(&'a [Stmt]),
) {
    match st {
        Stmt::Let(s) if s.is_place() => place_operands(&s.value, expr),
        Stmt::Let(s) => expr(&s.value),
        Stmt::Assign(s) => {
            write(&s.name, &[], s.line, s.col);
            expr(&s.value);
        }
        Stmt::IndexAssign(s) => {
            write(&s.name, &s.fields, s.line, s.col);
            expr(&s.index);
            expr(&s.value);
        }
        Stmt::FieldAssign(s) => {
            write(&s.name, &s.fields, s.line, s.col);
            expr(&s.value);
        }
        Stmt::If(s) => {
            expr(&s.cond);
            block(&s.then);
            block(&s.els);
        }
        Stmt::While(s) => {
            expr(&s.cond);
            s.invariants.iter().for_each(&mut *expr);
            expr(&s.decreases);
            block(&s.body);
        }
        Stmt::ForMap(s) => {
            expr(&s.place);
            s.invariants.iter().for_each(&mut *expr);
            block(&s.body);
        }
        Stmt::Match(s) => {
            if s.mutable_option {
                if let Expr::Var(v) = &s.scrutinee {
                    write(&v.name, &[], s.line, s.col);
                }
            }
            expr(&s.scrutinee);
            for a in &s.arms {
                block(&a.body);
            }
        }
        Stmt::Break(_) | Stmt::Continue(_) => {}
        Stmt::Return(s) => s.value.iter().for_each(expr),
        Stmt::Assert(s) => expr(&s.cond),
        Stmt::ExprStmt(s) => expr(&s.expr),
        Stmt::ParFor(s) => {
            if let Some(name) = s.slot_name() {
                write(name, &[], s.line, s.col);
            }
            s.exprs().for_each(expr);
        }
        Stmt::Par(s) => s.calls.iter().for_each(expr),
    }
}
