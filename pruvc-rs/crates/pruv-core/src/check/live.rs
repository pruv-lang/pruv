use super::*;
use crate::foreign_shim::{walk_stmts, Node};

/// A builtin handle declared by `register`: its host path names the generated runtime.
pub(super) fn injected(s: &StructDecl) -> bool {
    (s.name == "LiveProcess" || s.name == KEPT_SOCKET) && s.line == 0 && s.col == 0
}

/// Whether a value of type `key` contains the builtin handle `name`.
fn mentions(key: &str, name: &str) -> bool {
    key.contains(name) && GType::try_from_key(key).is_ok_and(|ty| has_type(&ty, name))
}

fn has_type(ty: &GType, name: &str) -> bool {
    ty.name == name || ty.args.iter().any(|arg| has_type(arg, name))
}

/// Whether a type declaration or a signature of the program names the builtin handle `name`.
fn declares_use(prog: &Program, name: &str) -> bool {
    prog.types.iter().any(|d| match d {
        TypeDecl::Struct(s) => s.fields.iter().any(|f| mentions(&f.ty, name)),
        TypeDecl::Enum(e) => e
            .variants
            .iter()
            .flat_map(|v| &v.fields)
            .any(|f| mentions(&f.ty, name)),
    }) || prog
        .functions
        .iter()
        .any(|f| mentions(&f.ret, name) || f.params.iter().any(|p| mentions(&p.ty, name)))
}

/// A builtin droppable handle (R-6d-12): a sealed host type without fields, declared at line 0.
fn handle_decl(name: &str, host: &str, effect: &str) -> TypeDecl {
    TypeDecl::Struct(StructDecl {
        name: name.into(),
        sealed: true,
        line: 0,
        col: 0,
        host: Some(host.into()),
        ghost_fields: Vec::new(),
        drop_effects: Some(vec![effect.into()]),
        fields: vec![],
        tparams: vec![],
        invariants: vec![],
        invariant_lines: vec![],
    })
}

/// The handle of a socket at rest (R-6m-7).
pub(crate) const KEPT_SOCKET: &str = "KeptSocket";

pub(super) fn register(prog: &mut Program) {
    let mut live = declares_use(prog, "LiveProcess");
    let mut kept = declares_use(prog, KEPT_SOCKET);
    let mut exec = false;
    for f in &prog.functions {
        exec |= f.ret == "ExecStatus" || f.params.iter().any(|p| p.ty == "ExecStatus");
        walk_stmts(&f.body, &mut |node| {
            let args = match node {
                Node::Let(l) => {
                    live |= mentions(&l.ty, "LiveProcess");
                    kept |= mentions(&l.ty, KEPT_SOCKET);
                    return;
                }
                Node::Expr(Expr::Call(c)) => {
                    exec |= crate::foreign::exec_shape(&c.name).is_some();
                    live |= crate::foreign::is_live(&c.name);
                    kept |= matches!(c.name.as_str(), "net_keep" | "net_resume");
                    &c.targs
                }
                Node::Expr(Expr::Ctor(c)) => &c.targs,
                _ => return,
            };
            live |= args.iter().flatten().any(|t| has_type(t, "LiveProcess"));
            kept |= args.iter().flatten().any(|t| has_type(t, KEPT_SOCKET));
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
        prog.types.push(handle_decl(
            "LiveProcess",
            "self::pruv_exec_capture::LiveProcess",
            "proc",
        ));
    }
    // a program's own type of this name is left to the reserved-name check
    if kept && !prog.types.iter().any(|d| d.name() == KEPT_SOCKET) {
        prog.types
            .push(handle_decl(KEPT_SOCKET, "self::pruv_KeptSocket", "net"));
    }
}
