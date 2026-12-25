use super::*;
use crate::foreign_shim::{walk_stmts, Node};

pub(super) fn injected(s: &StructDecl) -> bool {
    s.name == "LiveProcess" && s.line == 0 && s.col == 0
}

fn mentions(key: &str) -> bool {
    key.contains("LiveProcess") && GType::try_from_key(key).is_ok_and(|ty| has_live_type(&ty))
}

fn has_live_type(ty: &GType) -> bool {
    ty.name == "LiveProcess" || ty.args.iter().any(has_live_type)
}

pub(super) fn register(prog: &mut Program) {
    let mut live = prog.types.iter().any(|d| match d {
        TypeDecl::Struct(s) => s.fields.iter().any(|f| mentions(&f.ty)),
        TypeDecl::Enum(e) => e
            .variants
            .iter()
            .flat_map(|v| &v.fields)
            .any(|f| mentions(&f.ty)),
    });
    let mut exec = false;
    for f in &prog.functions {
        live |= mentions(&f.ret) || f.params.iter().any(|p| mentions(&p.ty));
        exec |= f.ret == "ExecStatus" || f.params.iter().any(|p| p.ty == "ExecStatus");
        walk_stmts(&f.body, &mut |node| {
            let args = match node {
                Node::Let(l) => {
                    live |= mentions(&l.ty);
                    return;
                }
                Node::Expr(Expr::Call(c)) => {
                    exec |= crate::foreign::exec_shape(&c.name).is_some();
                    live |= c.name.starts_with("proc_live_") && crate::foreign::is_capture(&c.name);
                    &c.targs
                }
                Node::Expr(Expr::Ctor(c)) => &c.targs,
                _ => return,
            };
            live |= args.iter().flatten().any(has_live_type);
        });
    }
    if exec
        && prog
            .types
            .iter()
            .any(|d| matches!(d, TypeDecl::Struct(s) if crate::napi::is_cancel(s)))
    {
        prog.types.push(crate::foreign::exec_status_decl());
    }
    if live {
        prog.types.push(TypeDecl::Struct(StructDecl {
            name: "LiveProcess".into(),
            sealed: true,
            line: 0,
            col: 0,
            host: Some("self::pruv_exec_capture::LiveProcess".into()),
            drop_effects: Some(vec!["proc".into()]),
            fields: vec![],
            tparams: vec![],
            invariants: vec![],
            invariant_lines: vec![],
        }));
    }
}
