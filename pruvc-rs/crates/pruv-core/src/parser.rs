//! Recursive-descent parser (a line-by-line port of Parser in vparser.py).

use crate::ast::*;
use crate::diagnostic::PruvError;
use crate::gtype::{
    decl_owner, fn_owner, mk_array, mk_option, mk_param, mk_result, mk_result_with_error, GType,
};
use crate::intwidth;
use crate::lexer::{lex_tagged, Kind, Tok};
use crate::pyrepr::repr_str;
use std::collections::HashMap;

type R<T> = Result<T, PruvError>;

const CMP_OPS: [&str; 6] = ["==", "!=", "<=", ">=", "<", ">"];

/// Public entry: first applies the universal newline handling of Python open().read().
pub fn parse_source(src: &str) -> R<Program> {
    Ok(parse_file(src, 0)?.prog)
}

/// One parsed source file (G4 A0): the program plus the parse-level module data (Python `Program.mods` / `has_pub` /
/// `items`, and the `pub` flag of every function / type declaration).
pub(crate) struct DeferredFile {
    pub src: String,
    pub nominals: Vec<(String, bool)>,
}

#[derive(Clone, Debug)]
pub(crate) struct AliasPosition {
    pub ty: GType,
    pub line: i64,
    pub col: i64,
    pub generic: bool,
    pub fixed_ok: bool,
}

pub struct ParsedFile {
    pub(crate) positions: Vec<AliasPosition>,
    pub prog: Program,
    pub(crate) deferred: Option<DeferredFile>,
    pub mods: Vec<ModDecl>,
    pub has_pub: bool,
    pub items: Vec<Item>,
    pub fn_pub: Vec<bool>,
    pub ty_pub: Vec<bool>,
}

fn normalized_chars(src: &str) -> Vec<char> {
    let norm = src.replace("\r\n", "\n").replace('\r', "\n");
    norm.chars().collect()
}

/// Parses one file whose line numbers carry the module file number `tag` (0 = a plain, legacy-style file).
pub fn parse_file(src: &str, tag: usize) -> R<ParsedFile> {
    parse_with_shapes(src, tag, None, false)
}

pub(crate) type ResolveShape<'a> = dyn Fn(&GType, i64, i64) -> R<GType> + 'a;

/// A module can need an imported alias before its body can be parsed (constant widths and tuple patterns).
/// Expose its declarations to the loader, then finish parsing once the module graph exists.
pub(crate) fn parse_with_shapes(
    src: &str,
    tag: usize,
    shapes: Option<&ResolveShape>,
    loading: bool,
) -> R<ParsedFile> {
    let chars = normalized_chars(src);
    let mut toks = lex_tagged(&chars, tag)?;
    let traits = crate::traits::desugar(&mut toks)?;
    let mut p = Parser {
        closure_param_type: false,
        in_closure: false,
        closure_consts: Default::default(),
        closures: Default::default(),
        shapes,
        positions: vec![],
        needs_shape: false,
        t: toks,
        i: 0,
        depth: 0,
        scope: HashMap::new(),
        mods: Vec::new(),
        has_pub: false,
        items: Vec::new(),
        fn_pub: Vec::new(),
        ty_pub: Vec::new(),
        tuples: Vec::new(),
        tup_tmp: 0,
        pending: Vec::new(),
        consts: HashMap::new(),
        in_head: false,
        fixed_ok: false,
        u16_buffer_ok: false,
        u16_key_ok: false,
        aliases: HashMap::new(),
        alias_busy: Vec::new(),
        alias_generic: Vec::new(),
        impl_owner: None,
        impl_fns: std::collections::HashSet::new(),
        impl_arity: HashMap::new(),
        last_recv: Receiver::None,
        impl_tparams: Vec::new(),
    };
    p.impl_collect();
    let alias_order = p.alias_collect()?;
    let parsed = (|| {
        let consts = p.const_prepass()?;
        p.alias_validate(alias_order.clone())?;
        let mut prog = p.program()?;
        prog.consts = consts;
        prog.closures = std::mem::take(&mut p.closures);
        prog.traits = traits;
        crate::traits::finish(&mut prog)?;
        Ok(prog)
    })();
    let mut prog = match parsed {
        Err(_) if loading && p.needs_shape => {
            // Alias shapes that depend on a local array length are validated during the final parse.
            // Scalar aliases can be read immediately, even when this file imports a constant's width.
            let mut prog = Program::default();
            for name in alias_order {
                p.scope.clear();
                p.alias_busy.clear();
                p.alias_generic.clear();
                if p.alias_validate(vec![name.clone()]).is_ok() {
                    prog.aliases.push(p.aliases[&name].item());
                }
            }
            let mut mods = Vec::new();
            let mut nominals = Vec::new();
            for i in 0..p.t.len() {
                if p.t[i].kind == Kind::Kw && matches!(p.t[i].val.as_str(), "struct" | "enum") {
                    if let Some(t) = p.t.get(i + 1).filter(|t| t.kind == Kind::Id) {
                        nominals.push((
                            t.val.clone(),
                            i > 0
                                && (p.t[i - 1].val == "pub"
                                    || p.t[i - 1].val == "sealed"
                                        && i > 1
                                        && p.t[i - 2].val == "pub"),
                        ));
                    }
                }
                if p.t[i].kind == Kind::Kw && p.t[i].val == "mod" {
                    p.i = i;
                    mods.push(p.mod_decl()?);
                }
            }
            return Ok(ParsedFile {
                prog,
                positions: vec![],
                deferred: Some(DeferredFile {
                    src: src.to_owned(),
                    nominals,
                }),
                mods,
                has_pub: true,
                items: vec![],
                fn_pub: vec![],
                ty_pub: vec![],
            });
        }
        other => other?,
    };
    if !p.aliases.is_empty() {
        let mut al: Vec<&AliasDef> = p.aliases.values().collect();
        al.sort_by_key(|a| a.rhs);
        for t in &prog.types {
            let (n, l, c) = match t {
                TypeDecl::Struct(d) => (&d.name, d.line, d.col),
                TypeDecl::Enum(d) => (&d.name, d.line, d.col),
            };
            if p.aliases.contains_key(n) {
                return Err(PruvError::new(
                    "type",
                    l,
                    c,
                    "dup_type",
                    format!(
                        "type {} is declared twice (a struct or enum and a type alias)",
                        repr_str(n)
                    ),
                    "rename one of them",
                ));
            }
        }
        for a in al {
            if tag != 0 || a.used.get() {
                prog.aliases.push(a.item());
            }
        }
    }
    for (name, comps, line, col) in std::mem::take(&mut p.tuples) {
        let fields = comps
            .iter()
            .enumerate()
            .map(|(i, k)| FieldDecl {
                borrowed: false,
                line,
                col,
                name: i.to_string(),
                ty: k.to_key(),
            })
            .collect();
        prog.types.push(TypeDecl::Struct(StructDecl {
            sealed: false,
            line,
            col,
            name,
            fields,
            tparams: Vec::new(),
            invariants: Vec::new(),
            invariant_lines: Vec::new(),
            host: None,
        }));
        p.ty_pub.push(false);
        p.items.push(Item::Ty(prog.types.len() - 1));
    }
    Ok(ParsedFile {
        prog,
        positions: p.positions,
        deferred: None,
        mods: p.mods,
        has_pub: p.has_pub,
        items: p.items,
        fn_pub: p.fn_pub,
        ty_pub: p.ty_pub,
    })
}

/// vparser `_sniff_explicit`: a root that failed to parse: does it use module syntax (a `mod` / `pub` token)?
/// One lexing pass: the tokens read before a lex error count, so a `pub` ahead of a bad character still counts.
pub fn sniff_explicit(src: &str) -> bool {
    let chars = normalized_chars(src);
    let mut toks: Vec<Tok> = Vec::new();
    let _ = crate::lexer::lex_into(&chars, 0, &mut toks);
    toks.iter()
        .any(|t| t.kind == Kind::Kw && (t.val == "mod" || t.val == "pub"))
}

/// `[a-z][A-Za-z0-9_]*` (module names)
fn mod_name_ok(s: &str) -> bool {
    let mut it = s.chars();
    match it.next() {
        Some(c) if c.is_ascii_lowercase() => it.all(|c| c.is_ascii_alphanumeric() || c == '_'),
        _ => false,
    }
}

fn lower_first(s: &str) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(c) => format!("{}{}", c.to_ascii_lowercase(), it.as_str()),
        None => String::new(),
    }
}

/// Decodes the raw text of a string token (quotes included, already validated by the lexer) into a UTF-8 byte sequence.
fn decode_str_lit(raw: &str) -> Vec<u8> {
    let chars: Vec<char> = raw.chars().collect();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 1usize;
    let end = chars.len().saturating_sub(1);
    let mut buf = [0u8; 4];
    while i < end {
        let c = chars[i];
        if c == '\\' && i + 1 < end {
            i += 1;
            let b = match chars[i] {
                '"' => b'"',
                '\\' => b'\\',
                'n' => b'\n',
                'r' => b'\r',
                't' => b'\t',
                _ => 0u8,
            };
            out.push(b);
        } else {
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
        i += 1;
    }
    out
}

/// Sign negation of a decimal string for negative folding ("0" stays as is).
/// P9a-7: the names one arm pattern binds (sub-pattern slots, tuple patterns, a slice rest), for or-patterns.
fn arm_names(a: &MatchArm) -> std::collections::BTreeSet<String> {
    use crate::ast::SubPat;
    fn sub(p: &SubPat, out: &mut std::collections::BTreeSet<String>) {
        match p {
            SubPat::Bind(n) => {
                out.insert(n.clone());
            }
            SubPat::At(n, q) => {
                out.insert(n.clone());
                sub(q, out);
            }
            SubPat::Variant(_, _, subs) => subs.iter().for_each(|q| sub(q, out)),
            SubPat::Wild
            | SubPat::Range(..)
            | SubPat::Int(_)
            | SubPat::Bool(_)
            | SubPat::Str(_) => {}
        }
    }
    fn tup(p: &TuplePat, out: &mut std::collections::BTreeSet<String>) {
        match p {
            TuplePat::Bind(_, _, n, _) => {
                out.insert(n.clone());
            }
            TuplePat::Tuple(_, _, ps) => ps.iter().for_each(|q| tup(q, out)),
            TuplePat::Wild => {}
        }
    }
    let mut out = std::collections::BTreeSet::new();
    for (k, b) in a.binders.iter().enumerate() {
        match a.pats.get(k).and_then(|p| p.as_ref()) {
            Some(p) => tup(p, &mut out),
            None => sub(&SubPat::decode(b), &mut out),
        }
    }
    if let Some(Some(r)) = crate::check::slice_arm_shape(&a.ctor) {
        if !r.is_empty() {
            out.insert(r.to_string());
        }
    }
    out
}

fn negate(v: &str) -> String {
    if v == "0" {
        "0".to_string()
    } else if let Some(rest) = v.strip_prefix('-') {
        rest.to_string()
    } else {
        format!("-{}", v)
    }
}

/// P4: in the invariants of `for x in v`, `index(x)` is the number of elements already visited (the hidden counter).
/// The binder cannot shadow an outer name, so `index(x)` cannot mean a user call on another `x`.
pub(crate) fn for_index_rewrite(e: &mut Expr, binder: &str, counter: &str) {
    rewrite_loop_counter(e, binder, counter, None);
}

fn rewrite_loop_counter(e: &mut Expr, binder: &str, counter: &str, pending: Option<&str>) {
    if let Expr::Call(c) = e {
        let hidden = match c.name.as_str() {
            "index" => Some(counter),
            "pending_low" => pending,
            _ => None,
        };
        if let Some(name) = hidden.filter(|_| {
            c.targs.is_none() && matches!(c.args.as_slice(), [Expr::Var(v)] if v.name == binder)
        }) {
            *e = Expr::Var(Var {
                line: c.line,
                col: c.col,
                name: name.to_string(),
                ty: None,
            });
            return;
        }
    }
    let go = |x: &mut Expr| rewrite_loop_counter(x, binder, counter, pending);
    match e {
        Expr::Unary(u) => go(&mut u.operand),
        Expr::Binary(b) => {
            go(&mut b.left);
            go(&mut b.right);
        }
        Expr::Call(c) => c.args.iter_mut().for_each(go),
        Expr::Index(i) => {
            go(&mut i.array);
            go(&mut i.index);
        }
        Expr::Ctor(c) => {
            if let Some(a) = c.arg.as_mut() {
                go(a)
            }
        }
        // L-gaps 15 (LG14-ST): triggers are renamed like the body, so a fact proven through the slice-for
        // rewrite triggers as in the indexed loop. A quantifier that binds the loop's own name shadows it, so its
        // body and triggers keep their `index(x)`.
        Expr::Quant(q) => {
            go(&mut q.lo);
            go(&mut q.hi);
            if q.var != binder {
                go(&mut q.body);
                q.triggers.iter_mut().for_each(go);
            }
        }
        Expr::StructLit(l) => l.fields.iter_mut().for_each(|f| go(&mut f.value)),
        Expr::EnumCtor(c) => c.args.iter_mut().for_each(go),
        Expr::FieldAccess(f) => go(&mut f.base),
        Expr::IsVariant(v) => go(&mut v.value),
        Expr::VariantField(v) => go(&mut v.value),
        Expr::InoutArg(a) => go(&mut a.expr),
        _ => {}
    }
}

/// L-gaps 14 (4.4t-RV): in a `(a..b).rev()` invariant the binder names the hidden counter (the low end of the
/// visited part); a quantifier that rebinds the name keeps its own.
fn for_var_rewrite(e: &mut Expr, binder: &str, counter: &str) {
    if let Expr::Var(v) = e {
        if v.name == binder {
            v.name = counter.to_string();
        }
        return;
    }
    if let Expr::Quant(q) = e {
        if q.var == binder {
            return;
        }
    }
    let mut go = |x: &mut Expr| for_var_rewrite(x, binder, counter);
    match e {
        Expr::Unary(u) => go(&mut u.operand),
        Expr::Binary(b) => {
            go(&mut b.left);
            go(&mut b.right);
        }
        Expr::Call(c) => c.args.iter_mut().for_each(go),
        Expr::Index(i) => {
            go(&mut i.array);
            go(&mut i.index);
        }
        Expr::Ctor(c) => {
            if let Some(a) = c.arg.as_mut() {
                go(a)
            }
        }
        Expr::Quant(q) => {
            go(&mut q.lo);
            go(&mut q.hi);
            go(&mut q.body);
            q.triggers.iter_mut().for_each(go);
        }
        Expr::StructLit(l) => l.fields.iter_mut().for_each(|f| go(&mut f.value)),
        Expr::EnumCtor(c) => c.args.iter_mut().for_each(go),
        Expr::FieldAccess(f) => go(&mut f.base),
        Expr::IsVariant(v) => go(&mut v.value),
        Expr::VariantField(v) => go(&mut v.value),
        Expr::InoutArg(a) => go(&mut a.expr),
        _ => {}
    }
}

/// P16 (RUST_PARITY_SPEC section 13): the body of `for x in P.iter_mut()` names the element slot `P[K]` only as
/// `*x` (read) and `*x = e` (write). The pass turns them into the index read and store of the counted loop and
/// rejects every other use of `x` and every mention of a place overlapping `P` while the binder is live.
struct IterMut<'a> {
    binder: &'a str,
    root: &'a str,
    path: &'a [String],
    /// the element read `P[K]` (`rev`: `P[E - 1 - K]`)
    read: &'a Expr,
}

impl IterMut<'_> {
    fn overlaps(&self, root: &str, fields: &[String]) -> bool {
        let n = fields.len().min(self.path.len());
        root == self.root && fields[..n] == self.path[..n]
    }

    fn alias(&self, line: i64, col: i64) -> PruvError {
        PruvError::new("parse", line, col, "iter_mut_alias",
            format!("`{}` is borrowed by `{}` for the whole iter_mut body; read and write the element through `*{}`",
                std::iter::once(self.root).chain(self.path.iter().map(|s| s.as_str())).collect::<Vec<_>>().join("."),
                self.binder, self.binder),
            "move other reads of the collection before or after the loop, or use an indexed while loop")
    }

    fn binder_use(&self, line: i64, col: i64) -> PruvError {
        PruvError::new(
            "parse",
            line,
            col,
            "iter_mut_binder",
            format!(
                "`{}` is a mutable element slot: read it as `*{}` and write it as `*{} = e`",
                self.binder, self.binder, self.binder
            ),
            "the slot itself cannot be copied, passed or reassigned",
        )
    }

    fn stmts(&self, stmts: &mut [Stmt]) -> R<()> {
        stmts.iter_mut().try_for_each(|s| self.stmt(s))
    }

    fn stmt(&self, s: &mut Stmt) -> R<()> {
        match s {
            Stmt::Let(l) => self.expr(&mut l.value),
            Stmt::Assign(a) if a.name == self.binder => {
                if !a.deref {
                    return Err(self.binder_use(a.line, a.col));
                }
                self.expr(&mut a.value)?;
                let Expr::Index(read) = self.read else {
                    unreachable!("iter_mut element read")
                };
                *s = Stmt::IndexAssign(IndexAssign {
                    line: a.line,
                    col: a.col,
                    name: self.root.to_string(),
                    index: (*read.index).clone(),
                    value: a.value.clone(),
                    elem_refine: None,
                    fields: self.path.to_vec(),
                });
                Ok(())
            }
            Stmt::Assign(a) => {
                if a.name == self.root {
                    return Err(self.alias(a.line, a.col));
                }
                self.expr(&mut a.value)
            }
            Stmt::IndexAssign(a) => {
                if a.name == self.binder {
                    return Err(self.binder_use(a.line, a.col));
                }
                if self.overlaps(&a.name, &a.fields) {
                    return Err(self.alias(a.line, a.col));
                }
                self.expr(&mut a.index)?;
                self.expr(&mut a.value)
            }
            Stmt::FieldAssign(a) => {
                if a.name == self.binder {
                    return Err(self.binder_use(a.line, a.col));
                }
                if self.overlaps(&a.name, &a.fields) {
                    return Err(self.alias(a.line, a.col));
                }
                self.expr(&mut a.value)
            }
            Stmt::If(x) => {
                self.expr(&mut x.cond)?;
                self.stmts(&mut x.then)?;
                self.stmts(&mut x.els)
            }
            Stmt::While(w) => {
                self.expr(&mut w.cond)?;
                w.invariants.iter_mut().try_for_each(|e| self.expr(e))?;
                self.expr(&mut w.decreases)?;
                self.stmts(&mut w.body)
            }
            Stmt::ForMap(w) => {
                self.expr(&mut w.place)?;
                w.invariants.iter_mut().try_for_each(|e| self.expr(e))?;
                self.stmts(&mut w.body)
            }
            Stmt::Return(r) => r.value.as_mut().map_or(Ok(()), |v| self.expr(v)),
            Stmt::Assert(a) => self.expr(&mut a.cond),
            Stmt::Par(x) => x.calls.iter_mut().try_for_each(|e| self.expr(e)),
            Stmt::ExprStmt(x) => self.expr(&mut x.expr),
            Stmt::Match(m) => {
                self.expr(&mut m.scrutinee)?;
                m.arms
                    .iter_mut()
                    .try_for_each(|a| self.stmts(&mut a.body))?;
                self.stmts(&mut m.els)
            }
            Stmt::Break(_) | Stmt::Continue(_) => Ok(()),
        }
    }

    fn expr(&self, e: &mut Expr) -> R<()> {
        match e {
            Expr::Unary(u)
                if u.op == "*" && matches!(&*u.operand, Expr::Var(v) if v.name == self.binder) =>
            {
                *e = self.read.clone();
                Ok(())
            }
            Expr::Var(v) if v.name == self.binder => Err(self.binder_use(v.line, v.col)),
            Expr::Var(v) if v.name == self.root => Err(self.alias(v.line, v.col)),
            Expr::Move(m) if m.name == self.binder => Err(self.binder_use(m.line, m.col)),
            Expr::Move(m) if self.overlaps(&m.name, &m.fields) => Err(self.alias(m.line, m.col)),
            Expr::FieldAccess(f) => {
                // a pure field chain on the root is checked as one place: a sibling field of `P` stays usable
                let mut fields = vec![f.field.clone()];
                let mut base = &*f.base;
                while let Expr::FieldAccess(g) = base {
                    fields.insert(0, g.field.clone());
                    base = &g.base;
                }
                if let Expr::Var(v) = base {
                    if v.name == self.root {
                        return if self.overlaps(&v.name, &fields) {
                            Err(self.alias(f.line, f.col))
                        } else {
                            Ok(())
                        };
                    }
                }
                self.expr(&mut f.base)
            }
            Expr::Unary(u) => self.expr(&mut u.operand),
            Expr::Binary(b) => {
                self.expr(&mut b.left)?;
                self.expr(&mut b.right)
            }
            Expr::Call(c) => c.args.iter_mut().try_for_each(|a| self.expr(a)),
            Expr::Index(i) => {
                self.expr(&mut i.array)?;
                self.expr(&mut i.index)
            }
            Expr::Ctor(c) => c.arg.as_mut().map_or(Ok(()), |a| self.expr(a)),
            Expr::Quant(q) => {
                self.expr(&mut q.lo)?;
                self.expr(&mut q.hi)?;
                self.expr(&mut q.body)?;
                q.triggers.iter_mut().try_for_each(|t| self.expr(t))
            }
            Expr::StructLit(l) => l
                .fields
                .iter_mut()
                .try_for_each(|f| self.expr(&mut f.value)),
            Expr::EnumCtor(c) => c.args.iter_mut().try_for_each(|a| self.expr(a)),
            Expr::IsVariant(v) => self.expr(&mut v.value),
            Expr::VariantField(v) => self.expr(&mut v.value),
            Expr::InoutArg(a) => self.expr(&mut a.expr),
            Expr::Move(_)
            | Expr::Spent(_)
            | Expr::IntLit(_)
            | Expr::BoolLit(_)
            | Expr::StrLit(_)
            | Expr::Var(_) => Ok(()),
        }
    }
}

impl ConstItem {
    /// Resolve the index in the closed integer language before either backend sees it.
    pub(crate) fn cell(&self, index: &Expr) -> R<Expr> {
        let mut ev = ConstEval {
            decls: &[],
            vals: HashMap::new(),
            busy: Vec::new(),
        };
        let width = ev.ty_of(index).unwrap_or(&intwidth::I64);
        if width.is_char() {
            return Err(ConstEval::fail(
                index,
                "const_type",
                "expected an integer index".into(),
                "",
            ));
        }
        let i = ev.eval(index, width)?;
        let cells = self.cells.as_ref().expect("table constant");
        let ty = GType::from_key(&self.ty);
        let (elem, len) = ty.fixed_parts().unwrap();
        if i < 0 || i >= i128::from(len) {
            return Err(ConstEval::fail(
                index,
                "const_range",
                format!("index {i} outside array of length {len}"),
                "",
            ));
        }
        // A repeat keeps a single cell, even for a long UTF-8 literal.
        let value = &cells[if cells.len() == 1 { 0 } else { i as usize }];
        let (line, col) = (index.line(), index.col());
        Ok(if *elem == GType::str() {
            Expr::StrLit(StrLit {
                line,
                col,
                value: value.as_bytes().to_vec(),
                ty: None,
                empty: false,
            })
        } else {
            Expr::IntLit(IntLit {
                line,
                col,
                value: value.clone(),
                ty: Some(elem.to_key()),
                kind: LitKind::Const(format!("{}[{i}]", self.name)),
            })
        })
    }
}

/// P7: the closed evaluator of module constants.
struct ConstEval<'a> {
    decls: &'a [(Tok, String, Expr)],
    vals: HashMap<String, String>,
    busy: Vec<String>,
}

impl<'a> ConstEval<'a> {
    fn fail(e: &Expr, code: &str, msg: String, fix: &str) -> PruvError {
        PruvError::new("type", e.line(), e.col(), code, msg, fix)
    }

    fn value_of(&mut self, k: usize) -> R<String> {
        let (n, w, e) = &self.decls[k];
        if let Some(v) = self.vals.get(&n.val) {
            return Ok(v.clone());
        }
        if self.busy.contains(&n.val) {
            return Err(PruvError::new(
                "type",
                n.line,
                n.col,
                "const_expr",
                format!("constant {} depends on itself", repr_str(&n.val)),
                "break the cycle",
            ));
        }
        self.busy.push(n.val.clone());
        let v = if w == "f64" {
            let value = self.float(e)?;
            if value.is_nan() && value.is_sign_negative() {
                "-NaN".into()
            } else {
                format!("{value:?}")
            }
        } else {
            self.eval(e, intwidth::of(w).expect("validated constant width"))?
                .to_string()
        };
        self.busy.pop();
        self.vals.insert(n.val.clone(), v.clone());
        Ok(v)
    }

    fn float(&mut self, e: &Expr) -> R<f64> {
        match e {
            Expr::IntLit(l) if l.ty.as_deref() == Some("f64") => l
                .value
                .parse()
                .map_err(|_| Self::fail(e, "const_expr", "invalid f64 constant".into(), "")),
            Expr::Var(x) => {
                let k = self
                    .decls
                    .iter()
                    .position(|d| d.0.val == x.name)
                    .ok_or_else(|| {
                        Self::fail(
                            e,
                            "const_expr",
                            format!("{} is not a constant", repr_str(&x.name)),
                            "",
                        )
                    })?;
                if self.decls[k].1 != "f64" {
                    return Err(Self::fail(
                        e,
                        "const_type",
                        format!("expected f64, found {}", self.decls[k].1),
                        "",
                    ));
                }
                Ok(self.value_of(k)?.parse().expect("evaluated f64 constant"))
            }
            Expr::Unary(u) if u.op == "-" => Ok(-self.float(&u.operand)?),
            Expr::Binary(b) if matches!(b.op.as_str(), "+" | "-" | "*" | "/") => {
                let l = self.float(&b.left)?;
                let r = self.float(&b.right)?;
                Ok(match b.op.as_str() {
                    "+" => l + r,
                    "-" => l - r,
                    "*" => l * r,
                    _ => l / r,
                })
            }
            Expr::Call(c) if c.name == "f64" && c.args.len() == 1 && c.targs.is_none() => {
                let src = self.ty_of(&c.args[0]).unwrap_or(&intwidth::I64);
                if src.is_char() {
                    return Err(Self::fail(
                        e,
                        "const_type",
                        "cannot convert char to f64".into(),
                        "",
                    ));
                }
                Ok(self.eval(&c.args[0], src)? as f64)
            }
            Expr::IntLit(_) | Expr::BoolLit(_) => Err(Self::fail(
                e,
                "const_type",
                "expected an f64 literal".into(),
                "",
            )),
            _ => Err(Self::fail(
                e,
                "const_expr",
                "this expression cannot be evaluated at compile time".into(),
                "",
            )),
        }
    }

    /// The type an expression has on its own; None for an untyped integer literal.
    fn ty_of(&self, e: &Expr) -> Option<&'static intwidth::IntWidth> {
        match e {
            Expr::IntLit(l) => match l.kind {
                LitKind::Char => Some(&intwidth::CHAR),
                LitKind::Byte => Some(&intwidth::U8),
                // P7-1: a constant use inside an array length keeps its declared width
                LitKind::Const(_) => l.ty.as_deref().and_then(intwidth::of),
                _ => None,
            },
            Expr::Var(x) => self
                .decls
                .iter()
                .find(|d| d.0.val == x.name)
                .and_then(|d| intwidth::of(&d.1)),
            Expr::Call(c) if c.args.len() == 1 && c.targs.is_none() => intwidth::of(&c.name),
            Expr::Unary(u) => self.ty_of(&u.operand),
            Expr::Binary(b) => self.ty_of(&b.left).or_else(|| self.ty_of(&b.right)),
            _ => None,
        }
    }

    fn eval(&mut self, e: &Expr, w: &'static intwidth::IntWidth) -> R<i128> {
        if let Some(t) = self.ty_of(e) {
            if t.name != w.name {
                return Err(Self::fail(
                    e,
                    "const_type",
                    format!("expected {}, found {}", w.name, t.name),
                    "convert explicitly, e.g. u32(X)",
                ));
            }
        }
        let range = |v: Option<i128>, what: &str| -> R<i128> {
            match v {
                Some(v) if w.contains(v) => Ok(v),
                _ => Err(Self::fail(
                    e,
                    "const_range",
                    format!("constant {} is out of range for {}", what, w.name),
                    "keep every intermediate value within the declared type",
                )),
            }
        };
        match e {
            Expr::IntLit(l) if l.kind == LitKind::Int && w.is_char() => Err(Self::fail(e, "const_type",
                "expected char, found an integer literal".to_string(), "write a char literal such as 'a', or char(X) with X: u32")),
            Expr::IntLit(l) if l.ty.as_deref() == Some("f64") => Err(Self::fail(e, "const_type",
                format!("expected {}, found f64", w.name), "")),
            Expr::IntLit(l) => range(l.value.parse::<i128>().ok(), "literal"),
            Expr::Var(x) => match self.decls.iter().position(|d| d.0.val == x.name) {
                Some(k) if self.decls[k].1 == "f64" => Err(Self::fail(e, "const_type", format!("expected {}, found f64", w.name), "")),
                Some(k) => Ok(self.value_of(k)?.parse().expect("evaluated integer constant")),
                None => Err(Self::fail(e, "const_expr", format!("{} is not a constant", repr_str(&x.name)),
                    "a constant uses only literals, other constants, arithmetic and int-width casts")),
            },
            Expr::Unary(u) if u.op == "-" && !w.is_char() => {
                let v = self.eval(&u.operand, w)?;
                range(v.checked_neg(), "negation")
            }
            Expr::Binary(b) if matches!(b.op.as_str(), "+" | "-" | "*" | "/" | "%") && !w.is_char() => {
                let l = self.eval(&b.left, w)?;
                let r = self.eval(&b.right, w)?;
                if (b.op == "/" || b.op == "%") && r == 0 {
                    return Err(Self::fail(e, "const_div_zero", format!("division by zero in `{}`", b.op),
                        "a constant divisor must be nonzero"));
                }
                if matches!(b.op.as_str(), "/" | "%") && w.signed && l == w.min && r == -1 {
                    return range(None, "division");
                }
                let v = match b.op.as_str() {
                    "+" => l.checked_add(r),
                    "-" => l.checked_sub(r),
                    "*" => l.checked_mul(r),
                    "/" => l.checked_div(r),
                    _ => l.checked_rem(r),
                };
                range(v, &format!("arithmetic `{}`", b.op))
            }
            Expr::Call(c) if c.args.len() == 1 && c.targs.is_none() && intwidth::of(&c.name).is_some() => {
                let to = intwidth::of(&c.name).unwrap_or(&intwidth::I64);
                let src = self.ty_of(&c.args[0]).unwrap_or(&intwidth::I64);
                if (to.is_char() && !src.is_char() && src.name != "u8" && src.name != "u32") || (src.is_char() && !intwidth::CHAR.fits_in(to)) {
                    return Err(Self::fail(e, "const_type", format!("no cast from {} to {}", src.name, to.name),
                        "char converts from u8 or u32 and to u32 or wider"));
                }
                let v = self.eval(&c.args[0], src)?;
                range(Some(v).filter(|v| to.contains(*v)), "cast")
            }
            _ => Err(Self::fail(e, "const_expr", "this expression cannot be evaluated at compile time".to_string(),
                "a constant uses only literals, other constants, + - * / %, unary - and int-width casts")),
        }
    }
}

/// P7-1: an expression that is a bool by its form (a literal, `!`, a comparison or `&&`/`||`), so a fixed-array
/// length written that way is `type/const_type` rather than `type/const_expr`.
fn is_bool_shaped(e: &Expr) -> bool {
    match e {
        Expr::BoolLit(_) => true,
        Expr::Unary(u) => u.op == "!",
        Expr::Binary(b) => matches!(
            b.op.as_str(),
            "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||"
        ),
        _ => false,
    }
}

/// P7-1: an element type a fixed-length array cannot hold yet.
fn fixed_element(line: i64, col: i64, what: &str) -> PruvError {
    PruvError::new(
        "type",
        line,
        col,
        "fixed_array_element",
        format!(
            "a fixed-length array holds scalar integers, char, bool, str or f64, found {}",
            what
        ),
        "use a buffer ([T]) or a Vec for other elements",
    )
}

/// P7-1: the storage cap of one fixed-length array (checked_mul of the element size and the length).
pub(crate) fn fixed_size(line: i64, col: i64, elem: &GType, n: u64) -> R<()> {
    let bytes = GType::fixed_elem_bytes(elem);
    match bytes.checked_mul(n) {
        Some(b) if b <= crate::gtype::FIXED_MAX_BYTES => Ok(()),
        _ => Err(PruvError::new(
            "type",
            line,
            col,
            "fixed_array_length",
            format!(
                "a fixed-length array is at most {} bytes; [{}; {}] is larger",
                crate::gtype::FIXED_MAX_BYTES,
                crate::gtype::format_type(elem),
                n
            ),
            "use a buffer (alloc) for large arrays",
        )),
    }
}

fn generic_param(owner: &str, index: usize, tp: &TParam) -> GType {
    let name = if tp.const_limit.is_some() {
        format!("@const:{}", tp.name)
    } else {
        tp.name.clone()
    };
    mk_param(owner, index, &name)
}

/// LG7-1: the built-in constructor names a user enum may reuse as variant names (`E::Ok`).
fn is_builtin_ctor(s: &str) -> bool {
    matches!(s, "Ok" | "Err" | "Some" | "None")
}

fn is_upper(s: &str) -> bool {
    s.chars().next().map_or(false, |c| c.is_ascii_uppercase())
}

/// P9b-3: the `end` of the `::` that a generic impl block splices after `Self` (`Self::<T, ..>`) in an expression
const SELF_TARGS: i64 = -2;

struct Parser<'a> {
    closure_param_type: bool,
    in_closure: bool,
    closure_consts: std::collections::BTreeMap<usize, Stmt>,
    closures: crate::closures::Closures,
    positions: Vec<AliasPosition>,
    shapes: Option<&'a ResolveShape<'a>>,
    needs_shape: bool,
    t: Vec<Tok>,
    i: usize,
    /// Depth of the AST path being built (recursion plus binary/postfix chains that pile up to the left). Beyond MAX_DEPTH it stops with an internal error,
    /// like Python's RecursionError: an AST that deep can overflow even a 1GB stack in the recursion of the parser, checker, verifier and generator.
    depth: usize,
    /// G3: type-parameter name -> bound parameter type, inside a generic declaration (empty elsewhere).
    scope: HashMap<String, GType>,
    // ---- G4 A0 parse-level module data (see ParsedFile) ----
    mods: Vec<ModDecl>,
    has_pub: bool,
    items: Vec<Item>,
    fn_pub: Vec<bool>,
    ty_pub: Vec<bool>,
    // ---- P6 tuples ----
    /// tuple types in order of first use: (name, components, line, col of the first use)
    tuples: Vec<(String, Vec<GType>, i64, i64)>,
    /// counter of the destructuring temporaries `pruv_tup_d<N>`
    tup_tmp: usize,
    /// statements a destructuring `let` adds after the one `stmt` returns
    pending: Vec<Stmt>,
    // ---- P7 constants ----
    /// evaluated module constants: name -> (type name, value); a use of the name parses as that literal
    consts: HashMap<String, ConstItem>,
    /// P12b: inside an if/while head an all-caps module path before `{}` is a constant, not an empty struct literal
    in_head: bool,
    /// P7-1: the next `type_g` may read a fixed-length array (only a local `let` annotation for now, P7-1 A)
    fixed_ok: bool,
    /// SD-LANG-7 R-6e-31d: the next type argument list is the one argument of `Option<..>` (may be `[u16]`)
    u16_buffer_ok: bool,
    /// SD-LANG-31 R-6e-5a: the next type argument list belongs to `HashMap<..>` or a `map_*::<..>` call; its
    /// first argument (the key slot) may be `[u16]`
    u16_key_ok: bool,
    // ---- P9 type aliases ----
    /// `type Name<P..> = T;` by name; a use in a type position parses the right side again with the arguments bound
    aliases: HashMap<String, AliasDef>,
    /// aliases being expanded (a re-entry is a cycle, also one whose arguments only grow)
    alias_busy: Vec<String>,
    /// P9: per alias expansion in progress, whether it sits in a generic declaration (for parse/tuple_generic)
    alias_generic: Vec<bool>,
    // ---- P9b impl blocks ----
    /// owner type of the impl block being parsed
    impl_owner: Option<String>,
    /// (owner, function name) of every impl function of the file (pre-pass), so `Owner::f(..)` parses as a call
    impl_fns: std::collections::HashSet<(String, String)>,
    /// P9b-3: the number of type parameters of the impl block of each owner (`impl<T> Stack<T>`: 1), from the pre-pass
    impl_arity: HashMap<String, usize>,
    /// receiver of the impl function `function` just parsed
    last_recv: Receiver,
    /// P9b-3: the type parameters of the generic impl block being parsed (`impl<T> Stack<T>`), prepended to the
    /// type parameters of each of its functions
    impl_tparams: Vec<TParam>,
}

/// P9: one transparent type alias of the file.
#[derive(Debug, Clone)]
struct AliasDef {
    is_pub: bool,
    tok: Tok,
    params: Vec<String>,
    /// token index of the right side
    rhs: usize,
    /// the right side's type key with the parameters as plain names (for the Rust `type` item)
    key: std::cell::RefCell<String>,
    used: std::cell::Cell<bool>,
}

/// P6: a type key that owns a heap payload the destructuring let must move (str, a buffer, a Vec, or a tuple of one).
fn owned_key(k: &str) -> bool {
    let g = GType::from_key(k);
    if let Some(cs) = crate::gtype::tuple_components(&g.name) {
        return cs.iter().any(|c| owned_key(c));
    }
    matches!(g.name.as_str(), "str" | "string" | "String" | "vec" | "Vec")
        || (g.args.is_empty() && crate::typeinfo::is_array_name(&g.name))
}

/// AST depth limit. Python stops with RecursionError at about 1000 levels (outside the cross-check range), so this is set much larger than that,
/// but small enough that the later stages' recursion fits in the 1GB stack (RESULTS §20).
pub const MAX_DEPTH: usize = 50_000;

impl AliasDef {
    fn item(&self) -> AliasItem {
        AliasItem {
            line: self.tok.line,
            col: self.tok.col,
            is_pub: self.is_pub,
            name: self.tok.val.clone(),
            params: self.params.clone(),
            rhs: self.key.borrow().clone(),
        }
    }
}

impl Parser<'_> {
    fn shape(&mut self, g: GType, line: i64, col: i64) -> R<GType> {
        if !g.to_key().contains("crate::") {
            return Ok(g);
        }
        if let Some(resolve) = self.shapes {
            return resolve(&g, line, col);
        }
        self.needs_shape = true;
        Err(PruvError::new(
            "type",
            line,
            col,
            "unknown_type",
            "this type requires module resolution",
            "",
        ))
    }

    // ---- helpers ----
    fn idx(&self, k: usize) -> usize {
        (self.i + k).min(self.t.len() - 1)
    }

    /// Adds one level of depth (internal error if exceeded). Undone by the paired leave.
    fn enter(&mut self, n: usize) -> R<()> {
        self.depth += n;
        if self.depth > MAX_DEPTH {
            return Err(PruvError::new(
                "internal",
                0,
                0,
                "internal_error",
                "maximum recursion depth exceeded",
                "",
            ));
        }
        Ok(())
    }

    // On an error exit the depth is not restored (the whole parse stops). So the subtraction is saturating.
    fn leave(&mut self, n: usize) {
        self.depth = self.depth.saturating_sub(n);
    }

    fn peek(&self, k: usize) -> &Tok {
        &self.t[self.idx(k)]
    }

    fn at(&self, val: &str, k: usize) -> bool {
        let t = &self.t[self.idx(k)];
        (t.kind == Kind::Op || t.kind == Kind::Kw) && t.val == val
    }

    fn at_ident(&self, val: &str, k: usize) -> bool {
        let t = self.peek(k);
        t.kind == Kind::Id && t.val == val
    }

    fn next(&mut self) -> Tok {
        let t = self.t[self.idx(0)].clone();
        self.i += 1;
        t
    }

    fn err<M: Into<String>, F: Into<String>>(
        &self,
        msg: M,
        fix: F,
        tok: Option<&Tok>,
    ) -> PruvError {
        let t = match tok {
            Some(t) => t,
            None => self.peek(0),
        };
        PruvError::new("parse", t.line, t.col, "syntax", msg, fix)
    }

    fn expect(&mut self, val: &str) -> R<()> {
        if !self.at(val, 0) {
            let t = self.peek(0);
            let found = if t.kind == Kind::Eof {
                "end of file".to_string()
            } else {
                t.repr()
            };
            return Err(self.err(
                format!("expected '{}' but found {}", val, found),
                format!("insert '{}'", val),
                None,
            ));
        }
        self.bump();
        Ok(())
    }

    // Clone the received token only when needed (audit: removed token cloning on a hot path).
    fn expect_tok(&mut self, val: &str) -> R<Tok> {
        self.expect(val)?;
        Ok(self.t[self.i - 1].clone())
    }

    fn bump(&mut self) {
        self.i += 1;
    }

    /// LG7-1 R-6a-11: a variant name in a declaration or after `Enum::`: an identifier, or one of the built-in
    /// constructor names `Ok`/`Err`/`Some`/`None` (keywords elsewhere; unqualified they keep their Result/Option meaning)
    fn variant_name(&mut self) -> R<Tok> {
        let t = self.peek(0);
        if t.kind == Kind::Kw && is_builtin_ctor(&t.val) {
            let mut v = self.next();
            v.kind = Kind::Id;
            return Ok(v);
        }
        self.ident()
    }

    fn ident(&mut self) -> R<Tok> {
        let t = self.peek(0);
        if t.kind == Kind::Op && t.val == "_" {
            return Err(self.reserved_name(&t.clone()));
        }
        if t.kind != Kind::Id {
            return Err(self.err(format!("expected identifier, found {}", t.repr()), "", None));
        }
        if t.val == "self" {
            // P9b: `self` (an identifier token only inside impl blocks) names the receiver, never a declared binding
            return Err(self.reserved_name(&t.clone()));
        }
        if self.consts.contains_key(&t.val)
            || self.scope.get(&t.val).is_some_and(GType::is_const_arg)
        {
            // P7: Rust reads a binder named like a constant as a pattern; a declared name never reuses a constant's.
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "const_shadow",
                format!(
                    "{} is a constant and cannot be declared again here",
                    repr_str(&t.val)
                ),
                "pick another name",
            ));
        }
        Ok(self.next())
    }

    /// P7: reads every `const NAME: T = expr;` item up front and evaluates them with a closed evaluator
    /// (literals, other constants, arithmetic and int-width casts), so uses anywhere in the file parse as literals.
    fn const_prepass(&mut self) -> R<Vec<ConstItem>> {
        let mut public = std::collections::HashSet::new();
        let mut decls: Vec<(Tok, String, Expr)> = Vec::new();
        let mut tables = Vec::new();
        let mut j = 0;
        while j < self.t.len() {
            if !(self.t[j].kind == Kind::Kw && self.t[j].val == "const") {
                j += 1;
                continue;
            }
            if j > 0 && matches!(self.t[j - 1].val.as_str(), "<" | ",") {
                j += 1;
                continue;
            }
            self.i = j + 1;
            let n = self.ident()?;
            if !n
                .val
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                || !is_upper(&n.val)
            {
                // Rust's const style; it also keeps constants apart from parameter and local names in the generated module
                return Err(PruvError::new(
                    "parse",
                    n.line,
                    n.col,
                    "const_name",
                    format!(
                        "constant {} must be written in upper case, e.g. MAX_LEN",
                        repr_str(&n.val)
                    ),
                    "rename it with capital letters, digits and _",
                ));
            }
            self.expect(":")?;
            if self.at("[", 0) {
                // Read tables after scalar evaluation, including forward references in lengths.
                tables.push((n, self.i, j > 0 && self.t[j - 1].val == "pub"));
                j = self.i;
                continue;
            }
            let mut tt = self.peek(0).clone();
            if self.closure_type_start() {
                return Err(crate::closures::position(tt.line, tt.col));
            }
            if self.at("crate", 0) || self.at_alias(0) {
                let g = self.type_g(false)?.0;
                tt.val = self.shape(g, tt.line, tt.col)?.to_key();
                tt.kind = Kind::Id;
            } else {
                self.bump();
            }
            let w = match tt.val.as_str() {
                ty if tt.kind == Kind::Id && (ty == "f64" || intwidth::of(ty).is_some()) => {
                    ty.to_string()
                }
                _ => {
                    return Err(PruvError::new(
                        "type",
                        tt.line,
                        tt.col,
                        "const_type",
                        format!(
                            "a constant has an integer width, char or f64 type, found {}",
                            tt.repr()
                        ),
                        "use an integer, char, f64 or fixed integer or str table",
                    ));
                }
            };
            self.expect("=")?;
            let v = self.expr()?;
            self.expect(";")?;
            if decls.iter().any(|d| d.0.val == n.val) {
                return Err(PruvError::new(
                    "parse",
                    n.line,
                    n.col,
                    "const_shadow",
                    format!("constant {} is declared twice", repr_str(&n.val)),
                    "remove one declaration",
                ));
            }
            if j > 0 && self.t[j - 1].val == "pub" {
                public.insert(n.val.clone());
            }
            decls.push((n, w, v));
            j = self.i;
        }
        self.i = 0;
        let mut ev = ConstEval {
            decls: &decls,
            vals: HashMap::new(),
            busy: Vec::new(),
        };
        let mut out = Vec::new();
        for k in 0..decls.len() {
            let v = ev.value_of(k)?;
            out.push(ConstItem {
                is_pub: public.contains(&decls[k].0.val),
                line: decls[k].0.line,
                col: decls[k].0.col,
                name: decls[k].0.val.clone(),
                ty: decls[k].1.clone(),
                value: v,
                cells: None,
            });
        }
        for c in &out {
            self.consts.insert(c.name.clone(), c.clone());
        }
        for (name, start, is_pub) in tables {
            if self.consts.contains_key(&name.val) {
                return Err(PruvError::new(
                    "parse",
                    name.line,
                    name.col,
                    "const_shadow",
                    format!("constant {} is declared twice", repr_str(&name.val)),
                    "remove one declaration",
                ));
            }
            self.i = start;
            self.fixed_ok = true;
            let (ty, _) = self.type_g(false)?;
            let (elem, len) = ty
                .fixed_parts()
                .filter(|(e, _)| **e == GType::str() || e.int_width().is_some_and(|w| !w.is_char()))
                .ok_or_else(|| {
                    PruvError::new(
                        "type",
                        name.line,
                        name.col,
                        "const_type",
                        "expected a fixed integer or str array",
                        "",
                    )
                })?;
            self.expect("=")?;
            let init = self.expr()?;
            self.expect(";")?;
            let call = match &init {
                Expr::Call(c) if is_array_lit(&c.name) => c,
                _ => {
                    return Err(ConstEval::fail(
                        &init,
                        "const_expr",
                        "expected an array literal".into(),
                        "",
                    ))
                }
            };
            let repeat = array_repeat_len(&call.name);
            if repeat.unwrap_or(call.args.len() as u64) != len {
                return Err(ConstEval::fail(
                    &init,
                    "fixed_array_length",
                    format!("expected {len} elements"),
                    "",
                ));
            }
            let mut cells = Vec::new();
            for arg in &call.args {
                cells.push(if let Some(w) = elem.int_width() {
                    ev.eval(arg, w)?.to_string()
                } else if let Expr::StrLit(s) = arg {
                    if s.empty {
                        return Err(ConstEval::fail(
                            arg,
                            "const_type",
                            "expected a string literal".into(),
                            "",
                        ));
                    }
                    String::from_utf8(s.value.clone()).expect("UTF-8 literal")
                } else {
                    return Err(ConstEval::fail(
                        arg,
                        "const_type",
                        "expected a string literal".into(),
                        "",
                    ));
                });
            }
            let item = ConstItem {
                is_pub,
                line: name.line,
                col: name.col,
                name: name.val,
                ty: ty.to_key(),
                value: String::new(),
                cells: Some(cells),
            };
            self.consts.insert(item.name.clone(), item.clone());
            out.push(item);
        }
        self.i = 0;
        Ok(out)
    }

    /// P9: collects every `[pub] type Name<P..> = T;` item (forward uses are allowed) before the constants are read,
    /// so a constant's type can be an alias; returns the aliases in file order for alias_validate.
    fn alias_collect(&mut self) -> R<Vec<String>> {
        let mut order = Vec::new();
        // the struct, enum and alias names of the file: an alias parameter must not shadow one
        let mut decl_names: Vec<String> = Vec::new();
        for k in 0..self.t.len().saturating_sub(1) {
            if self.t[k].kind == Kind::Kw
                && matches!(self.t[k].val.as_str(), "struct" | "enum" | "type")
                && self.t[k + 1].kind == Kind::Id
            {
                decl_names.push(self.t[k + 1].val.clone());
            }
        }
        let mut j = 0;
        while j < self.t.len() {
            if !(self.t[j].kind == Kind::Kw && self.t[j].val == "type")
                || j >= 2 && self.t[j - 2].val == "trusted" && self.t[j - 1].val == "rust"
            {
                j += 1;
                continue;
            }
            self.i = j + 1;
            let n = self.ident()?;
            if !is_upper(&n.val) {
                return Err(self.err(
                    "a type alias name starts with a capital letter",
                    "rename it, e.g. ParseResult",
                    Some(&n),
                ));
            }
            if crate::check::RESERVED_TYPE_NAMES.contains(&n.val.as_str()) {
                return Err(PruvError::new(
                    "type",
                    n.line,
                    n.col,
                    "reserved",
                    format!("{} is a builtin name", n.val),
                    "rename the alias",
                ));
            }
            let mut params: Vec<String> = Vec::new();
            if self.at("<", 0) {
                self.bump();
                loop {
                    let p = self.ident()?;
                    if !is_upper(&p.val) {
                        return Err(PruvError::new(
                            "type",
                            p.line,
                            p.col,
                            "type_parameter",
                            format!(
                                "type parameter {} must start with an upper-case letter",
                                p.val
                            ),
                            "rename it, e.g. T",
                        ));
                    }
                    if crate::check::RESERVED_TYPE_NAMES.contains(&p.val.as_str())
                        || decl_names.contains(&p.val)
                    {
                        return Err(PruvError::new(
                            "type",
                            p.line,
                            p.col,
                            "type_parameter",
                            format!(
                                "type parameter {} shadows a declared or built-in type",
                                p.val
                            ),
                            "rename the parameter",
                        ));
                    }
                    if params.contains(&p.val) {
                        return Err(self.err(
                            format!("type parameter {} is declared twice", repr_str(&p.val)),
                            "rename one",
                            Some(&p),
                        ));
                    }
                    params.push(p.val);
                    if self.at(",", 0) {
                        self.bump();
                        continue;
                    }
                    break;
                }
                self.expect(">")?;
            }
            self.expect("=")?;
            let rhs = self.i;
            if self.aliases.contains_key(&n.val) {
                return Err(PruvError::new(
                    "type",
                    n.line,
                    n.col,
                    "dup_type",
                    format!("type alias {} is declared twice", repr_str(&n.val)),
                    "remove one declaration",
                ));
            }
            order.push(n.val.clone());
            self.aliases.insert(
                n.val.clone(),
                AliasDef {
                    is_pub: j > 0 && self.t[j - 1].val == "pub",
                    tok: n,
                    params,
                    rhs,
                    key: Default::default(),
                    used: Default::default(),
                },
            );
            // skip to the closing `;` (a `;` inside `[T; N]` is nested)
            let mut depth = 0i64;
            let mut k = rhs;
            while k < self.t.len()
                && self.t[k].kind != Kind::Eof
                && !(depth == 0 && self.t[k].kind == Kind::Op && self.t[k].val == ";")
            {
                if self.t[k].kind == Kind::Op && self.t[k].val == "[" {
                    depth += 1;
                }
                if self.t[k].kind == Kind::Op && self.t[k].val == "]" {
                    depth -= 1;
                }
                k += 1;
            }
            j = k + 1;
        }
        self.i = 0;
        Ok(order)
    }

    /// P9: parses each alias right side once with its parameters bound to themselves (after the constants, which a
    /// fixed length may name), which reports bad types and alias cycles even for unused aliases.
    fn alias_validate(&mut self, order: Vec<String>) -> R<()> {
        // only uses from the program mark an alias used (for the Rust item): keep the constants' uses, drop the validation's
        let used_before: Vec<String> = self
            .aliases
            .iter()
            .filter(|(_, a)| a.used.get())
            .map(|(k, _)| k.clone())
            .collect();
        for name in order {
            let a = self.aliases[&name].clone();
            let scope: HashMap<String, GType> = a
                .params
                .iter()
                .enumerate()
                .map(|(i, p)| (p.clone(), mk_param(&format!("@alias {}", name), i, p)))
                .collect();
            let saved = std::mem::replace(&mut self.scope, scope);
            self.alias_busy.push(name.clone());
            self.alias_generic.push(!a.params.is_empty());
            self.i = a.rhs;
            self.fixed_ok = true;
            let (g, _) = self.type_g(false)?; // a refinement here is parse/refinement_position
            self.expect(";")?;
            // SD-LANG-32 (R-6v-1): every parameter appears on the right side, as hand Rust (E0091). A dropped
            // parameter would accept any argument at a use, including one that is not a valid type.
            // The check walks the parsed type, so a same-named const length or path segment does not count as a use.
            fn uses(g: &GType, owner: &str, i: usize) -> bool {
                (g.owner.as_deref() == Some(owner) && g.index == i)
                    || g.args.iter().any(|x| uses(x, owner, i))
            }
            let owner = format!("@alias {}", name);
            if let Some((_, p)) = a
                .params
                .iter()
                .enumerate()
                .find(|(i, _)| !uses(&g, &owner, *i))
            {
                return Err(PruvError::new(
                    "type",
                    a.tok.line,
                    a.tok.col,
                    "type_parameter",
                    format!(
                        "type parameter {} of alias {} is never used",
                        repr_str(p),
                        repr_str(&name)
                    ),
                    "remove the parameter or use it on the right side",
                ));
            }
            if crate::closures::closure_ty(&g.to_key()) {
                return Err(crate::closures::position(a.tok.line, a.tok.col));
            }
            self.alias_busy.pop();
            self.alias_generic.pop();
            self.scope = saved;
            *self.aliases[&name].key.borrow_mut() = g.to_key();
        }
        for (k, a) in self.aliases.iter() {
            a.used.set(used_before.contains(k));
        }
        self.i = 0;
        self.fixed_ok = false;
        Ok(())
    }

    /// P9: whether the token at offset k names a type alias (not shadowed by a type parameter).
    fn at_alias(&self, k: usize) -> bool {
        let t = self.peek(k);
        t.kind == Kind::Id && self.aliases.contains_key(&t.val) && !self.scope.contains_key(&t.val)
    }

    /// P9: a use of alias `n` (the name is read; optional `<args>` follow): the right side with the arguments bound.
    fn alias_use(&mut self, n: &Tok, fixed_ok: bool) -> R<GType> {
        let a = self.aliases[&n.val].clone();
        self.aliases[&n.val].used.set(true);
        let args = if self.at("<", 0) {
            self.bump();
            self.type_arg_list(false)?
        } else {
            Vec::new()
        };
        if args.len() != a.params.len() {
            return Err(PruvError::new(
                "type",
                n.line,
                n.col,
                "type_arity",
                format!(
                    "type alias {} takes {} type argument(s), found {}",
                    repr_str(&n.val),
                    a.params.len(),
                    args.len()
                ),
                "pass one type argument per alias parameter",
            ));
        }
        if self.alias_busy.contains(&n.val) {
            let mut path = self.alias_busy.clone();
            path.push(n.val.clone());
            return Err(PruvError::new(
                "type",
                a.tok.line,
                a.tok.col,
                "alias_cycle",
                format!(
                    "type alias {} refers to itself ({})",
                    repr_str(&n.val),
                    path.join(" -> ")
                ),
                "a type alias names an existing type; use a struct or enum for a recursive type",
            ));
        }
        let scope: HashMap<String, GType> = a.params.iter().cloned().zip(args).collect();
        let saved = std::mem::replace(&mut self.scope, scope);
        let save_i = self.i;
        let generic = match self.alias_generic.last() {
            Some(g) if !self.alias_busy.is_empty() => *g,
            _ => !saved.is_empty(),
        };
        self.alias_busy.push(n.val.clone());
        self.alias_generic.push(generic);
        self.i = a.rhs;
        self.fixed_ok = fixed_ok;
        let (g, _) = self.type_g(false)?;
        self.alias_busy.pop();
        self.alias_generic.pop();
        self.i = save_i;
        self.scope = saved;
        Ok(g)
    }

    /// P7-1: the length of `[T; N]` / `[x; N]` after the `;`: a closed constant expression, computed in its own
    /// width (an untyped literal expression in i64), then taken as a nonnegative length.
    fn fixed_len(&mut self) -> R<GType> {
        if let Some(n) = self
            .scope
            .get(&self.peek(0).val)
            .filter(|n| n.is_const_arg())
            .cloned()
        {
            self.bump();
            if !self.at("]", 0) {
                let t = self.peek(0);
                return Err(self.generic_syntax(
                    t,
                    "a const parameter must be the whole array length",
                    "write a bare length parameter",
                ));
            }
            return Ok(n);
        }
        let e = self.expr()?;
        if is_bool_shaped(&e) {
            return Err(PruvError::new(
                "type",
                e.line(),
                e.col(),
                "const_type",
                "an array length is an integer, found bool",
                "write an integer constant expression",
            ));
        }
        let mut ev = ConstEval {
            decls: &[],
            vals: HashMap::new(),
            busy: Vec::new(),
        };
        let w = ev.ty_of(&e).unwrap_or(&intwidth::I64);
        if w.is_char() {
            return Err(PruvError::new(
                "type",
                e.line(),
                e.col(),
                "const_type",
                "an array length is an integer, found char",
                "write an integer constant expression",
            ));
        }
        let v = ev.eval(&e, w)?;
        if v < 0 {
            return Err(PruvError::new(
                "type",
                e.line(),
                e.col(),
                "fixed_array_length",
                format!("an array length must be >= 0, found {}", v),
                "write a nonnegative length",
            ));
        }
        u64::try_from(v).map(GType::const_arg).map_err(|_| {
            PruvError::new(
                "type",
                e.line(),
                e.col(),
                "fixed_array_length",
                "the array length is too large",
                "",
            )
        })
    }

    /// Parse a fixed array and check the size when its length is concrete.
    fn fixed_array_type(&mut self, open: &Tok, e: &Tok, fixed_ok: bool) -> R<GType> {
        let elem = if let Some(t) = self.scope.get(&e.val).filter(|t| !t.is_const_arg()) {
            t.clone()
        } else if e.val.starts_with("crate::")
            || (is_upper(&e.val)
                && e.val != "String"
                && !crate::check::RESERVED_TYPE_NAMES.contains(&e.val.as_str()))
            || matches!(e.val.as_str(), "bool" | "str" | "f64")
            || intwidth::of(&e.val).is_some()
        {
            GType::new(&e.val, Vec::new())
        } else {
            return Err(fixed_element(e.line, e.col, &e.val));
        };
        self.fixed_array_tail(open, e, elem, fixed_ok)
    }

    fn fixed_array_tail(&mut self, open: &Tok, e: &Tok, elem: GType, fixed_ok: bool) -> R<GType> {
        self.expect(";")?;
        let n = self.fixed_len()?;
        self.expect("]")?;
        if !fixed_ok {
            return Err(PruvError::new("type", open.line, open.col, "fixed_array_position",
                "a fixed-length array is a local, parameter, result or field of a non-generic struct or enum variant only for now: not a field of a generic type, tuple component, type argument, nested array or `ref` (parity row P7-8)",
                "keep the array in a let, a parameter, a result or a field of a non-generic struct or enum"));
        }
        if let Some(k) = n.const_value() {
            if elem.owner.is_some() {
                return Err(fixed_element(e.line, e.col, &e.val));
            }
            if !elem.name.starts_with("crate::") {
                fixed_size(open.line, open.col, &elem, k)?;
            }
        }
        Ok(GType::fixed_with_len(elem, n))
    }

    /// A field name after `.`: an identifier, or a tuple index `0`, `1`, .. (P6).
    fn field_ident(&mut self) -> R<Tok> {
        let t = self.peek(0).clone();
        if t.kind == Kind::Int {
            if t.end - t.col != t.val.len() as i64 {
                return Err(PruvError::new(
                    "parse",
                    t.line,
                    t.col,
                    "tuple_index",
                    "a tuple index is a plain decimal number",
                    "write t.0, t.1, ..",
                ));
            }
            return Ok(self.next());
        }
        self.ident()
    }

    /// A variant binder of a pattern: a name, or (P8) a tuple pattern bound to a fresh `pruv_tup_d<N>` temporary
    /// the checker destructures.
    fn arm_binder(&mut self, binders: &mut Vec<String>, pats: &mut Vec<Option<TuplePat>>) -> R<()> {
        if let Some(p) = self.sub_pattern()? {
            binders.push(p.encode());
            pats.push(None);
            return Ok(());
        }
        if self.at("(", 0) {
            let pat = self.tuple_pat()?;
            binders.push(format!("pruv_tup_d{}", self.tup_tmp));
            self.tup_tmp += 1;
            pats.push(Some(pat));
        } else {
            binders.push(self.ident()?.val);
            pats.push(None);
        }
        Ok(())
    }

    /// The `(b0, b1, ..)` binder list of a variant pattern.
    fn arm_binders(&mut self, what: &str) -> R<(Vec<String>, Vec<Option<TuplePat>>)> {
        let (mut binders, mut pats) = (Vec::new(), Vec::new());
        if self.at("(", 0) {
            let lp = self.next();
            if self.at(")", 0) {
                return Err(self.err(
                    "a pattern lists one name per field; a variant without fields has no parentheses",
                    format!("write `{} =>`", what),
                    Some(&lp),
                ));
            }
            loop {
                self.arm_binder(&mut binders, &mut pats)?;
                if !self.at(",", 0) {
                    break;
                }
                self.bump();
            }
            self.expect(")")?;
        }
        if pats.iter().all(Option::is_none) {
            pats.clear();
        }
        Ok((binders, pats))
    }

    /// P9a-6: a binder slot that is not a name or a tuple pattern: `_`, an integer or `bool` literal, or a nested
    /// variant pattern (`Halt::Done`, `Some(0)`, `Ok(x)`), encoded as a `SubPat` slot. `None` for a name or tuple.
    fn sub_pattern(&mut self) -> R<Option<crate::ast::SubPat>> {
        use crate::ast::SubPat;
        let t = self.peek(0).clone();
        if t.kind == Kind::Id && self.at("@", 1) {
            // P9a-7: `name @ p` binds the payload and tests it against the sub-pattern `p`
            self.ident()?;
            self.bump();
            let Some(p) = self.sub_pattern()? else {
                let n = self.peek(0).clone();
                return Err(PruvError::new(
                    "parse",
                    n.line,
                    n.col,
                    "at_pattern",
                    "`name @` is followed by a `_`, literal or variant pattern",
                    "write `x @ Some(_)`, `x @ 0` or just the name",
                ));
            };
            return Ok(Some(SubPat::At(t.val.clone(), Box::new(p))));
        }
        if t.kind == Kind::Op && t.val == "_" {
            self.bump();
            return Ok(Some(SubPat::Wild));
        }
        if t.kind == Kind::Int {
            self.bump();
            return Ok(Some(SubPat::Int(t.val.clone())));
        }
        if t.kind == Kind::Op && t.val == "-" && self.peek(1).kind == Kind::Int {
            self.bump();
            let n = self.next();
            // folded like a negative expression literal, so `-0` is `0` (Rust has no `-0u8`)
            return Ok(Some(SubPat::Int(negate(&n.val))));
        }
        if self.at("true", 0) || self.at("false", 0) {
            self.bump();
            return Ok(Some(SubPat::Bool(t.val == "true")));
        }
        let nested = self.at("crate", 0)
            || (t.kind == Kind::Id && self.at("::", 1))
            || (t.kind != Kind::Int && matches!(t.val.as_str(), "Some" | "None" | "Ok" | "Err"));
        if !nested {
            return Ok(None);
        }
        let arm = self.arm_pattern()?;
        if !arm.pats.is_empty() {
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "value_match_pattern",
                "a tuple pattern inside a nested variant pattern is not supported yet",
                "bind the payload to a name and destructure it in the arm",
            ));
        }
        if arm.ctor == "_" {
            return Ok(Some(SubPat::Wild));
        }
        Ok(Some(SubPat::Variant(
            arm.enum_name,
            arm.ctor,
            arm.binders.iter().map(|b| SubPat::decode(b)).collect(),
        )))
    }

    /// P9a-7: the pattern of `if let`, `let else` or `while let`: the patterns of a `match` arm (variant, `_`,
    /// literal, nested, slice), with `|` alternatives; each alternative is one arm of the expanded match.
    fn let_arms(&mut self) -> R<Vec<MatchArm>> {
        self.arm_alts()
    }

    /// One pattern of a match arm: a top-level tuple `(a, b)`, a slice pattern or a variant/`_`/literal pattern.
    fn one_arm_pat(&mut self) -> R<MatchArm> {
        if self.at("(", 0) {
            // Refutable components use the same binder-slot encoding as enum payloads.
            // Keep the original destructuring representation for an ordinary tuple of names.
            let mut depth = 0;
            let refutable = self.t[self.i..]
                .iter()
                .take_while(|t| {
                    if t.val == "(" {
                        depth += 1;
                    }
                    if t.val == ")" {
                        depth -= 1;
                    }
                    depth > 0
                })
                .any(|t| {
                    t.kind == Kind::Int
                        || matches!(
                            t.val.as_str(),
                            "true" | "false" | "::" | "Some" | "None" | "Ok" | "Err" | "@"
                        )
                });
            if refutable {
                let ct = self.peek(0).clone();
                let (binders, pats) = self.arm_binders("tuple")?;
                if !(2..=crate::gtype::TUPLE_MAX_ARITY).contains(&binders.len()) {
                    return Err(PruvError::new(
                        "parse",
                        ct.line,
                        ct.col,
                        "tuple_arity",
                        "a tuple pattern has 2 to 8 components",
                        "write a pattern for each component",
                    ));
                }
                return Ok(MatchArm {
                    line: ct.line,
                    col: ct.col,
                    enum_name: None,
                    ctor: "@product".into(),
                    binders,
                    pats,
                    body: Vec::new(),
                    pat_lets: 0,
                });
            }
            // P8: `(a, b) =>` destructures a tuple scrutinee; the checker (Checker::block) turns the single-arm match
            // into the destructuring lets
            let ct = self.peek(0).clone();
            let (mut binders, mut pats) = (Vec::new(), Vec::new());
            self.arm_binder(&mut binders, &mut pats)?;
            return Ok(MatchArm {
                line: ct.line,
                col: ct.col,
                enum_name: None,
                ctor: "()".to_string(),
                binders,
                body: Vec::new(),
                pats,
                pat_lets: 0,
            });
        }
        if self.at("[", 0) {
            return self.slice_arm();
        }
        if self.peek(0).kind == Kind::Id && self.at("@", 1) && !self.at("..", 2) {
            // P9a-7: `@` binds a payload; the whole scrutinee is already a name or is bound with a `let`
            let t = self.peek(0).clone();
            return Err(PruvError::new("parse", t.line, t.col, "at_pattern",
                "a `name @` binding applies to a payload sub-pattern, not to the whole matched value",
                "bind the matched value with a let and match the name"));
        }
        self.arm_pattern()
    }

    /// P9a-7: an optional match guard `if cond` between the patterns and `=>`.
    fn arm_guard(&mut self) -> R<Option<Expr>> {
        if !self.at("if", 0) {
            return Ok(None);
        }
        self.bump();
        Ok(Some(self.expr()?))
    }

    /// P9a-8: `|` inside a payload (`Err(A | B)`, `Some(Some(1 | 2) | None)`) is distributed over the pattern before it is
    /// parsed: the token stream of the arm pattern (up to `=>`, a guard `if` or the `=` of a let form) is rewritten
    /// into top-level alternatives (`Err(A) | Err(B)`), which arm_alts then parses as written. The tokens keep
    /// their source positions, so a name mismatch is `parse/or_pattern` at the inner `|`.
    fn distribute_payload_or(&mut self) -> R<()> {
        const MAX_ALTS: usize = 64;
        let start = self.i;
        loop {
            // the end of the pattern and its top-level alternatives
            let (mut end, mut depth) = (start, 0i64);
            let mut tops = vec![start];
            // the shallowest inner `|` first, so `Some(Some(1 | 2) | None)` does not copy `None` per inner alternative
            let mut inner: Option<(usize, i64)> = None;
            while end < self.t.len() {
                let t = &self.t[end];
                let op = t.kind == Kind::Op || t.kind == Kind::Kw;
                if op && matches!(t.val.as_str(), "(" | "[" | "{") {
                    depth += 1;
                } else if op && matches!(t.val.as_str(), ")" | "]" | "}") {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                } else if depth == 0 && op && matches!(t.val.as_str(), "=>" | "if" | "=" | ";") {
                    break;
                } else if op && t.val == "|" {
                    if depth == 0 {
                        tops.push(end + 1);
                    } else if inner.is_none_or(|(_, d)| depth < d) {
                        inner = Some((end, depth));
                    }
                } else if t.kind == Kind::Eof {
                    break;
                }
                end += 1;
            }
            let Some((bar, _)) = inner else { return Ok(()) };
            // the element around `bar`: between the nearest `(`/`,` before and `,`/`)` after, at bar's depth
            let (mut lo, mut d) = (bar, 0i64);
            while lo > start {
                let t = &self.t[lo - 1];
                let op = t.kind == Kind::Op || t.kind == Kind::Kw;
                if op && matches!(t.val.as_str(), ")" | "]" | "}") {
                    d += 1;
                } else if op && matches!(t.val.as_str(), "(" | "[" | "{") {
                    if d == 0 {
                        break;
                    }
                    d -= 1;
                } else if d == 0 && op && t.val == "," {
                    break;
                }
                lo -= 1;
            }
            if lo == start
                || !(self.t[lo - 1].val == "(" || self.t[lo - 1].val == ",")
                || self.enclosing_open(lo) != Some("(")
            {
                // `|` inside a slice pattern or a block: left to the parser's own error
                return Ok(());
            }
            let (mut hi, mut d) = (bar, 0i64);
            let mut cuts = vec![lo];
            while hi < end {
                let t = &self.t[hi];
                let op = t.kind == Kind::Op || t.kind == Kind::Kw;
                if op && matches!(t.val.as_str(), "(" | "[" | "{") {
                    d += 1;
                } else if op && matches!(t.val.as_str(), ")" | "]" | "}") {
                    if d == 0 {
                        break;
                    }
                    d -= 1;
                } else if d == 0 && op && t.val == "," {
                    break;
                }
                hi += 1;
            }
            // the `|`s of the element at its own depth
            let mut d = 0i64;
            for k in lo..hi {
                let t = &self.t[k];
                let op = t.kind == Kind::Op || t.kind == Kind::Kw;
                if op && matches!(t.val.as_str(), "(" | "[" | "{") {
                    d += 1;
                } else if op && matches!(t.val.as_str(), ")" | "]" | "}") {
                    d -= 1;
                } else if d == 0 && op && t.val == "|" {
                    cuts.push(k + 1);
                }
            }
            cuts.push(hi + 1);
            // the top-level alternative holding the element
            let a0 = *tops
                .iter()
                .filter(|&&s| s <= lo)
                .max()
                .expect("the first alternative starts the pattern");
            let a1 = tops
                .iter()
                .filter(|&&s| s > lo)
                .min()
                .map(|s| s - 1)
                .unwrap_or(end);
            let bar_tok = self.t[bar].clone();
            let mut rep: Vec<Tok> = Vec::new();
            for (n, w) in cuts.windows(2).enumerate() {
                if n > 0 {
                    rep.push(bar_tok.clone());
                }
                rep.extend_from_slice(&self.t[a0..lo]);
                rep.extend_from_slice(&self.t[w[0]..w[1] - 1]);
                rep.extend_from_slice(&self.t[hi..a1]);
            }
            self.t.splice(a0..a1, rep);
            // every round adds at least one top-level alternative, so the bound also ends the loop
            if tops.len() - 1 + (cuts.len() - 1) > MAX_ALTS {
                return Err(PruvError::new(
                    "parse",
                    bar_tok.line,
                    bar_tok.col,
                    "or_pattern",
                    format!(
                        "an or-pattern expands to more than {} alternatives",
                        MAX_ALTS
                    ),
                    "split the arm into several arms",
                ));
            }
        }
    }

    /// The opening bracket that encloses token `k` (the nearest unmatched one before it).
    fn enclosing_open(&self, k: usize) -> Option<&'static str> {
        let mut d = 0i64;
        let mut j = k;
        while j > 0 {
            j -= 1;
            let t = &self.t[j];
            if !(t.kind == Kind::Op || t.kind == Kind::Kw) {
                continue;
            }
            match t.val.as_str() {
                ")" | "]" | "}" => d += 1,
                "(" | "[" | "{" => {
                    if d == 0 {
                        return Some(match t.val.as_str() {
                            "(" => "(",
                            "[" => "[",
                            _ => "{",
                        });
                    }
                    d -= 1;
                }
                _ => {}
            }
        }
        None
    }

    /// P9a-7: `P1 | P2 | ..`: the alternatives of one arm, each an arm of its own that gets a copy of the body.
    /// Every alternative binds the same names (`parse/or_pattern`).
    fn arm_alts(&mut self) -> R<Vec<MatchArm>> {
        self.distribute_payload_or()?;
        let mut alts = vec![self.one_arm_pat()?];
        while self.at("|", 0) {
            let bar = self.next();
            let a = self.one_arm_pat()?;
            if arm_names(&a) != arm_names(&alts[0]) {
                return Err(PruvError::new(
                    "parse",
                    bar.line,
                    bar.col,
                    "or_pattern",
                    "every alternative of an or-pattern binds the same names",
                    "bind the same names in each alternative, or write separate arms",
                ));
            }
            alts.push(a);
        }
        Ok(alts)
    }

    /// One variant pattern of a match arm, `if let` or `let else`, without its body: `crate::m::E::V(..)`,
    /// `E::V(..)`, `Some(x)`, `None`, `Ok(x)`, `Ok(())` or `Err(e)`; a binder may be a tuple pattern (P8).
    fn arm_pattern(&mut self) -> R<MatchArm> {
        let arm =
            |ct: &Tok,
             enum_name: Option<String>,
             ctor: String,
             (binders, pats): (Vec<String>, Vec<Option<TuplePat>>)| MatchArm {
                line: ct.line,
                col: ct.col,
                enum_name,
                ctor,
                binders,
                body: Vec::new(),
                pats,
                pat_lets: 0,
            };
        if self.at("crate", 0) {
            // G4: `crate::m::Enum::Variant(x) =>`; the last segment is the variant
            let (ct, segs) = self.crate_path(false)?;
            if segs.len() < 2 {
                return Err(self.path_syntax(
                    &ct,
                    "a variant pattern is written crate::module::Enum::Variant",
                ));
            }
            let enum_path = format!("crate::{}", segs[..segs.len() - 1].join("::"));
            let variant = segs[segs.len() - 1].clone();
            let bs = self.arm_binders(&format!("{}::{}", enum_path, variant))?;
            return Ok(arm(&ct, Some(enum_path), variant, bs));
        }
        if self.at("_", 0) && self.peek(0).kind == Kind::Op {
            // P9a-6: the wildcard arm `_ =>`
            let ct = self.next();
            return Ok(arm(&ct, None, "_".to_string(), (Vec::new(), Vec::new())));
        }
        let lt = self.peek(0).clone();
        if lt.kind == Kind::Str {
            self.bump();
            return Ok(arm(
                &lt,
                None,
                SubPat::Str(decode_str_lit(&lt.val)).encode(),
                (Vec::new(), Vec::new()),
            ));
        }
        if lt.kind == Kind::Int
            || (lt.kind == Kind::Op && lt.val == "-" && self.peek(1).kind == Kind::Int)
            || self.at("true", 0)
            || self.at("false", 0)
        {
            // P9a-6 (row VP): a literal arm `0 =>`, `-1 =>`, `true =>` over an integer or `bool` scrutinee; the ctor
            // holds the encoded literal (`#0`) and the checker lowers the match to one `if` chain
            let mut lit = self.sub_pattern()?.expect("a literal sub-pattern");
            if let SubPat::Int(lo) = &lit {
                if self.at("..", 0) {
                    self.bump();
                    self.expect("=")?;
                    let end = self.peek(0).clone();
                    if end.kind != Kind::Int && !(self.at("-", 0) && self.peek(1).kind == Kind::Int)
                    {
                        return Err(PruvError::new(
                            "parse",
                            end.line,
                            end.col,
                            "syntax",
                            "expected an integer literal after `..=`",
                            "",
                        ));
                    }
                    let Some(SubPat::Int(hi)) = self.sub_pattern()? else {
                        unreachable!()
                    };
                    lit = SubPat::Range(lo.clone(), hi);
                }
            }
            return Ok(arm(&lt, None, lit.encode(), (Vec::new(), Vec::new())));
        }
        let ct = self.next();
        if ct.kind == Kind::Id {
            self.skip_self_targs();
        }
        if ct.kind == Kind::Id && self.at("::", 0) {
            self.bump();
            let vt = self.variant_name()?;
            let bs = self.arm_binders(&format!("{}::{}", ct.val, vt.val))?;
            return Ok(arm(&ct, Some(ct.val.clone()), vt.val, bs));
        }
        let is_ctor =
            ct.kind != Kind::Int && matches!(ct.val.as_str(), "Some" | "None" | "Ok" | "Err");
        if !is_ctor {
            return Err(self.err(
                "match arm must be Some(x), None, Ok(x), Err(x) or Enum::Variant(...)",
                "",
                Some(&ct),
            ));
        }
        let (mut binders, mut pats) = (Vec::new(), Vec::new());
        if ct.val == "Ok" && self.at("(", 0) && self.at("(", 1) && self.at(")", 2) {
            // LB8 R-6g7-1: `Ok(())` binds nothing
            self.bump();
            self.bump();
            self.bump();
            self.expect(")")?;
        } else if ct.val != "None" {
            self.expect("(")?;
            self.arm_binder(&mut binders, &mut pats)?;
            self.expect(")")?;
        }
        if pats.iter().all(Option::is_none) {
            pats.clear();
        }
        Ok(arm(&ct, None, ct.val.clone(), (binders, pats)))
    }

    /// P8b: a slice pattern arm `[]`, `[a, _, b]`, `[a, ..]`, `[a, tail @ ..]` or `[..]`. The prefix binders are
    /// `binders` (`_` skips an element); the shape is in `ctor`: `[]` for an exact length, `[..]` for an unnamed rest
    /// and `[..name]` for a named rest (see `check::slice_arm_shape`). A rest that is not last is
    /// parse/slice_pattern_rest.
    fn slice_arm(&mut self) -> R<MatchArm> {
        let open = self.next();
        let mut binders = Vec::new();
        let mut rest: Option<String> = None;
        let mut has_rest = false;
        while !self.at("]", 0) {
            if has_rest {
                let t = self.peek(0).clone();
                return Err(PruvError::new(
                    "parse",
                    t.line,
                    t.col,
                    "slice_pattern_rest",
                    "a slice pattern has at most one rest `..`, and it is the last element",
                    "match the prefix and bind the remainder with `name @ ..` at the end",
                ));
            }
            if self.at("..", 0) {
                self.bump();
                has_rest = true;
            } else if self.at("_", 0) && self.peek(0).kind == Kind::Op {
                self.bump();
                binders.push("_".to_string());
            } else {
                let n = self.ident()?;
                if self.at("@", 0) {
                    self.bump();
                    self.expect("..")?;
                    has_rest = true;
                    rest = Some(n.val);
                } else {
                    binders.push(n.val);
                }
            }
            if !self.at(",", 0) {
                break;
            }
            self.bump();
        }
        self.expect("]")?;
        let ctor = match (has_rest, rest) {
            (false, _) => "[]".to_string(),
            (true, None) => "[..]".to_string(),
            (true, Some(n)) => format!("[..{}]", n),
        };
        Ok(MatchArm {
            line: open.line,
            col: open.col,
            enum_name: None,
            ctor,
            binders,
            body: Vec::new(),
            pats: Vec::new(),
            pat_lets: 0,
        })
    }

    /// P6: the tuple type with these components; registers its synthetic struct.
    fn tuple_type(&mut self, open: &Tok, comps: Vec<GType>) -> R<GType> {
        if comps.len() < 2 || comps.len() > crate::gtype::TUPLE_MAX_ARITY {
            return Err(PruvError::new(
                "parse",
                open.line,
                open.col,
                "tuple_arity",
                format!(
                    "a tuple type has 2 to {} components, found {}",
                    crate::gtype::TUPLE_MAX_ARITY,
                    comps.len()
                ),
                "write (A, B) up to 8 components; a single type needs no parentheses",
            ));
        }
        // P9: inside an alias right side the scope holds the alias arguments; only a type parameter among them counts
        let generic = if self.alias_busy.is_empty() {
            !self.scope.is_empty()
        } else {
            self.alias_generic.last() == Some(&true)
        };
        if generic {
            return Err(PruvError::new(
                "parse",
                open.line,
                open.col,
                "tuple_generic",
                "tuple types are not available inside a generic declaration",
                "declare a named generic struct, or use the tuple in a non-generic function",
            ));
        }
        for c in &comps {
            if c == &GType::unit()
                || c.name == "@ref"
                || c.view_base().is_some()
                || c.view_payload().is_some()
            {
                return Err(PruvError::new("parse", open.line, open.col, "tuple_component",
                    format!("{} cannot be a tuple component", crate::gtype::format_type(c)),
                    "tuple components are scalars, structs, enums and owned values; use a named struct for views"));
            }
        }
        let name = crate::gtype::tuple_name(&comps);
        if !self.tuples.iter().any(|t| t.0 == name) {
            self.tuples.push((name.clone(), comps, open.line, open.col));
        }
        Ok(GType::new(&name, Vec::new()))
    }

    /// P6 destructuring pattern: `_`, `[mut] name` or `(p0, p1, ..)`.
    fn tuple_pat(&mut self) -> R<TuplePat> {
        if self.at("_", 0) && self.peek(0).kind == Kind::Op {
            self.bump();
            return Ok(TuplePat::Wild);
        }
        if self.at("(", 0) {
            let open = self.next();
            let mut ps = Vec::new();
            loop {
                ps.push(self.tuple_pat()?);
                if self.at(",", 0) {
                    self.bump();
                    if self.at(")", 0) {
                        break;
                    }
                    continue;
                }
                break;
            }
            self.expect(")")?;
            if ps.len() < 2 || ps.len() > crate::gtype::TUPLE_MAX_ARITY {
                return Err(PruvError::new(
                    "parse",
                    open.line,
                    open.col,
                    "tuple_arity",
                    format!(
                        "a tuple pattern has 2 to {} components, found {}",
                        crate::gtype::TUPLE_MAX_ARITY,
                        ps.len()
                    ),
                    "write let (a, b) = e;",
                ));
            }
            return Ok(TuplePat::Tuple(open.line, open.col, ps));
        }
        let mut mutable = false;
        if self.at("mut", 0) {
            self.bump();
            mutable = true;
        }
        let n = self.ident()?;
        Ok(TuplePat::Bind(n.line, n.col, n.val, mutable))
    }

    /// The component types of the lets `lower_pat` emits for `pats` matched against tuple type `g`, in the same order.
    fn type_pat(g: &GType, pats: &[TuplePat], line: i64, col: i64, out: &mut Vec<String>) -> R<()> {
        let comps = if g.args.is_empty() {
            crate::gtype::tuple_components(&g.name)
        } else {
            None
        };
        let Some(comps) = comps else {
            return Err(PruvError::new(
                "parse",
                line,
                col,
                "tuple_pattern_type",
                format!(
                    "a tuple pattern needs a tuple type, found {}",
                    crate::gtype::format_type(g)
                ),
                "annotate the let with the tuple type (A, B)",
            ));
        };
        if comps.len() != pats.len() {
            return Err(PruvError::new(
                "parse",
                line,
                col,
                "tuple_pattern_type",
                format!(
                    "the pattern has {} components but {} has {}",
                    pats.len(),
                    crate::gtype::format_type(g),
                    comps.len()
                ),
                "write one binder or `_` per component",
            ));
        }
        for (p, k) in pats.iter().zip(comps.iter()) {
            match p {
                TuplePat::Wild => {}
                TuplePat::Bind(..) => out.push(k.clone()),
                TuplePat::Tuple(l, c, inner) => {
                    out.push(k.clone());
                    Self::type_pat(&GType::from_key(k), inner, *l, *c, out)?;
                }
            }
        }
        Ok(())
    }

    /// Lowers a destructuring pattern bound to `tmp` into field lets (pushed onto `self.pending`).
    fn lower_pat(&mut self, tmp: &str, pats: Vec<TuplePat>, line: i64, col: i64) {
        for (i, p) in pats.into_iter().enumerate() {
            let read = |l: i64, c: i64| {
                Expr::FieldAccess(FieldAccess {
                    line: l,
                    col: c,
                    base: Box::new(Expr::Var(Var {
                        line: l,
                        col: c,
                        name: tmp.to_string(),
                        ty: None,
                    })),
                    field: i.to_string(),
                    ty: None,
                })
            };
            match p {
                TuplePat::Wild => {}
                TuplePat::Bind(l, c, name, mutable) => {
                    self.pending.push(Stmt::Let(Let {
                        ghost: false,
                        borrowed: false,
                        line: l,
                        col: c,
                        name,
                        mutable,
                        ty: String::new(),
                        value: read(l, c),
                        refine: None,
                    }));
                }
                TuplePat::Tuple(l, c, inner) => {
                    let t = format!("pruv_tup_d{}", self.tup_tmp);
                    self.tup_tmp += 1;
                    self.pending.push(Stmt::Let(Let {
                        ghost: false,
                        borrowed: false,
                        line: l,
                        col: c,
                        name: t.clone(),
                        mutable: false,
                        ty: String::new(),
                        value: read(l, c),
                        refine: None,
                    }));
                    self.lower_pat(&t, inner, line, col);
                }
            }
        }
    }

    // ---- program ----
    /// P9b pre-pass: (owner, fn name) of every `impl Owner { fn name .. }` of the file.
    fn impl_collect(&mut self) {
        let t = &self.t;
        let mut i = 0;
        while i < t.len() {
            // P9b-3: also `impl<T, ..> Name<T, ..> {`
            let skip_angles = |mut j: usize| -> usize {
                if j < t.len() && t[j].kind == Kind::Op && t[j].val == "<" {
                    let mut d = 0i64;
                    while j < t.len() {
                        match (t[j].kind, t[j].val.as_str()) {
                            (Kind::Op, "<") => d += 1,
                            (Kind::Op, ">") => d -= 1,
                            (Kind::Op, ">>") => d -= 2,
                            (Kind::Op, "{") | (Kind::Op, ";") | (Kind::Eof, _) => return j,
                            _ => {}
                        }
                        j += 1;
                        if d <= 0 {
                            break;
                        }
                    }
                }
                j
            };
            let name_at = if t[i].kind == Kind::Kw && t[i].val == "impl" {
                skip_angles(i + 1)
            } else {
                0
            };
            let brace_at = if name_at > 0 && name_at < t.len() && t[name_at].kind == Kind::Id {
                skip_angles(name_at + 1)
            } else {
                0
            };
            if brace_at > 0
                && brace_at < t.len()
                && t[brace_at].kind == Kind::Op
                && t[brace_at].val == "{"
            {
                let owner = t[name_at].val.clone();
                // the block's parameters: identifiers right after `<` or `,` of `impl<..>` (not bound names)
                let n = (i + 2..name_at)
                    .filter(|&k| {
                        t[k].kind == Kind::Id
                            && t[k - 1].kind == Kind::Op
                            && (t[k - 1].val == "<" || t[k - 1].val == ",")
                    })
                    .count();
                self.impl_arity.insert(owner.clone(), n);
                let mut depth = 0i64;
                let mut j = brace_at;
                while j < t.len() {
                    if t[j].kind == Kind::Op && t[j].val == "{" {
                        depth += 1;
                    } else if t[j].kind == Kind::Op && t[j].val == "}" {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    } else if depth == 1
                        && t[j].kind == Kind::Kw
                        && t[j].val == "fn"
                        && j + 1 < t.len()
                        && t[j + 1].kind == Kind::Id
                    {
                        self.impl_fns.insert((owner.clone(), t[j + 1].val.clone()));
                    }
                    j += 1;
                }
                i = j;
            }
            i += 1;
        }
    }

    fn impl_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "impl_syntax", msg, fix)
    }

    /// P9b: `impl Owner { fn .. }`; every function becomes the free function `Owner__name` (recorded in `methods`).
    fn impl_block(&mut self, p: &mut Program) -> R<()> {
        let it = self.next();
        // P9b-3: `impl<T, ..> Name<T, ..>`: the parameters are those of the type, in order, each written once
        let tparams = if self.at("<", 0) {
            self.type_params("impl")?
        } else {
            Vec::new()
        };
        self.scope = HashMap::new();
        let ot = self.peek(0).clone();
        if ot.kind != Kind::Id {
            return Err(self.impl_syntax(
                &ot,
                "expected the type name after `impl`",
                "write `impl Name { fn .. }`",
            ));
        }
        self.bump();
        if !tparams.is_empty() {
            let want = tparams
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let fix = format!("write `impl<{want}> {}<{want}> {{ fn .. }}`", ot.val);
            if !self.at("<", 0) {
                let t = self.peek(0).clone();
                return Err(self.impl_syntax(
                    &t,
                    "a generic impl block names the type with its parameters",
                    &fix,
                ));
            }
            self.bump();
            for (k, tp) in tparams.iter().enumerate() {
                let a = self.peek(0).clone();
                if a.kind != Kind::Id || a.val != tp.name {
                    return Err(self.impl_syntax(&a, "the type arguments of a generic impl block are its parameters, in order (no specialized impls)", &fix));
                }
                self.bump();
                let sep = if k + 1 == tparams.len() { ">" } else { "," };
                if !self.at(sep, 0) {
                    let t = self.peek(0).clone();
                    return Err(self.impl_syntax(&t, "the type arguments of a generic impl block are its parameters, in order (no specialized impls)", &fix));
                }
                self.bump();
            }
        }
        if self.at("<", 0) || self.at("::", 0) {
            let t = self.peek(0).clone();
            return Err(self.impl_syntax(&t, "impl blocks of path types or with type arguments are not available (write `impl<T> Name<T>` for a generic type)", "write `impl Name { fn .. }` or `impl<T> Name<T> { fn .. }` for a struct or enum of this file"));
        }
        if self.at_ident("for", 0) || self.at("for", 0) {
            let t = self.peek(0).clone();
            return Err(self.impl_syntax(
                &t,
                "trait impls are not available (Pruv has no traits)",
                "write an inherent `impl Name { fn .. }`",
            ));
        }
        if !self.at("{", 0) {
            let t = self.peek(0).clone();
            return Err(self.impl_syntax(
                &t,
                "expected `{` after the impl type",
                "write `impl Name { fn .. }`",
            ));
        }
        self.bump();
        // P9b-2: `Self` inside the block names the owner type (in types, struct literals and paths `Self::f`)
        let mut depth = 1usize;
        let mut self_at: Vec<usize> = Vec::new();
        for k in self.i..self.t.len() {
            let tk = &mut self.t[k];
            match (tk.kind, tk.val.as_str()) {
                (Kind::Op, "{") => depth += 1,
                (Kind::Op, "}") => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                (Kind::Id, "Self") => {
                    tk.kind = Kind::Id;
                    tk.val = ot.val.clone();
                    if !tparams.is_empty() {
                        self_at.push(k);
                    }
                }
                (Kind::Eof, _) => break,
                _ => {}
            }
        }
        // P9b-3: in a generic impl, `Self` is `Name<T, ..>` in a type and `Name::<T, ..>` in an expression path or
        // struct literal (`Self::f(..)`, `Self { .. }`, but `-> Self {` is a result type)
        for &k in self_at.iter().rev() {
            let (line, col) = (self.t[k].line, self.t[k].col);
            let tok = |kind: Kind, val: &str| Tok {
                kind,
                val: val.to_string(),
                line,
                col,
                ..self.t[k].clone()
            };
            let next = self.t.get(k + 1).map(|t| (t.kind, t.val.clone()));
            let prev_arrow = k > 0 && self.t[k - 1].kind == Kind::Op && self.t[k - 1].val == "->";
            let expr =
                matches!(&next, Some((Kind::Op, v)) if v == "::" || (v == "{" && !prev_arrow));
            let mut ins: Vec<Tok> = Vec::new();
            if expr {
                // marked, so a variant pattern or reference `Self::V` can drop the spliced arguments again
                ins.push(Tok {
                    end: SELF_TARGS,
                    ..tok(Kind::Op, "::")
                });
            }
            ins.push(tok(Kind::Op, "<"));
            for (j, tp) in tparams.iter().enumerate() {
                if j > 0 {
                    ins.push(tok(Kind::Op, ","));
                }
                ins.push(tok(Kind::Id, &tp.name));
            }
            ins.push(tok(Kind::Op, ">"));
            self.t.splice(k + 1..k + 1, ins);
        }
        p.impls
            .push((ot.val.clone(), it.line, it.col, tparams.len()));
        while !self.at("}", 0) {
            let t = self.peek(0).clone();
            if t.kind == Kind::Eof {
                return Err(self.impl_syntax(&it, "unclosed impl block", "close it with `}`"));
            }
            // P9b-2: `pub fn` is visible outside the module of the type (a method is never a host entry)
            let is_pub = self.at("pub", 0);
            if is_pub {
                self.bump();
                if self.at("pub", 0) {
                    let t2 = self.peek(0).clone();
                    return Err(self.visibility_syntax(
                        &t2,
                        "`pub` is written once",
                        "remove the second `pub`",
                    ));
                }
            }
            if !self.at("fn", 0) {
                return Err(self.impl_syntax(
                    &t,
                    "an impl block holds only `fn` items",
                    "move the item out of the impl block",
                ));
            }
            self.impl_owner = Some(ot.val.clone());
            self.impl_tparams = tparams.clone();
            let r = self.function(None);
            self.impl_owner = None;
            self.impl_tparams = Vec::new();
            let mut f = r?;
            let recv = std::mem::replace(&mut self.last_recv, Receiver::None);
            if f.name.starts_with('_') {
                // `Owner__name` must name one (owner, function) pair: `A` + `_b` and `A_` + `b` would both be `A___b`
                return Err(self.impl_syntax(
                    &t,
                    "an impl function name must not start with `_`",
                    "rename the function",
                ));
            }
            let func = format!("{}__{}", ot.val, f.name);
            p.methods.push(MethodItem {
                line: f.line,
                col: f.col,
                owner: ot.val.clone(),
                name: f.name.clone(),
                func: func.clone(),
                recv,
                is_pub,
                impl_params: tparams.len(),
                shown: ot.val.clone(),
            });
            f.name = func;
            self.fn_pub.push(is_pub);
            p.functions.push(f);
            self.items.push(Item::Fn(p.functions.len() - 1));
        }
        self.bump();
        Ok(())
    }

    fn program(&mut self) -> R<Program> {
        let mut p = Program::default();
        while self.peek(0).kind != Kind::Eof {
            let mut attribute = None;
            if self.at("#[", 0) {
                let at_tok = self.next();
                let name = self.peek(0);
                let (kind, len) = match name.val.as_str() {
                    "cold" if name.kind == Kind::Id && self.at("]", 1) => (FnAttribute::Cold, 2),
                    "inline" if name.kind == Kind::Id && self.at("]", 1) => {
                        (FnAttribute::Inline, 2)
                    }
                    "inline"
                        if name.kind == Kind::Id
                            && self.at("(", 1)
                            && self.peek(2).kind == Kind::Id
                            && self.peek(2).val == "always"
                            && self.at(")", 3)
                            && self.at("]", 4) =>
                    {
                        (FnAttribute::InlineAlways, 5)
                    }
                    _ => return Err(self.unknown_attribute(&at_tok)),
                };
                self.i += len;
                if !self.at("fn", 0) {
                    return Err(self.attribute_position(&at_tok));
                }
                attribute = Some(kind);
            }
            let mut pub_tok: Option<Tok> = None;
            if self.at("pub", 0) {
                // G4: visibility of the next item
                let pt = self.next();
                if self.at("pub", 0) {
                    let t = self.peek(0).clone();
                    return Err(self.visibility_syntax(
                        &t,
                        "`pub` is written once",
                        "remove the second `pub`",
                    ));
                }
                if self.at("mod", 0) {
                    return Err(self.visibility_syntax(
                        &pt,
                        "`pub mod` is not supported: module namespaces have no visibility",
                        "write `mod name;`",
                    ));
                }
                pub_tok = Some(pt);
            }
            let is_pub = pub_tok.is_some();
            if self.at("const", 0) || self.at("type", 0) {
                // Already read by the prepass. A type or repeat length has a nested semicolon.
                let mut depth = 0i64;
                self.bump();
                while !(depth == 0 && self.at(";", 0)) && self.peek(0).kind != Kind::Eof {
                    if self.at("[", 0) {
                        depth += 1;
                    }
                    if self.at("]", 0) {
                        depth -= 1;
                    }
                    self.bump();
                }
                self.expect(";")?;
                if is_pub {
                    self.has_pub = true;
                }
                continue;
            }
            if self.at("impl", 0) {
                if let Some(pt) = &pub_tok {
                    return Err(self.visibility_syntax(
                        pt,
                        "an impl block has no visibility",
                        "drop `pub`; write `pub fn` for the methods to export",
                    ));
                }
                self.impl_block(&mut p)?;
                continue;
            }
            if self.at("mod", 0) {
                let m = self.mod_decl()?;
                self.mods.push(m);
            } else if self.at("struct", 0) || self.at_ident("sealed", 0) && self.at("struct", 1) {
                let sealed = self.at_ident("sealed", 0);
                if sealed {
                    self.bump();
                }
                let mut record = self.struct_decl()?;
                record.sealed = sealed;
                let d = TypeDecl::Struct(record);
                self.ty_pub.push(is_pub);
                p.types.push(d);
                self.items.push(Item::Ty(p.types.len() - 1));
            } else if self.at("enum", 0) {
                let d = TypeDecl::Enum(self.enum_decl()?);
                self.ty_pub.push(is_pub);
                p.types.push(d);
                self.items.push(Item::Ty(p.types.len() - 1));
            } else if self.at("extern", 0) {
                let tok = self.next();
                self.function(Some(tok.clone()))?;
                return Err(self.reserved_name(&tok));
            } else if self.peek(0).kind == Kind::Id && self.peek(0).val == "trusted" {
                // G6 A0: `trusted rust fn name(..) -> T ensures .. = "::path";`
                let t = self.peek(0).clone();
                if self.at_ident("rust", 1) && (self.at("struct", 2) || self.at("type", 2)) {
                    // R-6d-4 (LG1-2 G3): `trusted rust struct Name { .. } = "::path";` declares a host Rust record
                    self.bump();
                    self.bump();
                    let mut sd = if self.at("type", 0) {
                        self.bump();
                        let n = self.ident()?;
                        StructDecl {
                            sealed: true,
                            line: n.line,
                            col: n.col,
                            name: n.val,
                            fields: vec![],
                            tparams: vec![],
                            invariants: vec![],
                            invariant_lines: vec![],
                            host: None,
                        }
                    } else {
                        self.struct_decl()?
                    };
                    if !self.at("=", 0) {
                        let t = self.peek(0).clone();
                        return Err(self.foreign_syntax(
                            &t,
                            "missing Rust path",
                            "write `= \"::crate::Name\";` after the fields",
                        ));
                    }
                    self.bump();
                    let pt = self.peek(0).clone();
                    if pt.kind != Kind::Str {
                        return Err(self.foreign_syntax(
                            &pt,
                            "missing Rust path",
                            "write the path as a string, e.g. \"::host::Seed\"",
                        ));
                    }
                    self.bump();
                    self.expect(";")?;
                    sd.host = Some(String::from_utf8_lossy(&decode_str_lit(&pt.val)).into_owned());
                    self.ty_pub.push(is_pub);
                    p.types.push(TypeDecl::Struct(sd));
                    self.items.push(Item::Ty(p.types.len() - 1));
                    continue;
                }
                if let Some(pt) = &pub_tok {
                    return Err(self.visibility_syntax(
                        pt,
                        "a trusted rust fn cannot be `pub`",
                        "keep it private and expose it through a public Pruv function with explicit contracts",
                    ));
                }
                if !(self.peek(1).kind == Kind::Id
                    && self.peek(1).val == "rust"
                    && self.at("fn", 2))
                {
                    return Err(self.foreign_syntax(
                        &t,
                        "expected `rust fn` after `trusted`",
                        "write `trusted rust fn name(..) -> T ensures .. = \"::path\";`",
                    ));
                }
                self.bump();
                self.bump();
                let f = self.function(Some(t))?;
                self.fn_pub.push(false);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            } else if self.peek(0).kind == Kind::Id
                && self.peek(0).val == "opaque"
                && self.at("fn", 1)
            {
                // P13o: `opaque fn` keeps its body out of contracts until `reveal`
                self.bump();
                let mut f = self.function(None)?;
                f.opaque = true;
                self.fn_pub.push(is_pub);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            } else if self.peek(0).kind == Kind::Id
                && self.peek(0).val == "opaque"
                && self.peek(1).kind == Kind::Id
                && self.peek(1).val == "pred"
                && self.at("fn", 2)
            {
                // R-6o-5: `opaque pred fn` is a contract-only predicate (its body may quantify) kept opaque until `reveal`
                self.bump();
                self.bump();
                let mut f = self.function(None)?;
                f.opaque = true;
                f.pred = true;
                self.fn_pub.push(is_pub);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            } else if self.peek(0).kind == Kind::Id
                && self.peek(0).val == "pred"
                && self.at("fn", 1)
            {
                self.bump();
                let mut f = self.function(None)?;
                f.pred = true;
                self.fn_pub.push(is_pub);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            } else if self.peek(0).kind == Kind::Id
                && self.peek(0).val == "lemma"
                && self.at("fn", 1)
            {
                // SD-LANG-9 (R-6o-7): a proof-only function, verified and then emitted as nothing
                self.bump();
                let mut f = self.function(None)?;
                f.lemma = true;
                self.fn_pub.push(is_pub);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            } else if self.peek(0).kind == Kind::Id
                && self.peek(0).val == "rust"
                && self.at("fn", 1)
            {
                let t = self.peek(0).clone();
                return Err(self.foreign_syntax(
                    &t,
                    "missing `trusted`",
                    "write `trusted rust fn ...`",
                ));
            } else {
                let mut f = self.function(None)?;
                f.attribute = attribute;
                self.fn_pub.push(is_pub);
                p.functions.push(f);
                self.items.push(Item::Fn(p.functions.len() - 1));
            }
            if is_pub {
                self.has_pub = true;
            }
        }
        Ok(p)
    }

    fn unknown_attribute(&self, tok: &Tok) -> PruvError {
        PruvError::new(
            "parse",
            tok.line,
            tok.col,
            "unknown_attribute",
            "unknown function attribute",
            "use #[cold], #[inline] or #[inline(always)]",
        )
    }

    fn attribute_position(&self, tok: &Tok) -> PruvError {
        PruvError::new(
            "parse",
            tok.line,
            tok.col,
            "attribute_position",
            "a function attribute must be followed by a private fn item",
            "put one attribute directly before a private fn",
        )
    }

    fn small_int_unsupported(&self, tok: &Tok, msg: &str) -> PruvError {
        PruvError::new(
            "parse",
            tok.line,
            tok.col,
            "small_int_unsupported",
            format!("{}: {}", tok.val, msg),
            "use i64",
        )
    }

    fn foreign_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "foreign_syntax", msg, fix)
    }

    // ---- G4 A0: module declarations and paths ----
    fn visibility_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "visibility_syntax", msg, fix)
    }

    fn module_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "module_syntax", msg, fix)
    }

    fn path_syntax(&self, tok: &Tok, msg: &str) -> PruvError {
        PruvError::new(
            "parse",
            tok.line,
            tok.col,
            "path_syntax",
            msg,
            "write an absolute path such as crate::math::clamp",
        )
    }

    /// `mod name;` at top level -> ModDecl
    fn mod_decl(&mut self) -> R<ModDecl> {
        let kw = self.next();
        let t = self.peek(0).clone();
        if t.kind == Kind::Str {
            return Err(self.module_syntax(
                &t,
                "a module path cannot be a string",
                "write `mod name;`; the file is <name>.pruv",
            ));
        }
        if self.at("{", 0) {
            return Err(self.module_syntax(
                &t,
                "inline modules are not supported",
                "move the items into <name>.pruv and write `mod name;`",
            ));
        }
        if t.kind != Kind::Id {
            return Err(self.module_syntax(
                &t,
                "expected a module name after `mod`",
                "write `mod name;`",
            ));
        }
        self.bump();
        if !mod_name_ok(&t.val) {
            return Err(self.module_syntax(
                &t,
                &format!("module name {} must match [a-z][A-Za-z0-9_]*", t.val),
                &format!("rename it, e.g. {}", lower_first(&t.val)),
            ));
        }
        if self.at("{", 0) {
            let p = self.peek(0).clone();
            return Err(self.module_syntax(
                &p,
                "inline modules are not supported",
                &format!(
                    "move the items into {}.pruv and write `mod {};`",
                    t.val, t.val
                ),
            ));
        }
        if !self.at(";", 0) {
            let p = self.peek(0).clone();
            return Err(self.module_syntax(
                &p,
                &format!("expected ';' after `mod {}`", t.val),
                &format!("write `mod {};`", t.val),
            ));
        }
        self.bump();
        Ok(ModDecl {
            line: kw.line,
            col: kw.col,
            name: t.val,
        })
    }

    /// At `crate`: `crate::a::b` -> (crate token, [segment names]); stops before a `::<` when allow_targs.
    fn crate_path(&mut self, allow_targs: bool) -> R<(Tok, Vec<String>)> {
        let t = self.next();
        let mut segs: Vec<String> = Vec::new();
        while self.at("::", 0) {
            if self.at("<", 1) {
                if allow_targs && !segs.is_empty() {
                    break;
                }
                let p1 = self.peek(1).clone();
                return Err(PruvError::new(
                    "parse",
                    p1.line,
                    p1.col,
                    "path_syntax",
                    "type arguments are not allowed here",
                    "attach type arguments to the item: crate::m::f::<T>(x)",
                ));
            }
            self.bump();
            let n = self.peek(0).clone();
            // LG7-1 R-6a-11: a built-in constructor name only as the variant (last) segment of `crate::m::Enum::V`
            let variant_kw = n.kind == Kind::Kw
                && is_builtin_ctor(&n.val)
                && segs.len() >= 2
                && !self.at("::", 1);
            if n.kind != Kind::Id && !variant_kw {
                let found = if n.kind == Kind::Eof {
                    "end of file".to_string()
                } else {
                    n.repr()
                };
                return Err(self.path_syntax(
                    &n,
                    &format!("expected a name after `::` in a path, found {}", found),
                ));
            }
            segs.push(self.next().val);
        }
        if segs.is_empty() {
            let p = self.peek(0).clone();
            return Err(self.path_syntax(&p, "a path needs at least one name after `crate::`"));
        }
        Ok((t, segs))
    }

    /// A `crate::..` path in a type position -> a pseudo identifier token whose value is the full path.
    fn type_path(&mut self) -> R<Tok> {
        let (t, segs) = self.crate_path(false)?;
        Ok(Tok {
            kind: Kind::Id,
            val: format!("crate::{}", segs.join("::")),
            line: t.line,
            col: t.col,
            end: 0,
        })
    }

    fn inout_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "inout_syntax", msg, fix)
    }

    /// G5: at an `inout` that marks a call argument: the token after it starts an operand (a name, number, string, or a
    /// keyword/path that can start an expression). `inout` followed by an operator, `(`, `[`, `.`, `,` or `)` stays an
    /// ordinary identifier.
    fn is_inout_marker(&self) -> bool {
        let t = self.peek(0);
        if !(t.kind == Kind::Id && t.val == "inout") {
            return false;
        }
        let n = self.peek(1);
        if n.kind == Kind::Id || n.kind == Kind::Int || n.kind == Kind::Str {
            return true;
        }
        n.kind == Kind::Kw
            && matches!(
                n.val.as_str(),
                "true" | "false" | "None" | "Some" | "Ok" | "Err" | "crate"
            )
    }

    /// G5: one call argument: an expression, or the marker `inout <operand>` (one postfix expression, kept as written so
    /// the checker can reject fields, elements and calls as places).
    fn arg_expr(&mut self) -> R<Expr> {
        if self.is_inout_marker() {
            let t = self.next();
            let e = self.postfix()?;
            if !(self.at(",", 0) || self.at(")", 0)) {
                return Err(self.inout_syntax(
                    &t,
                    "malformed inout argument: the marker takes a single operand",
                    "write `inout name`; compute other values into a local first",
                ));
            }
            return Ok(Expr::InoutArg(InoutArg {
                line: t.line,
                col: t.col,
                expr: Box::new(e),
                ty: None,
                fill_range: None,
                post_refine: Vec::new(),
            }));
        }
        self.expr()
    }

    /// At `(`: the argument list of a call or constructor.
    fn call_args(&mut self) -> R<Vec<Expr>> {
        self.bump();
        // P12c: inside parentheses the `{` of a struct literal cannot be an if/while body
        let saved = std::mem::replace(&mut self.in_head, false);
        let r = self.call_args_rest();
        self.in_head = saved;
        r
    }

    fn call_args_rest(&mut self) -> R<Vec<Expr>> {
        let mut args = Vec::new();
        while !self.at(")", 0) {
            args.push(self.arg_expr()?);
            if !self.at(")", 0) {
                self.expect(",")?;
            }
        }
        self.expect(")")?;
        Ok(args)
    }

    /// At `{`: `name: expr, ...` up to and including `}`.
    fn struct_inits(&mut self) -> R<Vec<FieldInit>> {
        self.bump();
        let mut inits = Vec::new();
        while !self.at("}", 0) {
            let fname = self.ident()?;
            self.expect(":")?;
            let value = self.expr()?;
            inits.push(FieldInit {
                line: fname.line,
                col: fname.col,
                name: fname.val,
                value,
            });
            if !self.at("}", 0) {
                self.expect(",")?;
            }
        }
        self.expect("}")?;
        Ok(inits)
    }

    /// G4: an absolute path in an expression.
    ///   crate::m::f(args) / crate::m::Enum::Variant(args) -> Call(name = the whole path) (the resolver tells a function from a variant)
    ///   crate::m::Enum::Variant                           -> EnumCtor without arguments
    ///   crate::m::S { .. }                                -> StructLit
    ///   crate::m::f::<T>(args), crate::m::S::<A> { .. }, crate::m::E::<A>::V(args): type arguments attach to the item
    fn crate_expr(&mut self) -> R<Expr> {
        let (t, segs) = self.crate_path(true)?;
        let (line, col) = (t.line, t.col);
        let path = format!("crate::{}", segs.join("::"));
        let last_upper = segs.last().is_some_and(|s| is_upper(s));
        let const_path = last_upper
            && segs
                .last()
                .unwrap()
                .bytes()
                .all(|b| !b.is_ascii_lowercase())
            && segs[..segs.len() - 1].iter().all(|s| !is_upper(s));
        if self.at("::", 0) && self.at("<", 1) {
            let targs = self.expr_targs()?;
            if !(self.at("::", 0) || self.at("(", 0) || (self.at("{", 0) && last_upper)) {
                let p = self.peek(0).clone();
                return Err(self.generic_syntax(
                    &p,
                    "a type application must be followed by `(`, `{` or `::Variant`",
                    "write crate::m::f::<T>(x), crate::m::Pair::<A, B> { .. } or crate::m::Choice::<A, B>::Left(x)",
                ));
            }
            if self.at("::", 0) {
                self.bump();
                let vt = self.variant_name()?;
                if self.at("(", 0) || (self.at("::", 0) && self.at("<", 1)) {
                    // P9b-3: `crate::m::Owner::<A>::f::<U>(args)` may name an impl function of a generic type; the
                    // loader tells it from the variant `crate::m::Enum::<A>::V(args)` (one Call node for both)
                    let mut targs = targs;
                    if self.at("::", 0) {
                        targs.extend(self.expr_targs()?);
                        if !self.at("(", 0) {
                            let p = self.peek(0).clone();
                            return Err(self.generic_syntax(
                                &p,
                                "a type application must be followed by `(`",
                                "write crate::m::Owner::<A>::f::<U>(x)",
                            ));
                        }
                    }
                    let args = self.call_args()?;
                    return Ok(Expr::Call(Call {
                        line,
                        col,
                        name: format!("{}::{}", path, vt.val),
                        args,
                        ty: None,
                        targs: Some(targs),
                        inst: None,
                        old: None,
                        opaque_c: false,
                        ens_c: false,
                    }));
                }
                let mut args = Vec::new();
                if self.at("(", 0) {
                    let lp = self.peek(0).clone();
                    args = self.call_args()?;
                    if args.is_empty() {
                        return Err(self.err(
                            "empty parentheses after a variant",
                            format!("write `{}::{}` for a variant without fields, or pass its fields as arguments", path, vt.val),
                            Some(&lp),
                        ));
                    }
                }
                return Ok(Expr::EnumCtor(EnumCtor {
                    line,
                    col,
                    enum_name: path,
                    variant: vt.val,
                    args,
                    ty: None,
                    targs: Some(targs),
                    inst: None,
                }));
            }
            if self.at("{", 0) {
                let fields = self.struct_inits()?;
                return Ok(Expr::StructLit(StructLit {
                    line,
                    col,
                    name: path,
                    fields,
                    ty: None,
                    targs: Some(targs),
                    inst: None,
                }));
            }
            let args = self.call_args()?;
            return Ok(Expr::Call(Call {
                line,
                col,
                name: path,
                args,
                ty: None,
                targs: Some(targs),
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            }));
        }
        if self.at("(", 0) {
            let args = self.call_args()?;
            return Ok(Expr::Call(Call {
                line,
                col,
                name: path,
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            }));
        }
        if self.at("{", 0)
            && last_upper
            && (!const_path || (self.at("}", 1) && !self.in_head) || self.at(":", 2))
        {
            let fields = self.struct_inits()?;
            return Ok(Expr::StructLit(StructLit {
                line,
                col,
                name: path,
                fields,
                ty: None,
                targs: None,
                inst: None,
            }));
        }
        if const_path {
            return Ok(Expr::Var(Var {
                line,
                col,
                name: path,
                ty: None,
            }));
        }
        if segs.len() < 2 {
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "path_syntax",
                "a path expression must be a call, a struct literal or an enum variant",
                "write crate::module::f(x), crate::module::S { .. } or crate::module::Enum::Variant",
            ));
        }
        let enum_name = format!("crate::{}", segs[..segs.len() - 1].join("::"));
        Ok(Expr::EnumCtor(EnumCtor {
            line,
            col,
            enum_name,
            variant: segs[segs.len() - 1].clone(),
            args: Vec::new(),
            ty: None,
            targs: None,
            inst: None,
        }))
    }

    fn reserved_name(&self, tok: &Tok) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "reserved_name",
            format!("name {} is reserved for the compiler", repr_str(&tok.val)),
            "rename it; names starting with pruv_, containing __, `_` and Rust keywords are reserved")
    }

    fn field_decl(&mut self) -> R<FieldDecl> {
        let n = self.ident()?;
        self.expect(":")?;
        let ty = self.type_()?;
        Ok(FieldDecl {
            borrowed: false,
            line: n.line,
            col: n.col,
            name: n.val,
            ty,
        })
    }

    /// `name: Type, ...` up to close (close is not consumed); a trailing comma is allowed
    fn field_list(&mut self, close: &str) -> R<Vec<FieldDecl>> {
        let mut out = Vec::new();
        while !self.at(close, 0) {
            out.push(self.field_decl()?);
            if !self.at(close, 0) {
                self.expect(",")?;
            }
        }
        Ok(out)
    }

    // ---- G3 A1: type parameters and type applications ----
    fn generic_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "generic_syntax", msg, fix)
    }

    /// `<T, U: Element>` (the `<` is the current token). Also installs the parse scope: inside the declaration a bare
    /// parameter name is a bound parameter type (owner identity + index).
    fn type_params(&mut self, owner: &str) -> R<Vec<TParam>> {
        self.expect("<")?;
        if self.at(">", 0) {
            let t = self.peek(0).clone();
            return Err(self.generic_syntax(
                &t,
                "a type-parameter list cannot be empty",
                "remove `<>`, or declare at least one parameter, e.g. <T>",
            ));
        }
        let mut out: Vec<TParam> = Vec::new();
        loop {
            let is_const = self.at("const", 0);
            if is_const {
                let t = self.next();
                if !owner.starts_with("fn:") {
                    return Err(self.generic_syntax(
                        &t,
                        "const parameters are allowed on functions only",
                        "",
                    ));
                }
            }
            let n = self.ident()?;
            let mut bound: Option<String> = None;
            if is_const {
                self.expect(":")?;
                let t = self.next();
                if t.val != "i64" {
                    return Err(PruvError::new(
                        "type",
                        t.line,
                        t.col,
                        "const_type",
                        "a const parameter must have type i64",
                        "",
                    ));
                }
            }
            if !is_const && self.at(":", 0) {
                self.bump();
                let b = self.peek(0).clone();
                if b.kind != Kind::Id {
                    return Err(self.generic_syntax(
                        &b,
                        "expected a bound name after ':'",
                        "the only bound is Element: <T: Element>",
                    ));
                }
                self.bump();
                bound = Some(b.val.clone());
                if self.at("+", 0) {
                    let t = self.peek(0).clone();
                    return Err(self.generic_syntax(
                        &t,
                        "bound lists are not supported",
                        "a parameter has at most one bound: <T: Element>",
                    ));
                }
            }
            out.push(TParam {
                line: n.line,
                col: n.col,
                name: n.val,
                bound,
                const_limit: is_const.then_some(i64::MAX as u64),
            });
            if !self.at(",", 0) {
                break;
            }
            self.bump();
            if self.at(">", 0) {
                let t = self.peek(0).clone();
                return Err(self.generic_syntax(
                    &t,
                    "a type-parameter list has no trailing comma",
                    "remove the last ','",
                ));
            }
        }
        self.expect(">")?;
        self.scope = HashMap::new();
        for (i, tp) in out.iter().enumerate() {
            self.scope
                .entry(tp.name.clone())
                .or_insert_with(|| generic_param(owner, i, tp));
        }
        Ok(out)
    }

    /// Type arguments after an already consumed `<`, through the closing `>`. expr: expression position,
    /// where a malformed list is a generic_syntax error.
    fn type_arg_list(&mut self, expr: bool) -> R<Vec<GType>> {
        self.parse_type_args(expr, false)
    }

    fn parse_type_args(&mut self, expr: bool, sat_target: bool) -> R<Vec<GType>> {
        let u16_buffer_ok = std::mem::take(&mut self.u16_buffer_ok);
        let u16_key_ok = std::mem::take(&mut self.u16_key_ok);
        let mut out: Vec<GType> = Vec::new();
        loop {
            if self.at(">", 0) || self.at(",", 0) {
                let t = self.peek(0).clone();
                return Err(self.generic_syntax(
                    &t,
                    "missing type argument",
                    "write a type between the angle brackets, e.g. Pair<i64, bool>",
                ));
            }
            let at = self.peek(0).clone();
            let arg = if expr && at.kind == Kind::Int {
                self.bump();
                let n = at.val.parse::<i64>().map_err(|_| {
                    self.generic_syntax(
                        &at,
                        "a const argument must be a nonnegative i64 literal",
                        "",
                    )
                })?;
                GType::const_arg(n as u64)
            } else if expr && self.scope.get(&at.val).is_some_and(GType::is_const_arg) {
                self.bump();
                self.scope[&at.val].clone()
            } else {
                self.type_g(false)?.0
            };
            // SD-LANG-2 R-6p-5d: `Option<u16>` (the only narrow type argument); the checker gates the position
            // SD-LANG-7 R-6e-31d: `Option<[u16]>` (an owned UTF-16 buffer payload); the checker gates the position
            let key_slot = u16_key_ok && out.is_empty();
            let borrowed_map_value = u16_key_ok
                && matches!(out.as_slice(), [k] if crate::borrowed::table_key(k).is_some());
            // LG7-10 R-6p-5e: `Option<u8>` / `Some::<u8>` / `None::<u8>` (the direct Option argument only)
            let option_u8 = arg.name == "u8" && u16_buffer_ok && out.is_empty();
            if !sat_target
                && ((intwidth::is_narrow(&arg.name)
                    && arg.name != "u16"
                    && !intwidth::is_wide_arg(&arg.name)
                    && !borrowed_map_value
                    && !option_u8)
                    || (arg.name == "array_u16" && !u16_buffer_ok && !key_slot)
                    || arg.view_base().is_some_and(|base| base.name == "array_u16"))
            {
                return Err(self.small_int_unsupported(
                    &at,
                    "non-i64 integer and [u16] type arguments require P11",
                ));
            }
            out.push(arg);
            if !self.at(",", 0) {
                break;
            }
            self.bump();
        }
        if !self.at(">", 0) {
            if expr {
                let t = self.peek(0).clone();
                return Err(self.generic_syntax(
                    &t,
                    "malformed type application: expected '>' after the type arguments",
                    "write f::<T>(x), Pair::<A, B> { .. } or Choice::<A, B>::Left(x)",
                ));
            }
            self.expect(">")?;
        }
        self.bump();
        Ok(out)
    }

    /// At `::` `<` in an expression: consumes `::<T, ...>`.
    fn expr_targs(&mut self) -> R<Vec<GType>> {
        self.expr_targs_for_result(false)
    }

    fn expr_targs_for_result(&mut self, result: bool) -> R<Vec<GType>> {
        self.expect("::")?;
        self.expect("<")?;
        let mut args = self.type_arg_list(true)?;
        // `Ok::<T, i64>` / `Err::<T, i64>` is the one-argument form (canonical Result<T>).
        if result && args.len() == 2 && args[1] == GType::new("i64", Vec::new()) {
            args.pop();
        }
        Ok(args)
    }

    /// n: an already consumed identifier naming a type parameter, Option/Result or a user type (no refinement;
    /// type arguments are parsed here).
    /// fixed_ok: the type stands where `[T; N]` may (L-gaps 20: then `Option<[T; N]>` may too).
    fn named_type(&mut self, n: &Tok, fixed_ok: bool) -> R<GType> {
        if n.val == "Option" || n.val == "Result" {
            self.expect("<")?;
            let result = n.val == "Result";
            // L-gaps 20 (4.4c-IS): `Option<[T; N]>` holds a fixed-length array value where `[T; N]` itself may stand
            self.fixed_ok = fixed_ok && n.val == "Option";
            self.u16_buffer_ok = n.val == "Option";
            let mut args = self.type_arg_list(false)?;
            self.fixed_ok = false;
            if result && args.len() == 2 {
                let e = args.pop().unwrap();
                return Ok(mk_result_with_error(args.pop().unwrap(), e));
            }
            if args.len() == 1 {
                let x = args.swap_remove(0);
                return Ok(if n.val == "Option" {
                    mk_option(x)
                } else {
                    mk_result(x)
                });
            }
            // wrong arity: the checker reports it
            return Ok(GType::new(
                if n.val == "Option" {
                    "option"
                } else {
                    "result"
                },
                args,
            ));
        }
        if self.at("<", 0) {
            self.bump();
            // also a parameter applied to arguments (`T<X>`): kept unresolved, the checker reports it
            self.u16_key_ok = n.val == "HashMap"; // SD-LANG-31 R-6e-5a: HashMap<[u16], V>
            let args = self.type_arg_list(false)?;
            return Ok(GType::new(&n.val, args));
        }
        if let Some(t) = self.scope.get(&n.val) {
            if t.is_const_arg() {
                return Err(PruvError::new(
                    "type",
                    n.line,
                    n.col,
                    "const_type",
                    "a const parameter is an array length, not a type",
                    "",
                ));
            }
            return Ok(t.clone());
        }
        Ok(GType::new(&n.val, Vec::new()))
    }

    fn struct_decl(&mut self) -> R<StructDecl> {
        let kw = self.expect_tok("struct")?;
        let n = self.ident()?;
        let tparams = if self.at("<", 0) {
            self.type_params(&decl_owner(&n.val))?
        } else {
            Vec::new()
        };
        if self.at("(", 0) {
            // P6: tuple structs are not part of the tuple bundle
            return Err(PruvError::new(
                "parse",
                n.line,
                n.col,
                "tuple_struct",
                format!(
                    "tuple struct {} is not available; structs have named fields",
                    n.val
                ),
                format!(
                    "write `struct {} {{ a: A, b: B }}`, or use a tuple type (A, B)",
                    n.val
                ),
            ));
        }
        self.expect("{")?;
        // LG16: fields, then zero or more `invariant <expr>` clauses, each optionally followed by `,`
        let mut fields = Vec::new();
        while !self.at("}", 0) && !self.at("invariant", 0) {
            // P7-1 B: a non-generic struct may hold `[T; N]` inline (a by-value field)
            if tparams.is_empty() && self.at(":", 1) {
                let fd = self.ident()?;
                self.expect(":")?;
                self.fixed_ok = true;
                let ty = self.type_()?;
                fields.push(FieldDecl {
                    borrowed: false,
                    line: fd.line,
                    col: fd.col,
                    name: fd.val,
                    ty,
                });
            } else {
                fields.push(self.field_decl()?);
            }
            if !self.at("}", 0) && !self.at("invariant", 0) {
                self.expect(",")?;
            }
        }
        let mut invariants = Vec::new();
        let mut invariant_lines = Vec::new();
        while self.at("invariant", 0) {
            invariant_lines.push(self.next().line);
            invariants.push(self.expr()?);
            if self.at(",", 0) {
                self.bump();
            }
        }
        self.expect("}")?;
        self.scope = HashMap::new();
        Ok(StructDecl {
            sealed: false,
            line: kw.line,
            col: kw.col,
            name: n.val,
            fields,
            tparams,
            invariants,
            invariant_lines,
            host: None,
        })
    }

    fn enum_decl(&mut self) -> R<EnumDecl> {
        let kw = self.expect_tok("enum")?;
        let n = self.ident()?;
        let tparams = if self.at("<", 0) {
            self.type_params(&decl_owner(&n.val))?
        } else {
            Vec::new()
        };
        self.expect("{")?;
        let mut variants = Vec::new();
        while !self.at("}", 0) {
            let v = self.variant_name()?;
            let mut fields = Vec::new();
            if self.at("(", 0) {
                let lp = self.next();
                if self.at(")", 0) {
                    return Err(self.err(
                        "a variant without fields is written without parentheses",
                        format!("write `{}` instead of `{}()`", v.val, v.val),
                        Some(&lp),
                    ));
                }
                if tparams.is_empty() {
                    // P7-1 B: a variant of a non-generic enum may hold `[T; N]` inline (a by-value field)
                    while !self.at(")", 0) {
                        let fd = self.ident()?;
                        self.expect(":")?;
                        self.fixed_ok = true;
                        let ty = self.type_()?;
                        fields.push(FieldDecl {
                            borrowed: false,
                            line: fd.line,
                            col: fd.col,
                            name: fd.val,
                            ty,
                        });
                        if !self.at(")", 0) {
                            self.expect(",")?;
                        }
                    }
                } else {
                    fields = self.field_list(")")?;
                }
                self.expect(")")?;
            }
            variants.push(VariantDecl {
                line: v.line,
                col: v.col,
                name: v.val,
                fields,
            });
            if !self.at("}", 0) {
                self.expect(",")?;
            }
        }
        self.expect("}")?;
        self.scope = HashMap::new();
        Ok(EnumDecl {
            borrowing: false,
            line: kw.line,
            col: kw.col,
            name: n.val,
            variants,
            tparams,
        })
    }

    /// A type in a position where refinement annotations are not allowed (fields, etc.)
    fn type_(&mut self) -> R<Type> {
        Ok(self.type_r(false)?.0)
    }

    // ---- STAGE1 A: refinement annotations ----
    fn ref_position(&self, tok: &Tok) -> PruvError {
        PruvError::new(
            "parse",
            tok.line,
            tok.col,
            "refinement_position",
            "a refinement annotation is only allowed on a parameter, a return type or a let/let mut type",
            "move the condition into requires/ensures/invariant, or annotate the parameter/local instead",
        )
    }

    /// If fix is empty, the default hint text.
    fn ref_syntax(&self, tok: &Tok, msg: String, fix: &str) -> PruvError {
        let fix = if fix.is_empty() {
            "write bounds as signed decimal integer literals, e.g. -1_000_000_000..=1_000_000_000"
        } else {
            fix
        };
        PruvError::new("parse", tok.line, tok.col, "refinement_syntax", msg, fix)
    }

    /// Signed decimal integer literal (arbitrary-length normalized string; range checks are in refine.rs)
    fn ref_int(&mut self, what: &str) -> R<String> {
        let t = self.peek(0).clone();
        let mut neg = false;
        if self.at("-", 0) || self.at("+", 0) {
            neg = t.val == "-";
            self.bump();
        }
        let n = self.peek(0).clone();
        if n.kind == Kind::Float {
            // P18a: `1e9` or `1.5` lexes as an f64 literal; a refinement bound stays a decimal integer
            let fix = if n.val.contains(['e', 'E']) {
                "exponent notation is not supported: write the full decimal number, e.g. 1_000_000_000 for 1e9"
            } else {
                "a refinement bound is an integer: write a decimal integer literal"
            };
            return Err(self.ref_syntax(
                &n,
                format!(
                    "refinement {} must be a decimal integer literal; `{}` is not one",
                    what, n.val
                ),
                fix,
            ));
        }
        if n.kind != Kind::Int {
            let found = if n.kind == Kind::Eof {
                "end of file".to_string()
            } else {
                n.repr()
            };
            return Err(self.ref_syntax(
                &n,
                format!(
                    "refinement {} must be a decimal integer literal, found {}",
                    what, found
                ),
                "",
            ));
        }
        self.bump();
        let nx = self.peek(0).clone();
        if nx.kind == Kind::Id && nx.line == n.line && nx.col == n.end {
            let mut cs = nx.val.chars(); // the exponent wording only for exponent notation (e/E plus digits)
            let first = cs.next();
            let fix = if matches!(first, Some('e') | Some('E')) && cs.all(|c| c.is_ascii_digit()) {
                "exponent notation is not supported: write the full decimal number, e.g. 1_000_000_000 for 1e9"
            } else {
                "only plain decimal integer literals are allowed: write the full decimal number, e.g. 16 instead of 0x10"
            };
            return Err(self.ref_syntax(
                &nx,
                format!(
                    "refinement {} must be a decimal integer literal; `{}{}` is not one",
                    what, n.val, nx.val
                ),
                fix,
            ));
        }
        for op in ["*", "+", "-", "/", "%"] {
            if self.at(op, 0) {
                return Err(self.ref_syntax(
                    &nx,
                    format!("refinement {} must be a single integer literal, found an expression with `{}`", what, op),
                    "bounds are integer literals only: compute the value and write it out, e.g. 0..=6 instead of 0..=2*3",
                ));
            }
        }
        Ok(if neg { negate(&n.val) } else { n.val })
    }

    /// `L..=U` after `|`
    fn ref_range(&mut self) -> R<(String, String)> {
        let lo = self.ref_int("lower bound")?;
        if !self.at("..", 0) {
            let t = self.peek(0).clone();
            return Err(self.ref_syntax(
                &t,
                "expected '..=' after the lower bound of a refinement".to_string(),
                "a value range is written closed: `L..=U` (both ends included)",
            ));
        }
        let dd = self.next();
        let eq = self.peek(0).clone();
        if !(self.at("=", 0) && eq.line == dd.line && eq.col == dd.col + 2) {
            return Err(self.ref_syntax(
                &eq,
                "expected '..=' (closed range) in a refinement, found '..'".to_string(),
                "a value range is written `L..=U`; `L..U` is only used by forall/exists/sum/count/max/min and excludes U",
            ));
        }
        self.bump();
        let hi = self.ref_int("upper bound")?;
        Ok((lo, hi))
    }

    /// `; <= N` (the `;` has not been consumed yet)
    fn ref_len(&mut self) -> R<String> {
        self.expect(";")?;
        self.expect("<=")?;
        self.ref_int("length bound")
    }

    /// -> (Type, Refinement or None). allow: whether a refinement annotation is legal in this position.
    fn type_r(&mut self, allow: bool) -> R<(Type, Option<Refinement>)> {
        let (g, r) = self.type_g(allow)?;
        Ok((g.to_key(), r))
    }

    /// The structured form of `type_r`.
    fn type_g(&mut self, allow: bool) -> R<(GType, Option<Refinement>)> {
        if self.closure_type_start() {
            let kind = self.next().val;
            self.bump();
            let mut params = Vec::new();
            while !self.at(")", 0) {
                let mode_pos = self.closure_mode()?;
                let ty = self.type_()?;
                params.push(Param {
                    nominal_slice: false,
                    proof_read: false,
                    borrowed_keys: false,
                    view_source: None,
                    by_ref: false,
                    name: format!("p{}", params.len()),
                    ty,
                    mode_pos,
                    take: false,
                    refine: None,
                });
                if !self.at(",", 0) {
                    break;
                }
                self.bump();
            }
            self.expect(")")?;
            let ret = self.closure_ret()?;
            let key = format!(
                "{kind}({})->{ret}",
                params
                    .iter()
                    .map(|p| format!(
                        "{}{}",
                        if p.mode_pos.is_some() { "inout " } else { "" },
                        p.ty
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            self.closures.signatures.insert(
                key.clone(),
                crate::closures::Signature { kind, params, ret },
            );
            return Ok((GType::new(&key, vec![]), None));
        }
        let fixed_ok = std::mem::replace(&mut self.fixed_ok, false);
        if self.at_ident(crate::lexer::REF_IDENT, 0)
            && (self.at("[", 1)
                || self.at_ident("str", 1)
                || self.at_alias(1)
                || self.at("crate", 1))
        {
            let rt = self.next();
            let (base, refinement) = self.type_g(allow)?;
            if !(base.is_array() || base == GType::str() || base.name.starts_with("crate::")) {
                return Err(self.err(
                    "`ref` takes an array or str type",
                    "write ref [T] or ref str",
                    Some(&rt),
                ));
            }
            return Ok((GType::new("@ref", vec![base]), refinement));
        }
        // SD-LANG-16 (R-6g9-21): `ref S` of a user struct (a read parameter or an immutable local); `prepare`
        // keeps it only where a struct borrow is allowed
        if self.at_ident(crate::lexer::REF_IDENT, 0) && self.peek(1).kind == Kind::Id {
            let rt = self.next();
            let (base, refinement) = self.type_g(allow)?;
            // LG7-5 (R-6e-22b): `ref Vec<T>` names a row of `Vec<Vec<T>>` read in place (hand `let row = &rows[i];`)
            if base.owner.is_none()
                && base.name == "Vec"
                && matches!(base.args.as_slice(),
                [e] if e.owner.is_none() && e.args.is_empty() && matches!(e.name.as_str(), "i64" | "bool" | "String"))
            {
                return Ok((GType::new("@ref", vec![base]), refinement));
            }
            if !base.args.is_empty()
                || base.owner.is_some()
                || crate::typeinfo::is_builtin_type_name(&base.name)
                || base.name.starts_with('@')
            {
                return Err(self.err(
                    "`ref` takes an array, str or struct type",
                    "write ref [T], ref str or ref S",
                    Some(&rt),
                ));
            }
            return Ok((GType::new("@ref", vec![base]), refinement));
        }
        let t = self.peek(0).clone();
        if self.at("(", 0) {
            let open = self.next();
            if self.at(")", 0) {
                self.bump();
                return Ok((GType::unit(), None));
            }
            // P6: a tuple type `(T1, T2, ..)`
            let mut comps = Vec::new();
            loop {
                let (c, r) = self.type_g(false)?;
                if r.is_some() {
                    return Err(PruvError::new("parse", open.line, open.col, "tuple_component",
                        "a tuple component cannot carry a refinement",
                        "refine the whole binding with a named struct invariant, or state it as a contract"));
                }
                comps.push(c);
                if self.at(",", 0) {
                    self.bump();
                    if self.at(")", 0) {
                        break;
                    }
                    continue;
                }
                break;
            }
            self.expect(")")?;
            return Ok((self.tuple_type(&open, comps)?, None));
        }
        if self.at("[", 0) {
            let open = self.next();
            if self.closure_type_start() {
                return Err(crate::closures::position(open.line, open.col));
            }
            if self.at("[", 0) || self.at("(", 0) {
                // P7-1: a nested or tuple element of a fixed-length array
                let inner = self.peek(0).clone();
                let (elem, _) = self.type_g(false)?;
                if self.at(";", 0) {
                    let elem = self.shape(elem, inner.line, inner.col)?;
                    if elem.is_scalar_tuple() {
                        return Ok((self.fixed_array_tail(&open, &inner, elem, fixed_ok)?, None));
                    }
                    return Err(fixed_element(inner.line, inner.col, "a compound type"));
                }
                return Err(self.err(
                    "only [i64], [u8], [u16], [bool] and [f64] arrays exist",
                    "use [i64], [u8], [u16], [bool] or [f64]",
                    Some(&inner),
                ));
            }
            let mut e = if self.at("crate", 0) {
                self.type_path()?
            } else {
                self.ident()?
            }; // G4: a qualified element type
            let mut alias_elem: Option<GType> = None;
            if self.aliases.contains_key(&e.val) && !self.scope.contains_key(&e.val) {
                // P9: an alias element: a scalar continues as its spelled name, any other type is the element itself
                let g = self.alias_use(&e, false)?;
                // L-gaps 25: a `str` alias names the static `[str; N]` element the same way
                if g.args.is_empty()
                    && g.owner.is_none()
                    && (g.name == "bool" || g.name == "str" || intwidth::of(&g.name).is_some())
                {
                    e.val = g.name;
                } else {
                    if self.at(";", 0) && !self.at("<=", 1) {
                        let g = self.shape(g, e.line, e.col)?;
                        if g.is_scalar_tuple() {
                            return Ok((self.fixed_array_tail(&open, &e, g, fixed_ok)?, None));
                        }
                        return Err(fixed_element(e.line, e.col, &e.val));
                    }
                    alias_elem = Some(g);
                }
            }
            if e.val.starts_with("crate::") && self.at("<", 0) {
                let applied = self.named_type(&e, false)?;
                if self.at(";", 0) && !self.at("<=", 1) {
                    e.val = self.shape(applied, e.line, e.col)?.to_key();
                } else {
                    alias_elem = Some(applied);
                }
            }
            if self.at(";", 0) && !self.at("<=", 1) {
                return Ok((self.fixed_array_type(&open, &e, fixed_ok)?, None));
            }
            if intwidth::PENDING_INTS.contains(&e.val.as_str()) {
                return Err(self.small_int_unsupported(&e, "this integer type requires P3"));
            }
            let elem: GType = if let Some(g) = alias_elem {
                g
            } else if e.val == "i64" {
                GType::i64()
            } else if e.val == "u8" {
                GType::u8()
            } else if e.val == "f64" {
                GType::f64()
            } else if e.val == "u16" {
                GType::u16()
            } else if e.val == "bool" {
                GType::bool()
            } else if crate::intwidth::is_narrow(&e.val) {
                // P3: the other scalar widths have no buffer type yet (parity row P3-1)
                return Err(self.small_int_unsupported(&e,
                    "arrays of this width are not available yet (parity row P3-1); only [i64], [u8], [u16], [bool] and [f64] arrays exist"));
            } else if is_upper(&e.val) || e.val.starts_with("crate::") {
                // G3: a type parameter (the checker: needs Element); other types: the checker rejects them
                self.named_type(&e, false)?
            } else {
                return Err(self.err(
                    "only [i64], [u8], [u16], [bool] and [f64] arrays exist",
                    "use [i64], [u8], [u16], [bool] or [f64]",
                    Some(&e),
                ));
            };
            // Concrete arrays use their builtin type names.
            let arr_ty = mk_array(elem);
            let (mut lo, mut hi, mut maxlen): (Option<String>, Option<String>, Option<String>) =
                (None, None, None);
            if self.at("|", 0) {
                if !allow {
                    return Err(self.ref_position(&self.peek(0).clone()));
                }
                self.bump();
                let (l, h) = self.ref_range()?;
                lo = Some(l);
                hi = Some(h);
            }
            if self.at(";", 0) && self.at("<=", 1) {
                if !allow {
                    return Err(self.ref_position(&self.peek(0).clone()));
                }
                maxlen = Some(self.ref_len()?);
            } else if lo.is_some() && self.at(";", 0) {
                let p = self.peek(0).clone();
                return Err(self.ref_syntax(
                    &p,
                    "expected ']' or '; <=N' after the element range".to_string(),
                    "",
                ));
            } else if self.at(";", 0) {
                let p = self.peek(0).clone();
                return Err(self.ref_syntax(
                    &p,
                    "expected '<=' after ';' in an array length bound".to_string(),
                    "write the length bound as `<=N`, e.g. [i64; <=8]",
                ));
            }
            self.expect("]")?;
            if lo.is_none() && maxlen.is_none() {
                return Ok((arr_ty, None));
            }
            return Ok((
                arr_ty,
                Some(Refinement {
                    line: t.line,
                    col: t.col,
                    shape: "array".to_string(),
                    base: e.val.clone(),
                    lo,
                    hi,
                    maxlen,
                }),
            ));
        }
        let mut n = if self.at("crate", 0) {
            self.type_path()?
        } else {
            self.ident()?
        }; // G4: a qualified type path
        let ty: GType;
        if self.aliases.contains_key(&n.val) && !self.scope.contains_key(&n.val) {
            ty = self.alias_use(&n, fixed_ok)?;
            n.val = ty.to_key(); // a use-site refinement applies to the expanded type
        } else if intwidth::PENDING_INTS.contains(&n.val.as_str()) {
            return Err(self.small_int_unsupported(&n, "this integer type requires P3"));
        } else if intwidth::of(&n.val).is_some() {
            ty = GType::new(&n.val, Vec::new());
        } else if n.val == "bool" {
            ty = GType::bool();
        } else if n.val == "str" {
            ty = GType::str();
        } else {
            // Option/Result, a type parameter or a user type (G3: with optional type arguments); the checker resolves the names.
            // The lowercase spelling of a built-in Type name must not become an alias.
            if matches!(
                n.val.as_str(),
                "unit"
                    | "array"
                    | "option"
                    | "result"
                    | "array_u8"
                    | "array_u16"
                    | "array_bool"
                    | "array_i32"
            ) {
                return Err(self.err(
                    format!("unknown type {}", repr_str(&n.val)),
                    "use i64, bool, (), [i64], Option<i64>, Result<i64> or a declared struct/enum",
                    Some(&n),
                ));
            }
            ty = self.named_type(&n, fixed_ok)?;
            if n.val.starts_with("crate::") {
                let generic = self
                    .alias_generic
                    .last()
                    .copied()
                    .unwrap_or(!self.scope.is_empty());
                if generic || !fixed_ok {
                    self.positions.push(AliasPosition {
                        ty: ty.clone(),
                        line: n.line,
                        col: n.col,
                        fixed_ok,
                        generic,
                    });
                }
            }
        }
        if self.at("|", 0) && !(self.closure_param_type && (self.at("{", 1) || self.at("->", 1))) {
            if !allow {
                return Err(self.ref_position(&self.peek(0).clone()));
            }
            self.bump();
            let (lo, hi) = self.ref_range()?;
            // A base type other than i64 is reported by refine.rs as type/refinement_base
            return Ok((
                ty,
                Some(Refinement {
                    line: t.line,
                    col: t.col,
                    shape: "scalar".to_string(),
                    base: n.val,
                    lo: Some(lo),
                    hi: Some(hi),
                    maxlen: None,
                }),
            ));
        }
        Ok((ty, None))
    }

    /// foreign: the `trusted` token of a `trusted rust fn` declaration (its `rust` was consumed), else None.
    fn function(&mut self, foreign: Option<Tok>) -> R<Function> {
        let mut kw = self.expect_tok("fn")?;
        if let Some(t) = &foreign {
            kw = t.clone();
        }
        let name_tok = self.ident()?;
        if intwidth::of(&name_tok.val).is_some() {
            return Err(PruvError::new(
                "parse",
                name_tok.line,
                name_tok.col,
                "reserved",
                format!("{} is a builtin name", name_tok.val),
                "rename the function",
            ));
        }
        let name = name_tok.val;
        // P9b-3: an impl function's type parameters belong to its lowered name `Owner__name`; those of a generic
        // impl block come first (`impl<T> S<T> { fn f<U> .. }` is `S__f<T, U>`)
        let fowner = fn_owner(
            &self
                .impl_owner
                .as_ref()
                .map_or_else(|| name.clone(), |o| format!("{}__{}", o, name)),
        );
        let mut tparams = if self.at("<", 0) {
            self.type_params(&fowner)?
        } else {
            Vec::new()
        };
        if self.impl_owner.is_some() && !self.impl_tparams.is_empty() {
            if let Some(tp) = tparams
                .iter()
                .find(|tp| self.impl_tparams.iter().any(|q| q.name == tp.name))
            {
                return Err(PruvError::new(
                    "parse",
                    tp.line,
                    tp.col,
                    "impl_syntax",
                    format!(
                        "type parameter {} is already a parameter of the impl block",
                        tp.name
                    ),
                    "rename the parameter",
                ));
            }
            let mut all = self.impl_tparams.clone();
            all.extend(tparams);
            tparams = all;
            self.scope = tparams
                .iter()
                .enumerate()
                .map(|(i, tp)| (tp.name.clone(), generic_param(&fowner, i, tp)))
                .collect();
        }
        self.expect("(")?;
        let mut params = Vec::new();
        if let Some(owner) = self.impl_owner.clone() {
            // P9b-3: the receiver of a generic impl is `Owner<T, ..>` with the block's parameters
            let owner = if self.impl_tparams.is_empty() {
                owner
            } else {
                GType::new(
                    &owner,
                    (0..self.impl_tparams.len())
                        .map(|i| mk_param(&fowner, i, &self.impl_tparams[i].name))
                        .collect(),
                )
                .to_key()
            };
            // P9b: the receiver `self` / `inout self` / `take self` is the first parameter, typed by the impl owner
            let t0 = self.peek(0).clone();
            let moded = t0.kind == Kind::Id
                && (t0.val == "inout" || t0.val == "take")
                && self.peek(1).kind == Kind::Id
                && self.peek(1).val == "self";
            if moded || (t0.kind == Kind::Id && t0.val == "self") {
                let st = if moded {
                    self.peek(1).clone()
                } else {
                    t0.clone()
                };
                self.i += if moded { 2 } else { 1 };
                if self.at(":", 0) {
                    return Err(self.impl_syntax(
                        &st,
                        "the receiver has no type annotation (its type is the impl type)",
                        "write `self`, `inout self` or `take self`",
                    ));
                }
                let recv = if !moded {
                    Receiver::Read
                } else if t0.val == "inout" {
                    Receiver::Inout
                } else {
                    Receiver::Take
                };
                self.last_recv = recv;
                params.push(Param {
                    nominal_slice: false,
                    proof_read: false,
                    borrowed_keys: false,
                    view_source: None,
                    by_ref: false,
                    name: "self".to_string(),
                    ty: owner,
                    refine: None,
                    take: recv == Receiver::Take,
                    mode_pos: if recv == Receiver::Inout {
                        Some((t0.line, t0.col))
                    } else {
                        None
                    },
                });
                if !self.at(")", 0) {
                    self.expect(",")?;
                }
            } else {
                self.last_recv = Receiver::None;
            }
        }
        while !self.at(")", 0) {
            let mut take = false;
            let mut mode_tok: Option<Tok> = None;
            let t0 = self.peek(0).clone();
            if t0.kind == Kind::Id && t0.val == "take" && self.peek(1).kind == Kind::Id {
                if self.peek(2).kind == Kind::Op && self.peek(2).val == ":" {
                    self.bump();
                    take = true;
                } else if self.peek(1).val == "inout" && self.peek(2).kind == Kind::Id {
                    // G5: `take inout name`
                    return Err(self.inout_syntax(
                        &t0,
                        "a parameter cannot be both take and inout",
                        "keep one mode: `take name: Type` or `inout name: [i64]`",
                    ));
                } else {
                    return Err(self.foreign_syntax(
                        &t0,
                        "malformed take parameter",
                        "write `take name: Type`",
                    ));
                }
            } else if t0.kind == Kind::Id
                && t0.val == "inout"
                && !(self.peek(1).kind == Kind::Op && self.peek(1).val == ":")
            {
                // G5: contextual `inout` before a parameter name (`inout: T` is an ordinary parameter named inout)
                let mt = self.next();
                let n1 = self.peek(0).clone();
                if n1.kind != Kind::Id {
                    return Err(self.inout_syntax(
                        &mt,
                        "inout needs a parameter name",
                        "write `inout name: [i64]`",
                    ));
                }
                if (n1.val == "take" || n1.val == "inout") && self.peek(1).kind == Kind::Id {
                    return Err(self.inout_syntax(
                        &n1,
                        "a parameter has at most one mode",
                        "keep one mode: `take name: Type` or `inout name: [i64]`",
                    ));
                }
                mode_tok = Some(mt);
            }
            let pn = self.ident()?.val;
            self.expect(":")?;
            self.fixed_ok = true; // P7-1 B: a fixed-length array parameter is passed by value
                                  // A read-only usize slice uses the borrowed Vec model. Keep owned
                                  // arrays, refinements, take and inout on the usual array path.
            let (ty, refine) = if !take
                && mode_tok.is_none()
                && foreign.is_none()
                && self.at("[", 0)
                && self.at_ident("usize", 1)
                && self.at("]", 2)
            {
                self.bump();
                self.bump();
                self.bump();
                self.fixed_ok = false;
                ("array<usize>".to_string(), None)
            } else {
                self.type_r(true)?
            };
            params.push(Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name: pn,
                ty,
                refine,
                take,
                mode_pos: mode_tok.map(|t| (t.line, t.col)),
            });
            if !self.at(")", 0) {
                self.expect(",")?;
            }
        }
        self.expect(")")?;
        if self.at("cost", 0) {
            return Err(cost_syntax(self.peek(0)));
        }
        self.expect("->")?;
        self.fixed_ok = true; // P7-1 B: a fixed-length array result is returned by value
        let (ret, ret_refine) = self.type_r(true)?;
        if foreign.is_some() {
            for key in std::iter::once(&ret).chain(params.iter().map(|p| &p.ty)) {
                let ty = self.shape(GType::from_key(key), kw.line, kw.col)?;
                if matches!(ty.name.as_str(), "option" | "vec" | "result")
                    && ty
                        .args
                        .iter()
                        .any(|arg| crate::intwidth::is_wide_arg(&arg.name) || arg.name == "u8")
                {
                    return Err(self.small_int_unsupported(
                        &kw,
                        "non-i64 integer and [u16] type arguments require P11",
                    ));
                }
                if ty.name == "char" {
                    return Err(self.small_int_unsupported(
                        &kw,
                        "char in foreign signatures requires a validity check",
                    ));
                }
            }
        }
        if kw.val == "extern" {
            return Err(self.reserved_name(&kw));
        }
        let borrow_from = if self.at_ident("from", 0) && self.at("(", 1) {
            self.bump();
            self.expect("(")?;
            let mut names = Vec::new();
            while !self.at(")", 0) {
                let mut path = self.ident()?.val;
                while self.at(".", 0) {
                    self.bump();
                    path.push('.');
                    path.push_str(&self.ident()?.val);
                }
                names.push(path);
                if !self.at(")", 0) {
                    self.expect(",")?;
                }
            }
            self.expect(")")?;
            Some(names)
        } else {
            None
        };
        let mut effects = Vec::new();
        if self.at("!", 0) {
            self.bump();
            loop {
                let e = if self.at("async", 0) {
                    self.expect_tok("async")?
                } else {
                    self.ident()?
                };
                if e.val != "io"
                    && e.val != "alloc"
                    && e.val != "fs"
                    && e.val != "proc"
                    && e.val != "net"
                    && e.val != "async"
                {
                    return Err(self.err(
                        format!("unknown effect {}", repr_str(&e.val)),
                        "effects are io, alloc, fs, proc, net, async",
                        Some(&e),
                    ));
                }
                effects.push(e.val);
                if !self.at(",", 0) {
                    break;
                }
                self.bump();
            }
        }
        let (mut req, mut ens) = (Vec::new(), Vec::new());
        let mut late_req: Option<Tok> = None; // Stage 5: first requires after an ensures (rejected only in cost headers)
        while self.at("requires", 0) || self.at("ensures", 0) {
            let kt = self.next();
            let k = kt.val.clone();
            if k == "requires" && !ens.is_empty() && late_req.is_none() {
                late_req = Some(kt);
            }
            let e = self.expr()?;
            if k == "requires" {
                req.push(e);
            } else {
                ens.push(e);
            }
        }
        let decreases = self.decreases_clause()?; // G9 A0: at most one measure, after all requires/ensures
        let cost = self.cost_clause()?;
        if let (Some(_), Some(t)) = (&cost, &late_req) {
            return Err(cost_syntax(t));
        }
        let mut info: Option<ForeignInfo> = None;
        let mut body;
        if foreign.is_some() {
            if self.at("{", 0) {
                let t = self.peek(0).clone();
                return Err(self.foreign_syntax(
                    &t,
                    "a trusted rust fn has no body",
                    "end it with `= \"::path\";`",
                ));
            }
            if !self.at("=", 0) {
                let t = self.peek(0).clone();
                return Err(self.foreign_syntax(
                    &t,
                    "missing Rust path",
                    "write `= \"::std::cmp::min\";` after the contracts",
                ));
            }
            self.bump();
            let pt = self.peek(0).clone();
            if pt.kind != Kind::Str {
                return Err(self.foreign_syntax(
                    &pt,
                    "missing Rust path",
                    "write the path as a string, e.g. \"::std::cmp::min\"",
                ));
            }
            self.bump();
            let kind = if self.at_ident("check_each", 0) {
                self.bump();
                ForeignKind::CheckEach
            } else {
                ForeignKind::Direct
            };
            self.expect(";")?;
            let path = String::from_utf8_lossy(&decode_str_lit(&pt.val)).into_owned();
            info = Some(ForeignInfo {
                path,
                line: pt.line,
                col: pt.col,
                kind,
            });
            body = Vec::new();
        } else {
            body = self.block()?;
        }
        if !self.closure_consts.is_empty() {
            body.splice(..0, std::mem::take(&mut self.closure_consts).into_values());
        }
        self.scope = HashMap::new();
        Ok(Function {
            products: Vec::new(),
            borrow_from,
            borrowed_result: false,
            line: kw.line,
            col: kw.col,
            name,
            params,
            ret,
            effects,
            requires: req,
            ensures: ens,
            body,
            ret_refine,
            tparams,
            foreign: info,
            decreases,
            cost,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        })
    }

    fn cost_clause(&mut self) -> R<Option<Expr>> {
        if !self.at("cost", 0) {
            return Ok(None);
        }
        let t = self.next();
        let bad = cost_syntax;
        if ["{", "=", ";", "cost", "requires", "ensures", "decreases"]
            .contains(&self.peek(0).val.as_str())
            || self.peek(0).kind == Kind::Eof
        {
            return Err(bad(&t));
        }
        let e = self.expr().map_err(|_| bad(self.peek(0)))?;
        if ["cost", "requires", "ensures", "decreases", ",", "!", "->"]
            .contains(&self.peek(0).val.as_str())
        {
            return Err(bad(self.peek(0)));
        }
        Ok(Some(e))
    }

    fn decreases_syntax(&self, tok: &Tok, msg: &str, fix: &str) -> PruvError {
        PruvError::new("parse", tok.line, tok.col, "decreases_syntax", msg, fix)
    }

    /// G9 A0: optional `decreases Expr` of a function header (after requires/ensures, before `{` or `=`).
    /// Duplicate, empty, tuple and misplaced clauses are parse/decreases_syntax.
    fn decreases_clause(&mut self) -> R<Option<Expr>> {
        let mut expr: Option<Expr> = None;
        if self.at("decreases", 0) {
            self.bump();
            let t = self.peek(0).clone();
            if (t.kind == Kind::Op && matches!(t.val.as_str(), "{" | "=" | ";"))
                || t.kind == Kind::Eof
            {
                return Err(self.decreases_syntax(
                    &t,
                    "empty decreases clause",
                    "write one scalar measure, e.g. `decreases n`",
                ));
            }
            if self.at("(", 0) {
                // a parenthesized group with a top-level comma is a tuple measure
                let mut depth: i64 = 0;
                let mut k: usize = 0;
                loop {
                    let tk = self.peek(k).clone();
                    if tk.kind == Kind::Eof {
                        break;
                    }
                    if tk.kind == Kind::Op && (tk.val == "(" || tk.val == "[") {
                        depth += 1;
                    } else if tk.kind == Kind::Op && (tk.val == ")" || tk.val == "]") {
                        depth -= 1;
                        if depth <= 0 {
                            break;
                        }
                    } else if tk.kind == Kind::Op && tk.val == "," && depth == 1 {
                        return Err(self.decreases_syntax(
                            &tk,
                            "a decreases clause takes one scalar measure, not a tuple",
                            "combine the measures into one i64 expression, e.g. `decreases 2 * n + 1`",
                        ));
                    } else if tk.kind == Kind::Op && matches!(tk.val.as_str(), "{" | "}" | ";") {
                        break;
                    }
                    k += 1;
                }
            }
            expr = Some(self.expr()?);
            if self.at(",", 0) {
                let t = self.peek(0).clone();
                return Err(self.decreases_syntax(
                    &t,
                    "a decreases clause takes one scalar measure, not a list",
                    "combine the measures into one i64 expression, e.g. `decreases 2 * n + 1`",
                ));
            }
        }
        if self.at("decreases", 0) {
            let t = self.peek(0).clone();
            return Err(self.decreases_syntax(
                &t,
                "a function has at most one decreases clause",
                "keep a single `decreases <expr>` after requires/ensures",
            ));
        }
        if self.at("requires", 0) || self.at("ensures", 0) {
            let t = self.peek(0).clone();
            return Err(self.decreases_syntax(
                &t,
                &format!("{} must come before decreases", t.val),
                "move `decreases` after all requires/ensures clauses",
            ));
        }
        Ok(expr)
    }

    fn block(&mut self) -> R<Vec<Stmt>> {
        self.enter(1)?;
        let r = self.block_inner();
        self.leave(1);
        r
    }

    fn block_inner(&mut self) -> R<Vec<Stmt>> {
        self.expect("{")?;
        let out = self.block_rest()?;
        self.expect("}")?;
        Ok(out)
    }

    /// The statements up to the closing `}` (not consumed). P8: the statements after a `let P = e else { .. };`
    /// become the body of its pattern arm, where the binders are in scope.
    fn block_rest(&mut self) -> R<Vec<Stmt>> {
        let mut out = Vec::new();
        while !self.at("}", 0) {
            if self.peek(0).kind == Kind::Eof {
                return Err(self.err("unclosed block", "add '}'", None));
            }
            let st = self.stmt()?;
            let let_else = matches!(&st, Stmt::Match(m) if m.form == MatchForm::LetElse);
            out.push(st);
            out.append(&mut self.pending);
            if let_else {
                self.enter(1)?;
                let rest = self.block_rest();
                self.leave(1);
                let Some(Stmt::Match(m)) = out.last_mut() else {
                    unreachable!("pushed above")
                };
                let rest = rest?;
                // P9a-7: each `|` alternative is an arm with the rest of the block as its body
                for a in m.arms.iter_mut() {
                    a.body = rest.clone();
                }
                break;
            }
        }
        Ok(out)
    }

    /// P8: `if let P = e { A } [else { B } | else if ..]`, lowered by the checker to a match.
    fn if_let(&mut self) -> R<Stmt> {
        let t = self.expect_tok("if")?;
        self.expect("let")?;
        let mut arms = self.let_arms()?;
        self.expect("=")?;
        let scr = self.head_expr()?;
        let body = self.block()?;
        arms.iter_mut().for_each(|a| a.body = body.clone());
        let mut els = Vec::new();
        if self.at("else", 0) {
            self.bump();
            if self.at("if", 0) {
                self.enter(1)?;
                let r = if self.at("let", 1) {
                    self.if_let()
                } else {
                    self.if_().map(Stmt::If)
                };
                self.leave(1);
                els = vec![r?];
            } else {
                els = self.block()?;
            }
        }
        Ok(Stmt::Match(Match {
            line: t.line,
            col: t.col,
            scrutinee: scr,
            arms,
            form: MatchForm::IfLet,
            els,
            borrow: false,
            mutable_option: false,
        }))
    }

    /// P8: whether `let` at 0 starts `let P = e else { .. };` (a variant pattern, not a binding name).
    fn at_let_else(&self) -> bool {
        let p = self.peek(1);
        (p.kind == Kind::Kw && matches!(p.val.as_str(), "Some" | "None" | "Ok" | "Err" | "crate"))
            || (p.kind == Kind::Id && (self.at("(", 2) || self.at("::", 2)))
            // P9a-7: a literal, slice or nested pattern (R-6u-8, R-6u-9)
            || matches!(p.kind, Kind::Int | Kind::Str)
            || (p.kind == Kind::Op && p.val == "[")
            || (p.kind == Kind::Op && p.val == "-" && self.peek(2).kind == Kind::Int)
            || self.at("true", 1)
            || self.at("false", 1)
    }

    /// Contextual `par {`: members must be semicolon-terminated calls, with no trailing semicolon.
    fn par_stmt(&mut self) -> R<Stmt> {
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

    // ---- statements ----
    fn stmt(&mut self) -> R<Stmt> {
        let t = self.peek(0).clone();
        let (l, c) = (t.line, t.col);
        if t.kind == Kind::Id && t.val == "par" && self.at("{", 1) {
            return self.par_stmt();
        }
        if self.at("let", 0) && self.at_let_else() {
            // P8: `let P = e else { .. };`; block_rest moves the following statements into the pattern arm
            self.bump();
            let arms = self.let_arms()?;
            self.expect("=")?;
            let scr = self.expr()?;
            if !self.at("else", 0) {
                let n = self.peek(0).clone();
                return Err(PruvError::new(
                    "parse",
                    n.line,
                    n.col,
                    "let_else_syntax",
                    "a variant pattern in let needs an else block",
                    "write `let Some(x) = e else { return ..; };`",
                ));
            }
            self.bump();
            let els = self.block()?;
            self.expect(";")?;
            return Ok(Stmt::Match(Match {
                line: l,
                col: c,
                scrutinee: scr,
                arms,
                form: MatchForm::LetElse,
                els,
                borrow: false,
                mutable_option: false,
            }));
        }
        if self.at("if", 0) && self.at("let", 1) {
            return self.if_let();
        }
        if self.at("let", 0) && self.at("(", 1) {
            // P6: `let (a, mut b, _): (A, B, C) = e;` lowers to a temporary and one field let per binder.
            self.bump();
            let pat = self.tuple_pat()?;
            let TuplePat::Tuple(pl, pc, pats) = pat else {
                unreachable!("pattern starts with `(`")
            };
            if !self.at(":", 0) {
                return Err(PruvError::new(
                    "parse",
                    pl,
                    pc,
                    "tuple_needs_type",
                    "a destructuring let needs the tuple type",
                    "write `let (a, b): (i64, i64) = e;`",
                ));
            }
            self.bump();
            let (g, refine) = self.type_g(false)?;
            if refine.is_some() {
                return Err(self.err(
                    "a destructuring let cannot carry a refinement",
                    "drop the refinement",
                    None,
                ));
            }
            self.expect("=")?;
            let value = self.expr()?;
            self.expect(";")?;
            let tmp = format!("pruv_tup_d{}", self.tup_tmp);
            self.tup_tmp += 1;
            let mut lets = Vec::new();
            let shape = self.shape(g.clone(), pl, pc)?;
            Self::type_pat(&shape, &pats, pl, pc, &mut lets)?;
            let save = std::mem::take(&mut self.pending);
            self.lower_pat(&tmp, pats, pl, pc);
            // fill each lowered let with its component type, in lowering order
            let mut lowered = std::mem::take(&mut self.pending);
            for (st, ty) in lowered.iter_mut().zip(lets.into_iter()) {
                if let Stmt::Let(lt) = st {
                    lt.ty = ty;
                }
            }
            // an owned component (str, a buffer, a Vec, or a tuple holding one) is moved out of its temporary, which
            // is then a `let mut` the existing field-move rule consumes
            let mut movers: Vec<String> = Vec::new();
            for st in lowered.iter_mut() {
                let Stmt::Let(lt) = st else { continue };
                if !owned_key(&lt.ty) {
                    continue;
                }
                let Expr::FieldAccess(fa) = &lt.value else {
                    continue;
                };
                let Expr::Var(v) = &*fa.base else { continue };
                movers.push(v.name.clone());
                lt.value = Expr::Move(Move {
                    line: fa.line,
                    col: fa.col,
                    name: v.name.clone(),
                    fields: vec![fa.field.clone()],
                    ty: None,
                });
            }
            for st in lowered.iter_mut() {
                if let Stmt::Let(lt) = st {
                    if movers.contains(&lt.name) {
                        lt.mutable = true;
                    }
                }
            }
            self.pending = save;
            self.pending.append(&mut lowered);
            return Ok(Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line: l,
                col: c,
                mutable: movers.contains(&tmp),
                name: tmp,
                ty: g.to_key(),
                value,
                refine: None,
            }));
        }
        let ghost = self.at_ident("ghost", 0) && self.at("let", 1);
        if ghost || self.at("let", 0) {
            if ghost {
                self.bump();
            }
            self.bump();
            let mut mutable = false;
            if self.at("mut", 0) {
                self.bump();
                mutable = true;
            }
            let n = self.ident()?.val;
            let (ty, refine) = if self.at(":", 0) {
                self.bump();
                self.fixed_ok = true;
                self.type_r(true)?
            } else if !ghost && self.at("=", 0) && self.at_ident("inout", 1) {
                (String::new(), None)
            } else {
                return Err(self.err(
                    "let needs a type annotation",
                    format!("write `let {}: i64 = ...;`", n),
                    None,
                ));
            };
            self.expect("=")?;
            let value = if self.at_ident("inout", 0) {
                let t = self.next();
                Expr::InoutArg(InoutArg {
                    line: t.line,
                    col: t.col,
                    expr: Box::new(self.place_operand()?),
                    ty: None,
                    fill_range: None,
                    post_refine: Vec::new(),
                })
            } else {
                self.expr()?
            };
            self.expect(";")?;
            return Ok(Stmt::Let(Let {
                ghost,
                borrowed: false,
                line: l,
                col: c,
                name: n,
                mutable,
                ty,
                value,
                refine,
            }));
        }
        if self.at("if", 0) {
            return Ok(Stmt::If(self.if_()?));
        }
        if self.peek(0).kind == Kind::Op && self.peek(0).val.starts_with('\'') {
            // P5: `'label: while ...` or `'label: for x in ...`
            let lab = self.next();
            self.expect(":")?;
            let name = lab.val[1..].to_string();
            // P15: a pair binder labels only an iterator loop `for (a, b) in P.iter()..` (not a map iteration)
            let pair_iter = self.at("for", 0)
                && self.at("(", 1)
                && self.at(")", 5)
                && self.at("in", 6)
                && self.iter_place_len_at(7).is_some();
            if !(self.at("while", 0)
                || self.at("loop", 0)
                || (self.at("for", 0) && !self.at("(", 1))
                || pair_iter)
            {
                return Err(PruvError::new(
                    "parse",
                    lab.line,
                    lab.col,
                    "loop_label_target",
                    "a loop label must be followed by `while`, `loop` or `for x in ...`",
                    "labeled blocks are not available; label a while, loop or for loop",
                ));
            }
            let mut st = self.stmt()?;
            let w = match &mut st {
                Stmt::While(w) => w,
                Stmt::If(i) => match i.then.last_mut() {
                    Some(Stmt::While(w)) => w,
                    _ => unreachable!("for lowering ends with its while"),
                },
                _ => unreachable!("labeled statement is a loop"),
            };
            w.label = Some(name);
            return Ok(st);
        }
        if self.at("break", 0) || self.at("continue", 0) {
            let k = self.next();
            let label = if self.peek(0).kind == Kind::Op && self.peek(0).val.starts_with('\'') {
                Some(self.next().val[1..].to_string())
            } else {
                None
            };
            if !self.at(";", 0) {
                // A value after `break` is break_value; a missing `;` (`break }`) is plain jump syntax.
                let ends = self.at("}", 0) || self.peek(0).kind == Kind::Eof;
                let (code, msg, hint) = if k.val == "break" && !ends {
                    ("break_value", "`break` with a value is not available",
                     "only `loop` can break with a value and `loop` is not available; assign the value to a `let mut` before `break;`")
                } else {
                    (
                        "loop_jump_syntax",
                        "`break` and `continue` take an optional label and then `;`",
                        "write `break;`, `continue;`, `break 'label;` or `continue 'label;`",
                    )
                };
                return Err(PruvError::new("parse", k.line, k.col, code, msg, hint));
            }
            self.bump();
            let j = Jump {
                line: l,
                col: c,
                label,
            };
            return Ok(if k.val == "break" {
                Stmt::Break(j)
            } else {
                Stmt::Continue(j)
            });
        }
        if self.at("while", 0) || self.at("loop", 0) {
            // SD-LANG-4 (R-6r-4): `loop invariant .. decreases m { }` is `while true` with the bare mark
            let bare = self.next().val == "loop";
            // P8b: `while let P = e` is the loop `while true` whose body is the head match (MatchForm::WhileLet)
            let head = if !bare && self.at("let", 0) {
                self.bump();
                let arms = self.let_arms()?;
                self.expect("=")?;
                Some((arms, self.head_expr()?))
            } else {
                None
            };
            let cond = match head {
                _ if bare => Expr::BoolLit(BoolLit {
                    line: l,
                    col: c,
                    value: true,
                    ty: None,
                }),
                Some(_) => Expr::BoolLit(BoolLit {
                    line: l,
                    col: c,
                    value: true,
                    ty: None,
                }),
                None => self.head_expr()?,
            };
            let mut invs = Vec::new();
            let mut dec: Option<Expr> = None;
            while self.at("invariant", 0) || self.at("decreases", 0) {
                let k = self.next();
                if k.val == "invariant" {
                    invs.push(self.expr()?);
                } else {
                    if dec.is_some() {
                        return Err(self.err("only one decreases clause", "", Some(&k)));
                    }
                    dec = Some(self.expr()?);
                }
            }
            let dec = match dec {
                Some(d) => d,
                None => {
                    if bare {
                        return Err(PruvError::new("parse", l, c, "loop_unsupported",
                            "`loop { }` needs a `decreases <expr>` clause: every loop needs a measure",
                            "write `loop invariant .. decreases m { }` with a `break` or `return` inside"));
                    }
                    return Err(self.err(
                        "while loop needs a `decreases <expr>` clause",
                        "add `decreases n - i` before '{'",
                        None,
                    ));
                }
            };
            let mut body = self.block()?;
            if let Some((mut arms, scrutinee)) = head {
                arms.iter_mut().for_each(|a| a.body = body.clone());
                body = vec![Stmt::Match(Match {
                    line: l,
                    col: c,
                    scrutinee,
                    arms,
                    form: MatchForm::WhileLet,
                    els: vec![Stmt::Break(Jump {
                        line: l,
                        col: c,
                        label: None,
                    })],
                    borrow: false,
                    mutable_option: false,
                })];
            }
            return Ok(Stmt::While(While {
                line: l,
                col: c,
                cond,
                invariants: invs,
                decreases: dec,
                body,
                for_head: None,
                label: None,
                bare,
            }));
        }
        if self.at("for", 0) && self.at("(", 1) {
            self.bump();
            self.expect("(")?;
            let key_tok = self.ident()?;
            self.expect(",")?;
            let val_tok = self.ident()?;
            self.expect(")")?;
            self.expect("in")?;
            if self.iter_place_len().is_some() {
                // P15: `for (i, x) in P.iter().enumerate()` / `for (x, y) in P.iter().zip(Q.iter())`
                return self.for_iter(l, c, vec![key_tok, val_tok]);
            }
            let (key, val) = (key_tok.val, val_tok.val);
            let place = self.map_iteration_place()?;
            let mut invariants = Vec::new();
            while self.at("invariant", 0) {
                self.bump();
                invariants.push(self.expr()?);
            }
            let body = self.block()?;
            return Ok(Stmt::ForMap(ForMap {
                line: l,
                col: c,
                key,
                val,
                place,
                invariants,
                body,
            }));
        }
        if self.at("for", 0) {
            if self.peek(1).kind == Kind::Id && self.at("in", 2) {
                self.bump();
                let var = self.ident()?;
                self.bump();
                return self.for_loop(l, c, var);
            }
            return Err(self.reserved_name(&t));
        }
        if self.at("return", 0) {
            self.bump();
            if self.at(";", 0) {
                self.bump();
                return Ok(Stmt::Return(Return {
                    line: l,
                    col: c,
                    value: None,
                }));
            }
            let v = self.expr()?;
            self.expect(";")?;
            return Ok(Stmt::Return(Return {
                line: l,
                col: c,
                value: Some(v),
            }));
        }
        if self.at("assert", 0) {
            self.bump();
            let v = self.expr()?;
            self.expect(";")?;
            return Ok(Stmt::Assert(Assert {
                line: l,
                col: c,
                cond: v,
                origin_code: None,
                origin_what: None,
                reveal: None,
                reveal_scope: None,
            }));
        }
        if self.peek(0).kind == Kind::Id
            && self.peek(0).val == "reveal"
            && (self.peek(1).kind == Kind::Id || self.at("crate", 1))
        {
            // P13o: `reveal F;` is a proof-only statement (an assert of true that carries the revealed function)
            self.bump();
            let mut names = Vec::new();
            loop {
                let nt = self.peek(0).clone();
                let name = if self.at("crate", 0) {
                    let (_, segs) = self.crate_path(false)?;
                    format!("crate::{}", segs.join("::"))
                } else {
                    self.ident()?.val
                };
                names.push((name, nt.line, nt.col));
                if !self.at(",", 0) {
                    break;
                }
                self.bump();
            }
            let truth = Expr::BoolLit(BoolLit {
                line: l,
                col: c,
                value: true,
                ty: None,
            });
            if !self.at("in", 0) {
                if names.len() > 1 {
                    return Err(self.err(
                        "a reveal statement names one function; several names need a block",
                        "write `reveal F; reveal G;` or `reveal F, G in { .. }`",
                        None,
                    ));
                }
                self.expect(";")?;
                return Ok(Stmt::Assert(Assert {
                    line: l,
                    col: c,
                    cond: truth,
                    origin_code: None,
                    origin_what: None,
                    reveal: names.pop(),
                    reveal_scope: None,
                }));
            }
            // R-6o-8: `reveal F, G in { .. }` holds the equations only inside the block. It lowers to the scoped
            // reveals, the block's statements and an end marker; the block has no code of its own, so a `let`
            // directly in it (whose scope would end at the block) is rejected.
            self.bump();
            let body = self.block()?;
            for st in &body {
                if matches!(st, Stmt::Let(_))
                    || matches!(st, Stmt::Match(m) if m.form == MatchForm::LetElse)
                {
                    let (sl, sc) = st.position();
                    let t = Tok {
                        line: sl,
                        col: sc,
                        ..self.peek(0).clone()
                    };
                    return Err(self.err("a `let` cannot stand directly in a `reveal .. in { }` block: the block emits no code, so the binding would outlive it",
                        "declare the binding before the block, or put the statements that need it in an inner `if` / loop", Some(&t)));
                }
            }
            let scope = Some((l, c));
            let mut out: Vec<Stmt> = names
                .into_iter()
                .map(|n| {
                    Stmt::Assert(Assert {
                        line: l,
                        col: c,
                        cond: truth.clone(),
                        origin_code: None,
                        origin_what: None,
                        reveal: Some(n),
                        reveal_scope: scope,
                    })
                })
                .collect();
            out.extend(body);
            let (el, ec) = (self.peek(0).line, self.peek(0).col);
            out.push(Stmt::Assert(Assert {
                line: el,
                col: ec,
                cond: Expr::BoolLit(BoolLit {
                    line: el,
                    col: ec,
                    value: true,
                    ty: None,
                }),
                origin_code: None,
                origin_what: None,
                reveal: None,
                reveal_scope: scope,
            }));
            let first = out.remove(0);
            let mut rest = out;
            rest.append(&mut self.pending);
            self.pending = rest;
            return Ok(first);
        }
        if self.at("match", 0) {
            self.bump();
            let scr = self.expr()?;
            self.expect("{")?;
            let mut arms = Vec::new();
            while !self.at("}", 0) {
                let alts = self.arm_alts()?;
                let guard = self.arm_guard()?;
                self.expect("=>")?;
                let mut body = self.block()?;
                if let Some(g) = guard {
                    // P9a-7: a guard is the marker statement `@arm_guard(g);` in front of the body (Checker::pattern_match)
                    let (gl, gc) = (g.line(), g.col());
                    body.insert(
                        0,
                        Stmt::ExprStmt(ExprStmt {
                            line: gl,
                            col: gc,
                            expr: Expr::Call(Call {
                                line: gl,
                                col: gc,
                                name: crate::ast::ARM_GUARD.into(),
                                args: vec![g],
                                ty: None,
                                targs: None,
                                inst: None,
                                old: None,
                                opaque_c: false,
                                ens_c: false,
                            }),
                        }),
                    );
                }
                for mut arm in alts {
                    arm.body = body.clone();
                    arms.push(arm);
                }
                if self.at(",", 0) {
                    self.bump();
                }
            }
            self.expect("}")?;
            return Ok(Stmt::Match(Match {
                line: l,
                col: c,
                scrutinee: scr,
                arms,
                form: MatchForm::Match,
                els: Vec::new(),
                borrow: false,
                mutable_option: false,
            }));
        }
        let deref = self.at("*", 0) && self.at("=", 2);
        if deref || t.kind == Kind::Id && self.at("=", 1) {
            let n = if deref {
                self.bump();
                self.ident()?.val
            } else {
                self.next().val
            };
            self.expect("=")?;
            let v = self.expr()?;
            self.expect(";")?;
            return Ok(Stmt::Assign(Assign {
                line: l,
                col: c,
                name: n,
                value: v,
                deref,
            }));
        }
        if t.kind == Kind::Id && self.at("[", 1) {
            // It may also be an index assignment
            let save = self.i;
            let n = self.next().val;
            self.bump();
            let idx = self.expr()?;
            if self.at("..", 0) {
                self.bump();
                let end = self.expr()?;
                self.expect("]")?;
                self.expect(".")?;
                if !self.at_ident("copy_from_slice", 0) {
                    return Err(self.err(
                        "expected copy_from_slice after a destination range",
                        "use dst[a..b].copy_from_slice(&src[c..d]);",
                        None,
                    ));
                }
                self.bump();
                self.expect("(")?;
                self.expect("&")?;
                let source = self.ident()?;
                self.expect("[")?;
                let start = self.expr()?;
                self.expect("..")?;
                let limit = self.expr()?;
                self.expect("]")?;
                self.expect(")")?;
                self.expect(";")?;
                let dst = Expr::Var(Var {
                    line: l,
                    col: c,
                    name: n,
                    ty: None,
                });
                let dst = Expr::InoutArg(InoutArg {
                    line: l,
                    col: c,
                    expr: Box::new(dst),
                    ty: None,
                    fill_range: None,
                    post_refine: Vec::new(),
                });
                let src = Expr::Var(Var {
                    line: source.line,
                    col: source.col,
                    name: source.val,
                    ty: None,
                });
                let expr = crate::closures::call(
                    l,
                    c,
                    "pruv_copy_slices",
                    vec![dst, idx, end, src, start, limit],
                );
                return Ok(Stmt::ExprStmt(ExprStmt {
                    line: l,
                    col: c,
                    expr,
                }));
            }
            self.expect("]")?;
            if self.at("=", 0) {
                self.bump();
                let v = self.expr()?;
                self.expect(";")?;
                return Ok(Stmt::IndexAssign(IndexAssign {
                    line: l,
                    col: c,
                    name: n,
                    index: idx,
                    value: v,
                    elem_refine: None,
                    fields: Vec::new(),
                }));
            }
            self.i = save;
        }
        if t.kind == Kind::Id && self.at(".", 1) {
            // Field assignment `p.a.b = e;`, otherwise an expression statement
            let save = self.i;
            let n = self.next().val;
            let mut path = Vec::new();
            while self.at(".", 0) {
                self.bump();
                path.push(self.field_ident()?.val);
            }
            if self.at("=", 0) {
                self.bump();
                let v = self.expr()?;
                self.expect(";")?;
                return Ok(Stmt::FieldAssign(FieldAssign {
                    line: l,
                    col: c,
                    name: n,
                    fields: path,
                    value: v,
                    ref_store: false,
                }));
            }
            if self.at("[", 0) {
                // LG4: element write through a field place `p.a.b[i] = e;` (one index level)
                self.bump();
                let idx = self.expr()?;
                self.expect("]")?;
                if self.at("=", 0) {
                    self.bump();
                    let v = self.expr()?;
                    self.expect(";")?;
                    return Ok(Stmt::IndexAssign(IndexAssign {
                        line: l,
                        col: c,
                        name: n,
                        index: idx,
                        value: v,
                        elem_refine: None,
                        fields: path,
                    }));
                }
            }
            self.i = save;
        }
        let e = self.expr()?;
        self.expect(";")?;
        Ok(Stmt::ExprStmt(ExprStmt {
            line: l,
            col: c,
            expr: e,
        }))
    }

    /// P4: a `for` bound or iterated place. An uppercase binding followed by the body block is a variable, not a
    /// struct literal.
    /// L-gaps 14 (4.4t-RV): the head is `( .. ) . rev ( )` with a top-level `..` inside the parentheses.
    fn for_rev_head(&self) -> bool {
        if !self.at("(", 0) {
            return false;
        }
        let (mut depth, mut k, mut range) = (0usize, 0usize, false);
        loop {
            let t = self.peek(k);
            if t.kind == Kind::Eof {
                return false;
            }
            if t.kind != Kind::Op {
                k += 1;
                continue;
            }
            match t.val.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                ".." if depth == 1 => range = true,
                _ => {}
            }
            k += 1;
        }
        range
            && self.at(".", k + 1)
            && self.at_ident("rev", k + 2)
            && self.at("(", k + 3)
            && self.at(")", k + 4)
    }

    fn for_operand(&mut self) -> R<Expr> {
        let name = self.peek(0);
        if name.kind == Kind::Id
            && is_upper(&name.val)
            && !self.consts.contains_key(&name.val)
            && (self.at("{", 1) || self.at("invariant", 1))
        {
            let name = self.next();
            return Ok(Expr::Var(Var {
                line: name.line,
                col: name.col,
                name: name.val,
                ty: None,
            }));
        }
        self.add()
    }

    /// P4: `for i in a..b { ... }` and `for x in v { ... }`, lowered here to the `while` CFG so drops, borrow
    /// write-back and invariants take the one `while` path:
    ///
    /// ```text
    /// if true {                                        if true {
    ///   let S: T = a; let E: T = b;                      let E: i64 = len(v);
    ///   let mut i: T = S;                                let mut K: i64 = 0;
    ///   while i < E                                      while K < E
    ///     invariant S <= i && (i <= E || i == S)           invariant 0 <= K && K <= E
    ///     invariant <user>                                 invariant <user>
    ///     decreases E - i                                  decreases E - K
    ///   { body; i = i + 1; }                             { let x: _ = v[K]; body; K = K + 1; }
    /// }                                                }
    /// ```
    ///
    /// The bounds are evaluated once, `a` before `b`. `T` (written `i64` here) is resolved by the checker from the
    /// bounds; the checker also makes `i` read-only in the body except for the synthesized step, holds `v` read-only,
    /// and turns a `Vec` element read into `vec_get`. The `if true` scope drops the hidden names after the loop.
    fn for_loop(&mut self, l: i64, c: i64, var: Tok) -> R<Stmt> {
        if self.iter_place_len().is_some() {
            return self.for_iter(l, c, vec![var]);
        }
        let rev = self.for_rev_head();
        if rev {
            self.bump();
        }
        let shared = !rev && self.at("&", 0);
        if shared {
            self.bump();
        }
        let first = self.for_operand()?;
        let range = !shared && self.at("..", 0);
        if rev && !range {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "`.rev()` in a for loop takes a half-open range `(a..b).rev()`",
                "reverse a slice or Vec with `v.iter().rev()` (R-6q-4)",
            ));
        }
        let end = if range {
            self.bump();
            if self.at("=", 0) {
                return Err(PruvError::new(
                    "parse",
                    l,
                    c,
                    "for_iterable",
                    "a for loop takes a half-open range `a..b`; `a..=b` is not available",
                    "write `a..b + 1` with a proof that b + 1 is in range",
                ));
            }
            Some(self.for_operand()?)
        } else {
            None
        };
        if rev {
            self.expect_tok(")")?;
            self.expect_tok(".")?;
            self.bump(); // `rev`, seen by for_rev_head
            self.expect_tok("(")?;
            self.expect_tok(")")?;
        }
        let mut user_invs = Vec::new();
        while self.at("invariant", 0) {
            self.bump();
            user_invs.push(self.expr()?);
        }
        if self.at("decreases", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_decreases",
                "a for loop generates its own measure; remove the decreases clause",
                "",
            ));
        }
        if !self.at("{", 0) {
            return Err(PruvError::new("parse", l, c, "for_iterable",
                "a for loop iterates a half-open range `a..b` or a slice/Vec place `v`",
                "iterate `v.iter()` with one adapter: `.enumerate()`, `.zip(w.iter())` or `.rev()` (R-6q-4); map and filter are P15-2"));
        }
        let mut body = self.block()?;
        let var_ = |name: &str| {
            Expr::Var(Var {
                line: l,
                col: c,
                name: name.to_string(),
                ty: None,
            })
        };
        let lit = |v: &str| {
            Expr::IntLit(IntLit {
                line: l,
                col: c,
                value: v.to_string(),
                ty: None,
                kind: Default::default(),
            })
        };
        let bin = |op: &str, a: Expr, b: Expr| {
            Expr::Binary(Binary {
                line: l,
                col: c,
                op: op.to_string(),
                left: Box::new(a),
                right: Box::new(b),
                ty: None,
            })
        };
        let let_ = |name: &str, mutable: bool, value: Expr, line: i64, col: i64| {
            Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name: name.to_string(),
                mutable,
                ty: "i64".to_string(),
                value,
                refine: None,
            })
        };
        let end_name = format!("__pruv_for_end_{l}_{c}");
        let mut lets = Vec::new();
        // R-6q-2: a slice loop also keeps `len(P) == E`, so a write to a sibling place (not P) cannot lose the bound
        let mut len_inv = None;
        let (counter, lower) = match end {
            Some(end) if rev => {
                // L-gaps 14 (4.4t-RV): `for i in (a..b).rev()` counts a hidden K down from E; the body binds
                // `i = K - 1`, so it runs for i = b-1 .. a (the loop is entered only when S < K)
                let start_name = format!("__pruv_for_start_{l}_{c}");
                let counter = format!("__pruv_for_r_{l}_{c}");
                lets.push(let_(&start_name, false, first, l, c));
                lets.push(let_(&end_name, false, end, l, c));
                lets.push(let_(&counter, true, var_(&end_name), l, c));
                body.insert(
                    0,
                    let_(
                        &var.val,
                        false,
                        bin("-", var_(&counter), lit("1")),
                        var.line,
                        var.col,
                    ),
                );
                (counter, var_(&start_name))
            }
            Some(end) => {
                let start_name = format!("__pruv_for_start_{l}_{c}");
                lets.push(let_(&start_name, false, first, l, c));
                lets.push(let_(&end_name, false, end, l, c));
                lets.push(let_(&var.val, true, var_(&start_name), var.line, var.col));
                (var.val.clone(), var_(&start_name))
            }
            None => {
                let mut place = &first;
                while let Expr::FieldAccess(f) = place {
                    place = &f.base;
                }
                if !matches!(place, Expr::Var(_)) {
                    return Err(PruvError::new("parse", first.line(), first.col(), "for_iterable",
                        "a for loop iterates a half-open range `a..b` or a slice/Vec place `v` (a binding or field path)",
                        "bind the collection to a local first, then `for x in v` or `for x in v.iter()` (R-6q-4)"));
                }
                let counter = format!("__pruv_for_i_{l}_{c}");
                let len = Expr::Call(Call {
                    line: l,
                    col: c,
                    name: "len".to_string(),
                    args: vec![first.clone()],
                    ty: None,
                    targs: None,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                });
                len_inv = Some(bin("==", len.clone(), var_(&end_name)));
                lets.push(let_(&end_name, false, len, l, c));
                lets.push(let_(&counter, true, lit("0"), l, c));
                let read = Expr::Index(Index {
                    line: l,
                    col: c,
                    array: Box::new(first),
                    index: Box::new(var_(&counter)),
                    ty: None,
                });
                body.insert(0, let_(&var.val, false, read, var.line, var.col));
                (counter, lit("0"))
            }
        };
        body.push(Stmt::Assign(Assign {
            line: l,
            col: c,
            name: counter.clone(),
            value: bin(if rev { "-" } else { "+" }, var_(&counter), lit("1")),
            deref: false,
        }));
        let i = || var_(&counter);
        let e = || var_(&end_name);
        let mut invariants = vec![if rev {
            bin(
                "&&",
                bin("<=", i(), e()),
                bin("||", bin("<=", lower.clone(), i()), bin("==", i(), e())),
            )
        } else if range {
            bin(
                "&&",
                bin("<=", lower.clone(), i()),
                bin("||", bin("<=", i(), e()), bin("==", i(), lower.clone())),
            )
        } else {
            bin("&&", bin("<=", lower.clone(), i()), bin("<=", i(), e()))
        }];
        invariants.extend(len_inv);
        for mut inv in user_invs {
            if !range {
                for_index_rewrite(&mut inv, &var.val, &counter);
            } else if rev {
                for_var_rewrite(&mut inv, &var.val, &counter);
            }
            invariants.push(inv);
        }
        let (cond, decreases) = if rev {
            (bin("<", lower.clone(), i()), bin("-", i(), lower.clone()))
        } else {
            (bin("<", i(), e()), bin("-", e(), i()))
        };
        lets.push(Stmt::While(While {
            line: l,
            col: c,
            cond,
            invariants,
            decreases,
            body,
            for_head: Some(ForHead {
                var: var.val,
                counter,
                slice: !range,
                rev,
                kind: if shared {
                    ForKind::Shared
                } else {
                    ForKind::Plain
                },
                mutable: false,
            }),
            label: None,
            bare: false,
        }));
        Ok(Stmt::If(If {
            capacity_guard: false,
            line: l,
            col: c,
            cond: Expr::BoolLit(BoolLit {
                line: l,
                col: c,
                value: true,
                ty: None,
            }),
            then: lets,
            els: Vec::new(),
        }))
    }

    /// The cursor is a byte offset for nonempty delimiters. For the empty string delimiter
    /// zero denotes the leading empty piece, offsets 1..=len encode a scalar starting one byte
    /// earlier, and len+1 denotes the trailing empty piece. len+2 is exhausted in both cases.
    fn for_split(
        &mut self,
        line: i64,
        col: i64,
        binders: Vec<Tok>,
        source: Expr,
        method: &str,
    ) -> R<Stmt> {
        let lines = method == "lines";
        let bytes = method == "split_byte";
        if binders.len() != 1 {
            return Err(PruvError::new(
                "parse",
                line,
                col,
                "for_iterable",
                "split binds a single view",
                "",
            ));
        }
        let binder = &binders[0];
        self.expect_tok("(")?;
        let borrowed_set = !lines && !bytes && self.at("&", 0);
        if borrowed_set {
            self.bump();
        }
        let set = !lines && !bytes && self.at("[", 0);
        let mut pats = Vec::new();
        if set {
            self.bump();
            while !self.at("]", 0) {
                pats.push(self.expr()?);
                if !self.at(",", 0) {
                    break;
                }
                self.bump();
            }
            self.expect_tok("]")?;
        } else if !lines {
            let pat = self.expr()?;
            if borrowed_set && crate::check::place_root(&pat).is_none() {
                return Err(PruvError::new(
                    "parse",
                    line,
                    col,
                    "for_iterable",
                    "a borrowed split delimiter must be a character array place or literal",
                    "",
                ));
            }
            pats.push(pat);
        }
        self.expect_tok(")")?;
        let mut user = Vec::new();
        while self.at("invariant", 0) {
            self.bump();
            user.push(self.expr()?);
        }
        if self.at("decreases", 0) {
            return Err(PruvError::new(
                "parse",
                line,
                col,
                "for_decreases",
                "a for loop generates its own measure",
                "",
            ));
        }
        let mut body = self.block()?;
        let var = |name: &str| {
            Expr::Var(Var {
                line,
                col,
                name: name.into(),
                ty: None,
            })
        };
        let num = |n: i64| {
            Expr::IntLit(IntLit {
                line,
                col,
                value: n.to_string(),
                ty: None,
                kind: LitKind::Int,
            })
        };
        let bin = |op: &str, a, b| {
            Expr::Binary(Binary {
                line,
                col,
                op: op.into(),
                left: Box::new(a),
                right: Box::new(b),
                ty: None,
            })
        };
        let call = |name: &str, args| {
            Expr::Call(Call {
                line,
                col,
                name: name.into(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        let binding = |name: &str, ty: &str, mutable, value| {
            Stmt::Let(Let {
                line,
                col,
                name: name.into(),
                ty: ty.into(),
                value,
                mutable,
                borrowed: false,
                ghost: false,
                refine: None,
            })
        };
        let cursor = format!("__pruv_for_i_{line}_{col}");
        let end = format!("__pruv_for_end_{line}_{col}");
        let hi = format!("__pruv_split_hi_{line}_{col}");
        let next = format!("__pruv_split_next_{line}_{col}");
        let mut args = vec![source.clone(), var(&cursor)];
        let mut outer = Vec::new();
        for (k, pat) in pats.into_iter().enumerate() {
            if borrowed_set && !set {
                args.push(pat);
                continue;
            }
            let name = format!("__pruv_split_pat_{line}_{col}_{k}");
            args.push(var(&name));
            outer.push(binding(
                &name,
                if bytes {
                    "u8"
                } else if set {
                    "char"
                } else {
                    "_"
                },
                false,
                pat,
            ));
        }
        let intrinsic = |what: &str, a| {
            call(
                &format!(
                    "pruv_split_{what}{}",
                    if bytes {
                        "_byte"
                    } else if lines {
                        "_lines"
                    } else if set {
                        "_set"
                    } else if borrowed_set {
                        "_ref"
                    } else {
                        ""
                    }
                ),
                a,
            )
        };
        let lo = intrinsic("lo", args.clone());
        body.insert(
            0,
            binding(
                &binder.val,
                if bytes { "@ref<array_u8>" } else { "@ref<str>" },
                false,
                call("subview", vec![source.clone(), lo, var(&hi)]),
            ),
        );
        body.insert(0, binding(&hi, "i64", false, intrinsic("hi", args.clone())));
        args.push(var(&hi));
        // The continue edge executes the step after the body scope has dropped.
        body.insert(
            2,
            Stmt::Assign(Assign {
                line,
                col,
                name: next.clone(),
                deref: false,
                value: intrinsic("next", args),
            }),
        );
        body.push(Stmt::Assign(Assign {
            line,
            col,
            name: cursor.clone(),
            deref: false,
            value: var(&next),
        }));
        outer.push(binding(&next, "i64", true, num(0)));
        let limit = || {
            let len = call("len", vec![source.clone()]);
            if lines {
                len
            } else {
                bin("+", len, num(2))
            }
        };
        outer.push(binding(&end, "i64", false, limit()));
        outer.push(binding(&cursor, "i64", true, num(0)));
        let mut invariants = vec![
            bin(
                "&&",
                bin("<=", num(0), var(&cursor)),
                bin("<=", var(&cursor), var(&end)),
            ),
            bin("==", limit(), var(&end)),
        ];
        for inv in &mut user {
            for_index_rewrite(inv, &binder.val, &cursor);
        }
        invariants.extend(user);
        outer.push(Stmt::While(While {
            line,
            col,
            cond: bin("<", var(&cursor), var(&end)),
            invariants,
            decreases: bin("-", var(&end), var(&cursor)),
            body,
            for_head: Some(ForHead {
                var: binder.val.clone(),
                counter: cursor,
                slice: true,
                rev: false,
                kind: ForKind::Split,
                mutable: false,
            }),
            label: None,
            bare: false,
        }));
        Ok(Stmt::If(If {
            capacity_guard: false,
            line,
            col,
            cond: Expr::BoolLit(BoolLit {
                line,
                col,
                value: true,
                ty: None,
            }),
            then: outer,
            els: Vec::new(),
        }))
    }

    /// P15: the head `P.iter()` with `P` a binding or field path: the number of tokens of `P` when the tokens from
    /// here are `Id (. Id)* . iter ( )`.
    fn iter_place_len(&self) -> Option<usize> {
        self.iter_place_len_at(0)
    }

    fn iter_place_len_at(&self, b: usize) -> Option<usize> {
        if self.peek(b).kind != Kind::Id {
            return None;
        }
        let mut k = 1;
        loop {
            if self.at(".", b + k)
                && (self.at_ident("split", b + k + 1)
                    || self.at_ident("split_byte", b + k + 1)
                    || self.at_ident("lines", b + k + 1))
                && self.at("(", b + k + 2)
            {
                return Some(k);
            }
            if self.at(".", b + k)
                && (self.at_ident("iter", b + k + 1)
                    || self.at_ident("iter_mut", b + k + 1)
                    || self.at_ident("chars", b + k + 1)
                    || self.at_ident("char_indices", b + k + 1)
                    || self.at_ident("to_lowercase", b + k + 1)
                    || self.at_ident("encode_utf16", b + k + 1))
                && self.at("(", b + k + 2)
                && self.at(")", b + k + 3)
            {
                return Some(k);
            }
            // R-6q-6a (SD-LANG-7): a tuple index `p.0` is a field step like a named field
            let step = self.peek(b + k + 1);
            // (any integer token: a malformed index such as `p.00` reaches field_ident's `parse/tuple_index`)
            let tuple_ix = step.kind == Kind::Int;
            if self.at(".", b + k)
                && (step.kind == Kind::Id || tuple_ix)
                && !self.at("(", b + k + 2)
            {
                k += 2;
                continue;
            }
            return None;
        }
    }

    /// P15: parses `P.iter()` (P16: or `P.iter_mut()`, R-6q-6: or `P.chars()`, see `iter_place_len`) and returns the
    /// place `P` and the iterator method.
    fn iter_place(&mut self) -> R<(Expr, String)> {
        let Some(n) = self.iter_place_len() else {
            let t = self.peek(0);
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "for_iterable",
                "`zip` takes a slice or Vec place iterator `Q.iter()`",
                "bind the collection to a local first and write `.zip(q.iter())`",
            ));
        };
        let t = self.next();
        let mut e = Expr::Var(Var {
            line: t.line,
            col: t.col,
            name: t.val,
            ty: None,
        });
        let mut k = 1;
        while k < n {
            self.bump();
            let f = self.field_ident()?;
            e = Expr::FieldAccess(FieldAccess {
                line: f.line,
                col: f.col,
                base: Box::new(e),
                field: f.val,
                ty: None,
            });
            k += 2;
        }
        self.expect_tok(".")?;
        let method = self.next().val;
        if matches!(method.as_str(), "split" | "split_byte" | "lines") {
            return Ok((e, method));
        }
        self.expect_tok("(")?;
        self.expect_tok(")")?;
        Ok((e, method))
    }

    /// P15 (RUST_PARITY_SPEC section 12): a `for` over a slice/Vec iterator chain `P.iter()` with at most one adapter
    /// `.rev()`, `.enumerate()` or `.zip(Q.iter())`, lowered like `for x in P` (one hidden index `K`, no iterator
    /// object):
    ///
    /// ```text
    /// if true {
    ///   let E: i64 = len(P); [zip: let E2: i64 = len(Q);]
    ///   let mut K: i64 = 0;
    ///   while K < E [zip: && K < E2]
    ///     invariant 0 <= K && K <= E   invariant len(P) == E   [zip: K <= E2, len(Q) == E2]
    ///     invariant <user, index(x) and index(y) = K>
    ///     decreases E - K
    ///   { let x = P[K] (rev: P[E - 1 - K]); [enumerate: let i: i64 = K;] [zip: let y = Q[K];] body; K = K + 1; }
    /// }
    /// ```
    fn for_iter(&mut self, l: i64, c: i64, binders: Vec<Tok>) -> R<Stmt> {
        let (p, method) = self.iter_place()?;
        if matches!(method.as_str(), "split" | "split_byte" | "lines") {
            return self.for_split(l, c, binders, p, &method);
        }
        let mutable = method == "iter_mut";
        if matches!(method.as_str(), "chars" | "char_indices" | "to_lowercase") {
            return self.for_chars(l, c, binders, p, &method);
        }
        if method == "encode_utf16" {
            return self.for_utf16(l, c, binders, p);
        }
        let mut q = None;
        let kind = if self.at(".", 0)
            && self.at_ident("rev", 1)
            && self.at("(", 2)
            && self.at(")", 3)
        {
            (0..4).for_each(|_| self.bump());
            ForKind::Rev
        } else if self.at(".", 0)
            && self.at_ident("enumerate", 1)
            && self.at("(", 2)
            && self.at(")", 3)
        {
            (0..4).for_each(|_| self.bump());
            ForKind::Enumerate
        } else if self.at(".", 0) && self.at_ident("zip", 1) && self.at("(", 2) {
            (0..3).for_each(|_| self.bump());
            let (tl, tc) = (self.peek(0).line, self.peek(0).col);
            let (qp, qmethod) = self.iter_place()?;
            if matches!(
                qmethod.as_str(),
                "chars" | "char_indices" | "to_lowercase" | "encode_utf16"
            ) {
                return Err(PruvError::new(
                    "parse",
                    tl,
                    tc,
                    "for_iterable",
                    "`zip` takes a slice or Vec place iterator `Q.iter()`",
                    "iterate `s.chars()` in its own loop",
                ));
            }
            if qmethod == "iter_mut" {
                return Err(PruvError::new("parse", tl, tc, "for_iterable",
                    "the second collection of `zip` is read through `Q.iter()`",
                    "only the first collection of a for loop may be `iter_mut()`: write `.zip(q.iter())`"));
            }
            q = Some(qp);
            self.expect_tok(")")?;
            ForKind::Zip
        } else {
            ForKind::Shared
        };
        if self.at(".", 0) {
            let t = self.peek(0);
            return Err(PruvError::new("parse", t.line, t.col, "for_iterable",
                "a for loop takes `P.iter()` with at most one adapter: `.rev()`, `.enumerate()` or `.zip(Q.iter())`",
                "map, filter, take_while and longer chains are not available yet (P15-2); write the loop body"));
        }
        let pair = matches!(kind, ForKind::Enumerate | ForKind::Zip);
        if pair != (binders.len() == 2) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                if pair {
                    "`.enumerate()` and `.zip(..)` bind a pair: write `for (a, b) in ..`"
                } else {
                    "a pair binder `for (a, b) in` takes `.enumerate()` or `.zip(Q.iter())`"
                },
                "`for (i, x) in v.iter().enumerate()` or `for (x, y) in a.iter().zip(b.iter())`",
            ));
        }
        let mut user_invs = Vec::new();
        while self.at("invariant", 0) {
            self.bump();
            user_invs.push(self.expr()?);
        }
        if self.at("decreases", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_decreases",
                "a for loop generates its own measure; remove the decreases clause",
                "",
            ));
        }
        if !self.at("{", 0) {
            return Err(PruvError::new("parse", l, c, "for_iterable",
                "a for loop takes `P.iter()` with at most one adapter: `.rev()`, `.enumerate()` or `.zip(Q.iter())`",
                "map, filter and longer chains are not available yet (P15-2)"));
        }
        let closures = self.closures.literals.len();
        let mut body = self.block()?;
        if mutable && self.closures.literals.len() != closures {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "iter_mut_alias",
                "a closure inside an iter_mut body is not available yet (P16-2)",
                "move the closure before the loop or use an indexed while loop",
            ));
        }
        let var_ = |name: &str| {
            Expr::Var(Var {
                line: l,
                col: c,
                name: name.to_string(),
                ty: None,
            })
        };
        let lit = |v: &str| {
            Expr::IntLit(IntLit {
                line: l,
                col: c,
                value: v.to_string(),
                ty: None,
                kind: Default::default(),
            })
        };
        let bin = |op: &str, a: Expr, b: Expr| {
            Expr::Binary(Binary {
                line: l,
                col: c,
                op: op.to_string(),
                left: Box::new(a),
                right: Box::new(b),
                ty: None,
            })
        };
        let let_ = |name: &str, mutable: bool, value: Expr, line: i64, col: i64| {
            Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name: name.to_string(),
                mutable,
                ty: "i64".to_string(),
                value,
                refine: None,
            })
        };
        let len = |e: &Expr| {
            Expr::Call(Call {
                line: l,
                col: c,
                name: "len".to_string(),
                args: vec![e.clone()],
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        let index = |a: &Expr, i: Expr| {
            Expr::Index(Index {
                line: l,
                col: c,
                array: Box::new(a.clone()),
                index: Box::new(i),
                ty: None,
            })
        };
        let counter = format!("__pruv_for_i_{l}_{c}");
        let end = format!("__pruv_for_end_{l}_{c}");
        let end2 = format!("__pruv_for_end2_{l}_{c}");
        let mut lets = vec![let_(&end, false, len(&p), l, c)];
        if let Some(q) = &q {
            lets.push(let_(&end2, false, len(q), l, c));
        }
        lets.push(let_(&counter, true, lit("0"), l, c));
        let x = &binders[binders.len() - if kind == ForKind::Zip { 2 } else { 1 }];
        let read = if kind == ForKind::Rev {
            index(&p, bin("-", bin("-", var_(&end), lit("1")), var_(&counter)))
        } else {
            index(&p, var_(&counter))
        };
        if mutable {
            let mut fields = Vec::new();
            let mut base = &p;
            while let Expr::FieldAccess(f) = base {
                fields.insert(0, f.field.clone());
                base = &f.base;
            }
            let Expr::Var(root) = base else {
                unreachable!("iter place")
            };
            let pass = IterMut {
                binder: &x.val,
                root: &root.name,
                path: &fields,
                read: &read,
            };
            if let Some(q) = &q {
                // the zip partner `Q.iter()` is read for the whole loop, so it may not overlap the mutated P
                let mut qfields = Vec::new();
                let mut qbase = q;
                while let Expr::FieldAccess(f) = qbase {
                    qfields.insert(0, f.field.clone());
                    qbase = &f.base;
                }
                if let Expr::Var(qroot) = qbase {
                    if pass.overlaps(&qroot.name, &qfields) {
                        return Err(pass.alias(qroot.line, qroot.col));
                    }
                }
            }
            pass.stmts(&mut body)?;
        }
        let mut prefix = vec![let_(&x.val, false, read, x.line, x.col)];
        match (kind, &q) {
            (ForKind::Enumerate, _) => prefix.push(let_(
                &binders[0].val,
                false,
                var_(&counter),
                binders[0].line,
                binders[0].col,
            )),
            (ForKind::Zip, Some(q)) => prefix.push(let_(
                &binders[1].val,
                false,
                index(q, var_(&counter)),
                binders[1].line,
                binders[1].col,
            )),
            _ => {}
        }
        body.splice(0..0, prefix);
        body.push(Stmt::Assign(Assign {
            line: l,
            col: c,
            name: counter.clone(),
            value: bin("+", var_(&counter), lit("1")),
            deref: false,
        }));
        let k = || var_(&counter);
        let mut invariants = vec![
            bin("&&", bin("<=", lit("0"), k()), bin("<=", k(), var_(&end))),
            bin("==", len(&p), var_(&end)),
        ];
        let mut cond = bin("<", k(), var_(&end));
        if let Some(q) = &q {
            invariants.push(bin("<=", k(), var_(&end2)));
            invariants.push(bin("==", len(q), var_(&end2)));
            cond = bin("&&", cond, bin("<", k(), var_(&end2)));
        }
        for mut inv in user_invs {
            for_index_rewrite(&mut inv, &x.val, &counter);
            if kind == ForKind::Zip {
                for_index_rewrite(&mut inv, &binders[1].val, &counter);
            }
            invariants.push(inv);
        }
        let decreases = bin("-", var_(&end), k());
        lets.push(Stmt::While(While {
            line: l,
            col: c,
            cond,
            invariants,
            decreases,
            body,
            for_head: Some(ForHead {
                var: x.val.clone(),
                counter,
                slice: true,
                rev: false,
                kind,
                mutable,
            }),
            label: None,
            bare: false,
        }));
        Ok(Stmt::If(If {
            capacity_guard: false,
            line: l,
            col: c,
            cond: Expr::BoolLit(BoolLit {
                line: l,
                col: c,
                value: true,
                ty: None,
            }),
            then: lets,
            els: Vec::new(),
        }))
    }

    /// R-6q-6 (SD-LANG-6): `for c in P.chars() { body }` over a `str` / `String` place, lowered with a hidden byte
    /// offset `K` (no iterator object):
    ///
    /// ```text
    /// if true {
    ///   let E: i64 = len(P);
    ///   let mut K: i64 = 0;
    ///   while K < E invariant 0 <= K && K <= E   invariant len(P) == E   invariant <user>   decreases E - K
    ///   { let c: char = pruv_str_char(P, K); body; K = K + pruv_str_char_width(P, K); }
    /// }
    /// ```
    ///
    /// In an invariant `index(c)` is `K`, the bytes already visited.
    /// `pruv_str_char` / `pruv_str_char_width` are hidden builtins (a user name cannot start with `pruv_`): the
    /// scalar value and the UTF-8 width (1..=4, `K + w <= E`) of the character at byte offset `K`. Rust emits
    /// `for c in P.chars()`.
    fn for_chars(&mut self, l: i64, c: i64, binders: Vec<Tok>, p: Expr, method: &str) -> R<Stmt> {
        let indexed = method == "char_indices";
        let lower = method == "to_lowercase";
        if lower && (binders.len() != 1 || self.at(".", 0)) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "write `for d in c.to_lowercase()` without adapters",
                "",
            ));
        }
        if indexed && (binders.len() != 2 || self.at(".", 0)) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "write `for (i, c) in s.char_indices()` without adapters",
                "",
            ));
        }
        if self.at(".", 0) {
            let t = self.peek(0);
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "for_iterable",
                "a for loop over `s.chars()` takes no adapter",
                "count with a local, or iterate `s.chars()` and track the index yourself",
            ));
        }
        if !indexed && binders.len() != 1 {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "`s.chars()` binds one character: write `for c in s.chars()`",
                "",
            ));
        }
        let mut invariants_user = Vec::new();
        while self.at("invariant", 0) {
            self.bump();
            invariants_user.push(self.expr()?);
        }
        if self.at("decreases", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_decreases",
                "a for loop generates its own measure; remove the decreases clause",
                "",
            ));
        }
        if !self.at("{", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "a for loop over `s.chars()` takes no adapter",
                "",
            ));
        }
        let mut body = self.block()?;
        let var_ = |name: &str| {
            Expr::Var(Var {
                line: l,
                col: c,
                name: name.to_string(),
                ty: None,
            })
        };
        let lit = |v: &str| {
            Expr::IntLit(IntLit {
                line: l,
                col: c,
                value: v.to_string(),
                ty: None,
                kind: Default::default(),
            })
        };
        let bin = |op: &str, a: Expr, b: Expr| {
            Expr::Binary(Binary {
                line: l,
                col: c,
                op: op.to_string(),
                left: Box::new(a),
                right: Box::new(b),
                ty: None,
            })
        };
        let let_ = |name: &str, mutable: bool, ty: &str, value: Expr, line: i64, col: i64| {
            Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name: name.to_string(),
                mutable,
                ty: ty.to_string(),
                value,
                refine: None,
            })
        };
        let call = |name: &str, args: Vec<Expr>| {
            Expr::Call(Call {
                line: l,
                col: c,
                name: name.to_string(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        let counter = format!("__pruv_for_i_{l}_{c}");
        let end = format!("__pruv_for_end_{l}_{c}");
        let x = &binders[usize::from(indexed)];
        let mut lets = Vec::new();
        let p = if lower {
            let copy = format!("__pruv_for_char_{l}_{c}");
            lets.push(let_(&copy, false, "char", p, l, c));
            var_(&copy)
        } else {
            p
        };
        let count = if lower {
            "pruv_unicode_lower_count"
        } else {
            "len"
        };
        let read = if lower {
            "pruv_unicode_lower_at"
        } else {
            "pruv_str_char"
        };
        let step = if lower {
            lit("1")
        } else {
            call("pruv_str_char_width", vec![p.clone(), var_(&counter)])
        };
        lets.push(let_(&end, false, "i64", call(count, vec![p.clone()]), l, c));
        lets.push(let_(&counter, true, "i64", lit("0"), l, c));
        if indexed {
            let i = &binders[0];
            body.insert(0, let_(&i.val, false, "i64", var_(&counter), i.line, i.col));
        }
        body.insert(
            0,
            let_(
                &x.val,
                false,
                "char",
                call(read, vec![p.clone(), var_(&counter)]),
                x.line,
                x.col,
            ),
        );
        body.push(Stmt::Assign(Assign {
            line: l,
            col: c,
            name: counter.clone(),
            value: bin("+", var_(&counter), step),
            deref: false,
        }));
        let k = || var_(&counter);
        let mut invariants = vec![bin(
            "&&",
            bin("<=", lit("0"), k()),
            bin("<=", k(), var_(&end)),
        )];
        if !lower {
            invariants.push(bin("==", call("len", vec![p]), var_(&end)));
        }
        // index(c) is a byte offset for text and an ordinal for a scalar expansion.
        for mut e in invariants_user {
            for_index_rewrite(&mut e, &x.val, &counter);
            invariants.push(e);
        }
        lets.push(Stmt::While(While {
            line: l,
            col: c,
            cond: bin("<", k(), var_(&end)),
            invariants,
            decreases: bin("-", var_(&end), k()),
            body,
            for_head: Some(ForHead {
                var: x.val.clone(),
                counter,
                slice: true,
                rev: false,
                kind: if lower {
                    ForKind::Lowercase
                } else if indexed {
                    ForKind::CharIndices
                } else {
                    ForKind::Chars
                },
                mutable: false,
            }),
            label: None,
            bare: false,
        }));
        Ok(Stmt::If(If {
            capacity_guard: false,
            line: l,
            col: c,
            cond: Expr::BoolLit(BoolLit {
                line: l,
                col: c,
                value: true,
                ty: None,
            }),
            then: lets,
            els: Vec::new(),
        }))
    }

    /// R-6q-6c (SD-LANG-30, r10): `for u in P.encode_utf16() { body }` over a `str` / `String` place, lowered with a
    /// hidden byte offset `K` and one pending low surrogate (`H` is 1 while the unit `L` waits):
    ///
    /// ```text
    /// if true {
    ///   let E: i64 = len(P);
    ///   let mut K: i64 = 0;
    ///   let mut H: i64 = 0;
    ///   let mut L: i64 = 0;
    ///   while K < E || H == 1
    ///     invariant 0 <= K && K <= E   invariant len(P) == E
    ///     invariant 0 <= H && H <= 1 && 0 <= L && L <= 57343 && (H == 0 || 56320 <= L)   invariant 4 * H <= K
    ///     invariant <user>
    ///     decreases 2 * (E - K) + H
    ///   { let u: u16 = pruv_str_utf16(P, K, H, L); body;
    ///     if H == 1 { H = 0; } else { L = pruv_str_utf16_low(P, K); if L != 0 { H = 1; }
    ///       K = K + pruv_str_char_width(P, K); } }
    /// }
    /// ```
    ///
    /// `pruv_str_utf16` is `L` when a low surrogate waits, else the first UTF-16 unit of the character at `K`;
    /// `pruv_str_utf16_low` is the low surrogate of that character (`0xDC00..=0xDFFF`) or 0 for a BMP character.
    /// In an invariant `index(u)` is `K`, the bytes already visited. Rust emits `for u in P.encode_utf16()`.
    fn for_utf16(&mut self, l: i64, c: i64, binders: Vec<Tok>, p: Expr) -> R<Stmt> {
        if self.at(".", 0) {
            let t = self.peek(0);
            return Err(PruvError::new(
                "parse",
                t.line,
                t.col,
                "for_iterable",
                "a for loop over `s.encode_utf16()` takes no adapter",
                "count with a local, or iterate `s.encode_utf16()` and track the index yourself",
            ));
        }
        if binders.len() != 1 {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "`s.encode_utf16()` binds one unit: write `for u in s.encode_utf16()`",
                "",
            ));
        }
        let mut invariants_user = Vec::new();
        while self.at("invariant", 0) {
            self.bump();
            invariants_user.push(self.expr()?);
        }
        if self.at("decreases", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_decreases",
                "a for loop generates its own measure; remove the decreases clause",
                "",
            ));
        }
        if !self.at("{", 0) {
            return Err(PruvError::new(
                "parse",
                l,
                c,
                "for_iterable",
                "a for loop over `s.encode_utf16()` takes no adapter",
                "",
            ));
        }
        let mut body = self.block()?;
        let var_ = |name: &str| {
            Expr::Var(Var {
                line: l,
                col: c,
                name: name.to_string(),
                ty: None,
            })
        };
        let lit = |v: &str| {
            Expr::IntLit(IntLit {
                line: l,
                col: c,
                value: v.to_string(),
                ty: None,
                kind: Default::default(),
            })
        };
        let bin = |op: &str, a: Expr, b: Expr| {
            Expr::Binary(Binary {
                line: l,
                col: c,
                op: op.to_string(),
                left: Box::new(a),
                right: Box::new(b),
                ty: None,
            })
        };
        let let_ = |name: &str, mutable: bool, ty: &str, value: Expr, line: i64, col: i64| {
            Stmt::Let(Let {
                ghost: false,
                borrowed: false,
                line,
                col,
                name: name.to_string(),
                mutable,
                ty: ty.to_string(),
                value,
                refine: None,
            })
        };
        let call = |name: &str, args: Vec<Expr>| {
            Expr::Call(Call {
                line: l,
                col: c,
                name: name.to_string(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            })
        };
        let assign = |name: &str, value: Expr| {
            Stmt::Assign(Assign {
                line: l,
                col: c,
                name: name.to_string(),
                value,
                deref: false,
            })
        };
        let if_ = |cond: Expr, then: Vec<Stmt>, els: Vec<Stmt>| {
            Stmt::If(If {
                capacity_guard: false,
                line: l,
                col: c,
                cond,
                then,
                els,
            })
        };
        let counter = format!("__pruv_for_i_{l}_{c}");
        let end = format!("__pruv_for_end_{l}_{c}");
        let high = format!("__pruv_for_h_{l}_{c}");
        let low = format!("__pruv_for_lo_{l}_{c}");
        let x = &binders[0];
        let lets = vec![
            let_(&end, false, "i64", call("len", vec![p.clone()]), l, c),
            let_(&counter, true, "i64", lit("0"), l, c),
            let_(&high, true, "i64", lit("0"), l, c),
            let_(&low, true, "i64", lit("0"), l, c),
        ];
        body.insert(
            0,
            let_(
                &x.val,
                false,
                "u16",
                call(
                    "pruv_str_utf16",
                    vec![p.clone(), var_(&counter), var_(&high), var_(&low)],
                ),
                x.line,
                x.col,
            ),
        );
        body.push(if_(
            bin("==", var_(&high), lit("1")),
            vec![assign(&high, lit("0"))],
            vec![
                assign(
                    &low,
                    call("pruv_str_utf16_low", vec![p.clone(), var_(&counter)]),
                ),
                if_(
                    bin("!=", var_(&low), lit("0")),
                    vec![assign(&high, lit("1"))],
                    Vec::new(),
                ),
                assign(
                    &counter,
                    bin(
                        "+",
                        var_(&counter),
                        call("pruv_str_char_width", vec![p.clone(), var_(&counter)]),
                    ),
                ),
            ],
        ));
        let k = || var_(&counter);
        let mut invariants = vec![
            bin("&&", bin("<=", lit("0"), k()), bin("<=", k(), var_(&end))),
            bin("==", call("len", vec![p.clone()]), var_(&end)),
            bin(
                "&&",
                bin(
                    "&&",
                    bin("<=", lit("0"), var_(&high)),
                    bin("<=", var_(&high), lit("1")),
                ),
                bin(
                    "&&",
                    bin(
                        "&&",
                        bin("<=", lit("0"), var_(&low)),
                        bin("<=", var_(&low), lit("57343")),
                    ),
                    bin(
                        "||",
                        bin("==", var_(&high), lit("0")),
                        bin("<=", lit("56320"), var_(&low)),
                    ),
                ),
            ),
            // a low surrogate waits only after a 4-byte character
            bin("<=", bin("*", lit("4"), var_(&high)), k()),
        ];
        for mut e in invariants_user {
            rewrite_loop_counter(&mut e, &x.val, &counter, Some(&high));
            invariants.push(e);
        }
        let mut lets = lets;
        lets.push(Stmt::While(While {
            line: l,
            col: c,
            cond: bin(
                "||",
                bin("<", k(), var_(&end)),
                bin("==", var_(&high), lit("1")),
            ),
            invariants,
            decreases: bin(
                "+",
                bin("*", lit("2"), bin("-", var_(&end), k())),
                var_(&high),
            ),
            body,
            for_head: Some(ForHead {
                var: x.val.clone(),
                counter,
                slice: true,
                rev: false,
                kind: ForKind::Utf16,
                mutable: false,
            }),
            label: None,
            bare: false,
        }));
        Ok(Stmt::If(If {
            capacity_guard: false,
            line: l,
            col: c,
            cond: Expr::BoolLit(BoolLit {
                line: l,
                col: c,
                value: true,
                ty: None,
            }),
            then: lets,
            els: Vec::new(),
        }))
    }

    fn map_iteration_place(&mut self) -> R<Expr> {
        // An uppercase binding followed by a block would otherwise start a struct literal.
        let name = self.peek(0);
        if name.kind == Kind::Id && is_upper(&name.val) && self.at("{", 1) {
            let fields = self.peek(2).kind == Kind::Id && self.at(":", 3);
            let continued = self.at("}", 2)
                && matches!(
                    self.peek(3).val.as_str(),
                    "{" | "invariant"
                        | "decreases"
                        | "["
                        | "."
                        | "==>"
                        | "||"
                        | "&&"
                        | "=="
                        | "!="
                        | "<"
                        | "<="
                        | ">"
                        | ">="
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                );
            let deref_assign =
                continued && self.at("*", 3) && self.peek(4).kind == Kind::Id && self.at("=", 5);
            if !fields && (!continued || deref_assign) {
                let name = self.next();
                return Ok(Expr::Var(Var {
                    line: name.line,
                    col: name.col,
                    name: name.val,
                    ty: None,
                }));
            }
        }
        self.expr()
    }

    /// The condition or scrutinee of an if/while head (P12b: see `in_head`).
    fn head_expr(&mut self) -> R<Expr> {
        let saved = std::mem::replace(&mut self.in_head, true);
        let r = self.expr();
        self.in_head = saved;
        r
    }

    fn if_(&mut self) -> R<If> {
        let t = self.expect_tok("if")?;
        let cond = self.head_expr()?;
        let then = self.block()?;
        let mut els = Vec::new();
        if self.at("else", 0) {
            self.bump();
            if self.at("if", 0) {
                // An else-if chain is counted as depth too (checked after the fix: outside the count, a million of them overflowed the stack)
                self.enter(1)?;
                let r = if self.at("let", 1) {
                    self.if_let()
                } else {
                    self.if_().map(Stmt::If)
                };
                self.leave(1);
                els = vec![r?];
            } else {
                els = self.block()?;
            }
        }
        Ok(If {
            capacity_guard: false,
            line: t.line,
            col: t.col,
            cond,
            then,
            els,
        })
    }

    // ---- expressions (precedence climbing) ----
    fn bin(t: &Tok, op: &str, l: Expr, r: Expr) -> Expr {
        Expr::Binary(Binary {
            line: t.line,
            col: t.col,
            op: op.to_string(),
            left: Box::new(l),
            right: Box::new(r),
            ty: None,
        })
    }

    fn expr(&mut self) -> R<Expr> {
        self.enter(1)?;
        let r = self.implies();
        self.leave(1);
        r
    }

    fn implies(&mut self) -> R<Expr> {
        let l = self.or_()?;
        if self.at("==>", 0) {
            let t = self.next();
            self.enter(1)?;
            let r = self.implies();
            self.leave(1);
            return Ok(Self::bin(&t, "==>", l, r?));
        }
        Ok(l)
    }

    fn binary_chain(&mut self, operand: fn(&mut Self) -> R<Expr>, ops: &[&str]) -> R<Expr> {
        let mut left = operand(self)?;
        // Each left-associated node adds depth, including the one that trips the limit.
        let mut chain = 0;
        let result = (|| {
            while ops.iter().any(|op| self.at(op, 0)) {
                let t = self.next();
                chain += 1;
                self.enter(1)?;
                left = Self::bin(&t, &t.val, left, operand(self)?);
            }
            Ok(left)
        })();
        self.leave(chain);
        result
    }

    fn or_(&mut self) -> R<Expr> {
        self.binary_chain(Self::and_, &["||"])
    }

    fn and_(&mut self) -> R<Expr> {
        self.binary_chain(Self::cmp, &["&&"])
    }

    fn cmp(&mut self) -> R<Expr> {
        let l = self.bitwise(0)?;
        for op in CMP_OPS.iter() {
            if self.at(op, 0) {
                let t = self.next();
                let r = self.bitwise(0)?;
                for op2 in CMP_OPS.iter() {
                    if self.at(op2, 0) {
                        return Err(self.err(
                            "comparisons cannot be chained",
                            "use `a < b && b < c`",
                            None,
                        ));
                    }
                }
                return Ok(Self::bin(&t, op, l, r));
            }
        }
        Ok(l)
    }

    fn bitwise(&mut self, level: usize) -> R<Expr> {
        const OPS: [&str; 4] = ["|", "^", "&", "<<"];
        let Some(&op) = OPS.get(level) else {
            return self.add();
        };
        let mut left = self.bitwise(level + 1)?;
        let mut chain = 0;
        let result = (|| loop {
            let right_shift = op == "<<"
                && self.at(">", 0)
                && self.at(">", 1)
                && self.peek(0).line == self.peek(1).line
                && self.peek(0).end == self.peek(1).col;
            if !self.at(op, 0) && !right_shift {
                return Ok(left);
            }
            let tok = self.next();
            if right_shift {
                self.next();
            }
            chain += 1;
            self.enter(1)?;
            let right = self.bitwise(level + 1)?;
            left = Self::bin(&tok, if right_shift { ">>" } else { op }, left, right);
        })();
        self.leave(chain);
        result
    }

    fn add(&mut self) -> R<Expr> {
        self.binary_chain(Self::mul, &["+", "-"])
    }

    fn mul(&mut self) -> R<Expr> {
        self.binary_chain(Self::unary, &["*", "/", "%"])
    }

    fn unary(&mut self) -> R<Expr> {
        if self.at("-", 0) || self.at("!", 0) || self.at("~", 0) || self.at("*", 0) {
            let t = self.next();
            self.enter(1)?;
            let o = self.unary();
            self.leave(1);
            let o = o?;
            if t.val == "-" {
                match &o {
                    Expr::IntLit(il) if il.kind == crate::ast::LitKind::Int => {
                        return Ok(Expr::IntLit(IntLit {
                            line: t.line,
                            col: t.col,
                            value: negate(&il.value),
                            ty: None,
                            kind: Default::default(),
                        }));
                    }
                    _ => {}
                }
            }
            return Ok(Expr::Unary(Unary {
                line: t.line,
                col: t.col,
                op: t.val,
                operand: Box::new(o),
                ty: None,
            }));
        }
        self.postfix()
    }

    fn place_operand(&mut self) -> R<Expr> {
        if !self.at("if", 0) {
            return self.postfix();
        }
        self.enter(1)?;
        let t = self.next();
        let cond = self.expr()?;
        self.expect("{")?;
        let then = self.place_operand()?;
        self.expect("}")?;
        self.expect("else")?;
        self.expect("{")?;
        let els = self.place_operand()?;
        self.expect("}")?;
        self.leave(1);
        Ok(PlaceIf {
            line: t.line,
            col: t.col,
            cond,
            then,
            els,
            ty: None,
        }
        .into_expr())
    }

    /// P9a-3: `if c { e1 } else { e2 }` (or `else if ..`) as a value; every arm block holds one tail expression.
    fn value_if(&mut self) -> R<Expr> {
        self.enter(1)?;
        let t = self.next();
        let cond = self.head_expr()?;
        let then = self.value_arm()?;
        if !self.at("else", 0) {
            let p = self.peek(0).clone();
            return Err(PruvError::new(
                "parse",
                p.line,
                p.col,
                "syntax",
                "a value `if` needs an `else` arm",
                "add `else { value }`",
            ));
        }
        self.bump();
        let els = if self.at("if", 0) && !self.at("let", 1) {
            self.value_if()?
        } else {
            self.value_arm()?
        };
        self.leave(1);
        Ok(crate::ast::ValueIf::expr(t.line, t.col, cond, then, els))
    }

    /// P9a-5: `match v { P => e, P => { e } .. }` as a value; the patterns are those of a statement `match`
    /// (P9a-6c: tuple and slice patterns too).
    fn value_match(&mut self) -> R<Expr> {
        self.enter(1)?;
        let t = self.next();
        let scr = self.expr()?;
        self.expect("{")?;
        let mut arms = Vec::new();
        while !self.at("}", 0) {
            // P9a-6c: tuple arms `(a, b) =>`, slice arms `[x, rest @ ..] =>` and tuple sub-patterns `Some((a, b))`
            // as in a statement `match`; the checker lowers them to component and element reads in the arm value
            let alts = self.arm_alts()?;
            let guard = self.arm_guard()?;
            self.expect("=>")?;
            let e = if self.at("{", 0) {
                self.value_arm_of("match")?
            } else {
                let e = self.expr()?;
                if !self.at("}", 0) && !self.at(",", 0) {
                    let p = self.peek(0).clone();
                    return Err(PruvError::new(
                        "parse",
                        p.line,
                        p.col,
                        "syntax",
                        "an arm of a value `match` ends with `,`",
                        "add `,` after the arm value",
                    ));
                }
                e
            };
            if self.at(",", 0) {
                self.bump();
            }
            // P9a-7: a guarded arm value is `@arm_guard(g, e)`
            let e = match guard {
                Some(g) => Expr::Call(Call {
                    line: g.line(),
                    col: g.col(),
                    name: crate::ast::ARM_GUARD.into(),
                    args: vec![g, e],
                    ty: None,
                    targs: None,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                }),
                None => e,
            };
            for arm in alts {
                let va = crate::ast::ValueArm {
                    enum_name: arm.enum_name,
                    ctor: arm.ctor,
                    binders: arm.binders,
                    pats: arm.pats,
                };
                arms.push((va, e.clone()));
            }
        }
        self.expect("}")?;
        self.leave(1);
        Ok(crate::ast::ValueMatch::expr(t.line, t.col, scr, arms))
    }

    fn value_arm(&mut self) -> R<Expr> {
        self.value_arm_of("if")
    }

    fn value_arm_of(&mut self, what: &str) -> R<Expr> {
        self.expect("{")?;
        let e = self.expr()?;
        if !self.at("}", 0) {
            let p = self.peek(0).clone();
            return Err(PruvError::new(
                "parse",
                p.line,
                p.col,
                "syntax",
                format!("an arm of a value `{what}` holds one expression"),
                format!("move statements before the `{what}`"),
            ));
        }
        self.bump();
        Ok(e)
    }

    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        let mut chain = 0; // a postfix chain that piles up to the left, like a[i][j].f, is counted as depth too
        loop {
            if self.at("?", 0) {
                self.bump();
                e = Expr::Unary(Unary {
                    line: e.line(),
                    col: e.col(),
                    op: "?".into(),
                    operand: Box::new(e),
                    ty: None,
                });
            } else if self.at("[", 0) {
                let t = self.next();
                let i = self.expr()?;
                self.expect("]")?;
                e = Expr::Index(Index {
                    line: t.line,
                    col: t.col,
                    array: Box::new(e),
                    index: Box::new(i),
                    ty: None,
                });
            } else if self.at(".", 0) {
                self.bump();
                let f = self.field_ident()?;
                // P9b-3: `recv.m::<U>(args)` names the type arguments of a generic method
                let mut targs = None;
                if f.kind == Kind::Id && self.at("::", 0) && self.at("<", 1) {
                    targs = Some(self.expr_targs()?);
                    if !self.at("(", 0) {
                        let p = self.peek(0).clone();
                        return Err(self.generic_syntax(
                            &p,
                            "a method's type arguments must be followed by `(`",
                            "write recv.m::<T>(args)",
                        ));
                    }
                }
                if f.kind == Kind::Id && self.at("(", 0) {
                    // P9b: `recv.m(args)` is the reserved call `@method|m(recv, args)`; the checker resolves it from
                    // the receiver's type
                    let mut args = vec![e];
                    args.extend(self.call_args()?);
                    e = Expr::Call(Call {
                        line: f.line,
                        col: f.col,
                        name: format!("{}{}", METHOD_CALL, f.val),
                        args,
                        ty: None,
                        targs,
                        inst: None,
                        old: None,
                        opaque_c: false,
                        ens_c: false,
                    });
                    self.enter(1)?;
                    chain += 1;
                    continue;
                }
                e = Expr::FieldAccess(FieldAccess {
                    line: e.line(),
                    col: e.col(),
                    base: Box::new(e),
                    field: f.val,
                    ty: None,
                });
            } else {
                break;
            }
            self.enter(1)?;
            chain += 1;
        }
        self.leave(chain);
        Ok(e)
    }

    /// `Enum::Variant` -> (enum token, variant token); G4: also `crate::m::Enum::Variant` (enum token value = the enum's path)
    fn enum_ref(&mut self) -> R<(Tok, Tok)> {
        if self.at("crate", 0) {
            let (ct, segs) = self.crate_path(false)?;
            if segs.len() < 2 {
                return Err(
                    self.path_syntax(&ct, "a variant is written crate::module::Enum::Variant")
                );
            }
            let vt = Tok {
                kind: Kind::Id,
                val: segs[segs.len() - 1].clone(),
                line: ct.line,
                col: ct.col,
                end: 0,
            };
            let en = Tok {
                kind: Kind::Id,
                val: format!("crate::{}", segs[..segs.len() - 1].join("::")),
                line: ct.line,
                col: ct.col,
                end: 0,
            };
            return Ok((en, vt));
        }
        let en = self.ident()?;
        self.skip_self_targs();
        self.expect("::")?;
        let vt = self.variant_name()?;
        Ok((en, vt))
    }

    /// P9b-3: after `Self` of a generic impl in a variant pattern or variant reference, drop the type arguments that
    /// the impl block spliced in (`Self::<T>::V` back to `Name::V`; patterns take no type arguments)
    fn skip_self_targs(&mut self) {
        if !(self.at("::", 0) && self.peek(0).end == SELF_TARGS && self.at("<", 1)) {
            return;
        }
        let mut depth = 0usize;
        loop {
            let t = self.next();
            match (t.kind, t.val.as_str()) {
                (Kind::Op, "<") => depth += 1,
                (Kind::Op, ">") => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                (Kind::Eof, _) => return,
                _ => {}
            }
        }
    }

    fn closure_type_start(&self) -> bool {
        matches!(self.peek(0).val.as_str(), "Fn" | "FnMut" | "FnOnce") && self.at("(", 1)
    }

    fn closure_mode(&mut self) -> R<Option<(i64, i64)>> {
        let t = self.peek(0);
        if t.val == "take" {
            return Err(PruvError::new(
                "type",
                t.line,
                t.col,
                "closure_param",
                "a closure parameter cannot take ownership",
                "use a read or inout parameter",
            ));
        }
        Ok(if t.val == "inout" {
            let t = self.next();
            Some((t.line, t.col))
        } else {
            None
        })
    }

    fn closure_ret(&mut self) -> R<Type> {
        if self.at("->", 0) {
            self.bump();
            self.type_()
        } else {
            Ok("unit".into())
        }
    }

    fn primary(&mut self) -> R<Expr> {
        let offset = if matches!(self.peek(1).val.as_str(), "inout" | "take") {
            2
        } else {
            1
        };
        let typed_literal =
            self.at("|", 0) && self.peek(offset).kind == Kind::Id && self.at(":", offset + 1);
        let empty_literal = self.at("||", 0) && (self.at("{", 1) || self.at("->", 1));
        if typed_literal || empty_literal {
            let t = self.next();
            let mut params = Vec::new();
            if t.val == "|" {
                loop {
                    let prefix = self.closure_mode()?;
                    let name = self.ident()?.val;
                    self.expect(":")?;
                    let mode_pos = self.closure_mode()?.or(prefix);
                    self.closure_param_type = true;
                    let ty = self.type_()?;
                    self.closure_param_type = false;
                    params.push(Param {
                        nominal_slice: false,
                        proof_read: false,
                        borrowed_keys: false,
                        view_source: None,
                        by_ref: false,
                        name,
                        mode_pos,
                        ty,
                        take: false,
                        refine: None,
                    });
                    if !self.at(",", 0) {
                        break;
                    }
                    self.bump();
                }
                self.expect("|")?;
            }
            let ret = self.closure_ret()?;
            let outer = std::mem::replace(&mut self.in_closure, true);
            let body = self.block()?;
            self.in_closure = outer;
            let index = self.closures.literals.len();
            self.closures.literals.push((params, ret, body));
            return Ok(crate::closures::call(
                t.line,
                t.col,
                "@closure",
                vec![Expr::IntLit(IntLit {
                    line: t.line,
                    col: t.col,
                    value: index.to_string(),
                    ty: None,
                    kind: Default::default(),
                })],
            ));
        }
        if self.in_head && (self.at("(", 0) || self.at("[", 0)) {
            // P12c: a parenthesized or bracketed operand is delimited, so a struct literal inside it is not cut short
            let saved = std::mem::replace(&mut self.in_head, false);
            let r = self.primary();
            self.in_head = saved;
            return r;
        }
        let t = self.peek(0).clone();
        let (line, col) = (t.line, t.col);
        if t.kind == Kind::Kw && t.val == "loop" {
            // P5: `loop` as an expression (`let x = loop { .. }`) gets the same code as the statement form.
            return Err(PruvError::new(
                "parse",
                line,
                col,
                "loop_unsupported",
                "`loop` is not available as an expression: every loop needs a measure",
                "write a `loop decreases m { }` statement or a `while` with a result local",
            ));
        }
        if t.kind == Kind::Kw && t.val == "if" && !self.at("let", 1) {
            return self.value_if();
        }
        if t.kind == Kind::Kw && t.val == "match" {
            return self.value_match();
        }
        if t.kind == Kind::Int {
            self.bump();
            return Ok(Expr::IntLit(IntLit {
                line,
                col,
                value: t.val,
                ty: None,
                kind: Default::default(),
            }));
        }
        if t.kind == Kind::Float {
            // P18a: an f64 literal; value is the shortest round-trip text of the RNE-rounded value
            self.bump();
            let v: f64 = t.val.parse().unwrap_or(0.0);
            return Ok(Expr::IntLit(IntLit {
                line,
                col,
                value: format!("{:?}", v),
                ty: Some("f64".to_string()),
                kind: crate::ast::LitKind::Float,
            }));
        }
        if t.kind == Kind::Char || t.kind == Kind::Byte {
            // P7: a char literal is a `char`, a byte literal a `u8`, whatever the context
            self.bump();
            let (ty, kind) = if t.kind == Kind::Char {
                ("char", crate::ast::LitKind::Char)
            } else {
                ("u8", crate::ast::LitKind::Byte)
            };
            return Ok(Expr::IntLit(IntLit {
                line,
                col,
                value: t.val,
                ty: Some(ty.to_string()),
                kind,
            }));
        }
        if t.kind == Kind::Str {
            self.bump();
            return Ok(Expr::StrLit(StrLit {
                line,
                col,
                value: decode_str_lit(&t.val),
                ty: None,
                empty: false,
            }));
        }
        if self.at("[", 0) && self.at("]", 1) {
            // R-6g9-3: `[]`, the static empty view
            self.bump();
            self.bump();
            return Ok(Expr::StrLit(StrLit {
                line,
                col,
                value: Vec::new(),
                ty: None,
                empty: true,
            }));
        }
        if self.at("[", 0) {
            // P7-1: array literals `[a, b, c]` (a trailing comma is allowed) and `[x; N]`
            self.bump();
            let first = self.expr()?;
            if self.at(";", 0) {
                self.bump();
                let n = self.fixed_len()?;
                self.expect("]")?;
                return Ok(Expr::Call(Call {
                    line,
                    col,
                    name: n.const_value().map_or_else(
                        || crate::ast::SYMBOLIC_REPEAT.to_string(),
                        |k| format!("{}{}", crate::ast::ARRAY_REPEAT, k),
                    ),
                    args: vec![first],
                    ty: None,
                    targs: n.owner.is_some().then(|| vec![n]),
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                }));
            }
            let mut args = vec![first];
            while self.at(",", 0) {
                self.bump();
                if self.at("]", 0) {
                    break;
                }
                args.push(self.expr()?);
            }
            self.expect("]")?;
            return Ok(Expr::Call(Call {
                line,
                col,
                name: crate::ast::ARRAY_LIST.to_string(),
                args,
                ty: None,
                targs: None,
                inst: None,
                old: None,
                opaque_c: false,
                ens_c: false,
            }));
        }
        if t.kind == Kind::Move {
            // Parse the full field path so the checker can enforce where a field move is legal.
            self.bump();
            let n = self.peek(0).clone();
            if n.kind != Kind::Id {
                return Err(self.foreign_syntax(
                    &t,
                    "move takes a binding name",
                    "write `move name`",
                ));
            }
            self.bump();
            let mut fields = Vec::new();
            while self.at(".", 0) {
                self.bump();
                fields.push(self.field_ident()?.val);
                self.enter(1)?;
            }
            self.leave(fields.len());
            return Ok(Expr::Move(Move {
                line,
                col,
                name: n.val,
                fields,
                ty: None,
            }));
        }
        if self.at("true", 0) || self.at("false", 0) {
            self.bump();
            return Ok(Expr::BoolLit(BoolLit {
                line,
                col,
                value: t.val == "true",
                ty: None,
            }));
        }
        if self.at("(", 0) {
            self.bump();
            let e = self.expr()?;
            if self.at(",", 0) {
                // P6: a tuple literal `(e0, e1, ..)`; the checker takes its type from the expected type.
                let mut fields = vec![FieldInit {
                    line: e.line(),
                    col: e.col(),
                    name: "0".into(),
                    value: e,
                }];
                while self.at(",", 0) {
                    self.bump();
                    if self.at(")", 0) {
                        break;
                    }
                    let v = self.expr()?;
                    fields.push(FieldInit {
                        line: v.line(),
                        col: v.col(),
                        name: fields.len().to_string(),
                        value: v,
                    });
                }
                self.expect(")")?;
                if fields.len() < 2 || fields.len() > crate::gtype::TUPLE_MAX_ARITY {
                    return Err(PruvError::new(
                        "parse",
                        line,
                        col,
                        "tuple_arity",
                        format!(
                            "a tuple has 2 to {} components, found {}",
                            crate::gtype::TUPLE_MAX_ARITY,
                            fields.len()
                        ),
                        "write (a, b) up to 8 components; `(a,)` is not a tuple in Pruv",
                    ));
                }
                return Ok(Expr::StructLit(StructLit {
                    line,
                    col,
                    name: crate::gtype::TUPLE_PENDING.to_string(),
                    fields,
                    ty: None,
                    targs: None,
                    inst: None,
                }));
            }
            self.expect(")")?;
            return Ok(e);
        }
        if self.at("None", 0) {
            self.bump();
            let mut targs: Option<Vec<GType>> = None;
            if self.at("::", 0) && self.at("<", 1) {
                self.fixed_ok = true; // L-gaps 20: None::<[T; N]>
                self.u16_buffer_ok = true; // R-6e-31d: None::<[u16]>
                targs = Some(self.expr_targs()?); // G3: None::<T>
                self.fixed_ok = false;
            }
            return Ok(Expr::Ctor(Ctor {
                line,
                col,
                name: "None".to_string(),
                arg: None,
                ty: None,
                targs,
                inst: None,
            }));
        }
        if self.at("Some", 0) || self.at("Ok", 0) || self.at("Err", 0) {
            self.bump();
            let targs = if self.at("::", 0) && self.at("<", 1) {
                self.fixed_ok = t.val == "Some"; // L-gaps 20: Some::<[T; N]>(a)
                self.u16_buffer_ok = t.val == "Some"; // R-6e-31d: Some::<[u16]>(a)
                let targs = self.expr_targs_for_result(t.val != "Some");
                self.fixed_ok = false;
                Some(targs?)
            } else {
                None
            };
            self.expect("(")?;
            // LB8 R-6g7-1: Ok(()) carries the unit value, no payload
            let a = if t.val == "Ok" && self.at("(", 0) && self.at(")", 1) {
                self.bump();
                self.bump();
                None
            } else {
                Some(Box::new(self.expr()?))
            };
            self.expect(")")?;
            return Ok(Expr::Ctor(Ctor {
                line,
                col,
                name: t.val.clone(),
                arg: a,
                ty: None,
                targs,
                inst: None,
            }));
        }
        if self.at("spent", 0) {
            self.next();
            return Ok(Expr::Spent(Spent {
                line: t.line,
                col: t.col,
                ty: None,
            }));
        }
        if self.at("result", 0) {
            self.bump();
            return Ok(Expr::Var(Var {
                line,
                col,
                name: "result".to_string(),
                ty: None,
            }));
        }
        if self.at("forall", 0) || self.at("exists", 0) {
            self.bump();
            let v = self.ident()?.val;
            self.expect("in")?;
            let lo = self.add()?;
            self.expect("..")?;
            let hi = self.add()?;
            let triggers = self.quant_triggers()?;
            self.expect(":")?;
            let body = self.expr()?;
            return Ok(Self::quant(&t, v, lo, hi, body, triggers));
        }
        if t.kind == Kind::Id
            && matches!(t.val.as_str(), "sum" | "count" | "max" | "min")
            && self.at("(", 1)
            && self.peek(2).kind == Kind::Id
            && self.at("in", 3)
        {
            self.bump();
            self.bump();
            let v = self.ident()?.val;
            self.expect("in")?;
            let lo = self.add()?;
            self.expect("..")?;
            let hi = self.add()?;
            let triggers = self.quant_triggers()?;
            self.expect(":")?;
            let body = self.expr()?;
            self.expect(")")?;
            return Ok(Self::quant(&t, v, lo, hi, body, triggers));
        }
        if self.at("is_variant", 0) {
            self.bump();
            self.expect("(")?;
            let v = self.expr()?;
            self.expect(",")?;
            let (en, vt) = self.enum_ref()?;
            self.expect(")")?;
            return Ok(Expr::IsVariant(IsVariant {
                line,
                col,
                value: Box::new(v),
                enum_name: en.val,
                variant: vt.val,
                ty: None,
                enum_ty: None,
            }));
        }
        if self.at("variant_field", 0) {
            self.bump();
            self.expect("(")?;
            let v = self.expr()?;
            self.expect(",")?;
            let (en, vt) = self.enum_ref()?;
            self.expect(",")?;
            let f = self.ident()?;
            self.expect(")")?;
            return Ok(Expr::VariantField(VariantField {
                line,
                col,
                value: Box::new(v),
                enum_name: en.val,
                variant: vt.val,
                field: f.val,
                ty: None,
                enum_ty: None,
            }));
        }
        if self.at("crate", 0) {
            return self.crate_expr();
        }
        if t.kind == Kind::Id {
            self.bump();
            if let Some(len) = self.scope.get(&t.val).filter(|n| n.is_const_arg()) {
                if !self.at("(", 0) && !self.at("::", 0) {
                    let value = Expr::Call(Call {
                        line,
                        col,
                        name: CONST_VALUE.into(),
                        args: vec![],
                        ty: None,
                        targs: Some(vec![len.clone()]),
                        inst: None,
                        old: None,
                        opaque_c: false,
                        ens_c: false,
                    });
                    if self.in_closure {
                        // A lifted callback has no type parameters. Capture the specialized caller's value.
                        let name = format!("pruv_clconst_{}", len.index);
                        self.closure_consts.entry(len.index).or_insert_with(|| {
                            Stmt::Let(Let {
                                line,
                                col,
                                name: name.clone(),
                                ty: "i64".into(),
                                mutable: false,
                                ghost: false,
                                borrowed: false,
                                refine: None,
                                value,
                            })
                        });
                        return Ok(Expr::Var(Var {
                            line,
                            col,
                            name,
                            ty: None,
                        }));
                    }
                    return Ok(value);
                }
            }
            if self.consts.contains_key(&t.val) && !self.at("(", 0) && !self.at("::", 0) {
                if self.consts[&t.val].cells.is_some() {
                    self.expect("[")?;
                    let start = self.i;
                    let index = self.expr()?;
                    self.expect("]")?;
                    // Qualified operands need module resolution before constant evaluation.
                    if self.t[start..self.i].iter().any(|tok| tok.val == "crate") {
                        let array = Expr::Var(Var {
                            line,
                            col,
                            name: t.val,
                            ty: None,
                        });
                        return Ok(Expr::Index(Index {
                            line,
                            col,
                            array: Box::new(array),
                            index: Box::new(index),
                            ty: None,
                        }));
                    }
                    return self.consts[&t.val].cell(&index);
                } else {
                    let item = &self.consts[&t.val];
                    return Ok(Expr::IntLit(IntLit {
                        line,
                        col,
                        value: item.value.clone(),
                        ty: Some(item.ty.clone()),
                        kind: LitKind::Const(t.val.clone()),
                    }));
                }
            }
            let mut targs: Option<Vec<GType>> = None;
            if self.at("::", 0) && self.at("<", 1) {
                // G3: f::<T>(x), S::<A, B> { .. }, E::<A, B>::V(x)
                self.u16_key_ok = t.val.starts_with("map_"); // SD-LANG-31 R-6e-5a: map_get::<[u16], V>
                self.u16_buffer_ok = t.val == "load_le"; // Allow the u8 width argument; word_call validates the type.
                                                         // R-6z1-13: a cast target is a scalar width, not a generic payload.
                targs = Some(if t.val == "f64_sat" {
                    self.bump();
                    self.bump();
                    self.parse_type_args(true, true)?
                } else {
                    self.expr_targs()?
                });
                if !(self.at("::", 0) || self.at("(", 0) || (self.at("{", 0) && is_upper(&t.val))) {
                    let p = self.peek(0).clone();
                    return Err(self.generic_syntax(
                        &p,
                        "a type application must be followed by `(`, `{` or `::Variant`",
                        "write f::<T>(x), Pair::<A, B> { .. } or Choice::<A, B>::Left(x)",
                    ));
                }
            }
            if self.at("::", 0)
                && (self.at("(", 2) || (self.at("::", 2) && self.at("<", 3)))
                && self
                    .impl_fns
                    .contains(&(t.val.clone(), self.peek(1).val.clone()))
            {
                // P9b: `Owner::f(args)` calls the impl function `Owner__f` (arguments written with their modes);
                // P9b-3: `Owner::<A>::f::<U>(args)` passes the owner's then the function's type arguments
                self.bump();
                let ft = self.next();
                let owner_n = targs.as_ref().map_or(0, |v| v.len());
                if self.at("::", 0) {
                    targs
                        .get_or_insert_with(Vec::new)
                        .extend(self.expr_targs()?);
                }
                // P9b-3 audit: written type arguments stand where Rust wants them: the block's on the owner
                // (`Owner::<A>::f`), the function's own after it (`::f::<U>`); the checker only sees their sum
                let want = self.impl_arity.get(&t.val).copied().unwrap_or(0);
                if targs.is_some() && owner_n != want {
                    return Err(self.generic_syntax(&t,
                        &format!("{} takes {} type argument(s) on the type (`{}::<..>::{}`), the function's own after `::{}`",
                            t.val, want, t.val, ft.val, ft.val),
                        &format!("write {}{}::{}::<U, ..>(..)", t.val, if want > 0 { "::<A, ..>" } else { "" }, ft.val)));
                }
                let args = self.call_args()?;
                return Ok(Expr::Call(Call {
                    line,
                    col,
                    name: format!("{}__{}", t.val, ft.val),
                    args,
                    ty: None,
                    targs,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                }));
            }
            if self.at("::", 0) {
                self.bump();
                let vt = self.variant_name()?;
                let mut args = Vec::new();
                if self.at("(", 0) {
                    let lp = self.next();
                    if self.at(")", 0) {
                        return Err(self.err(
                            "empty parentheses after a variant",
                            format!(
                                "write `{}::{}` for a variant without fields, or pass its fields as arguments",
                                t.val, vt.val
                            ),
                            Some(&lp),
                        ));
                    }
                    while !self.at(")", 0) {
                        args.push(self.expr()?);
                        if !self.at(")", 0) {
                            self.expect(",")?;
                        }
                    }
                    self.expect(")")?;
                }
                return Ok(Expr::EnumCtor(EnumCtor {
                    line,
                    col,
                    enum_name: t.val.clone(),
                    variant: vt.val,
                    args,
                    ty: None,
                    targs,
                    inst: None,
                }));
            }
            if is_upper(&t.val) && self.at("{", 0) {
                self.bump();
                let mut inits = Vec::new();
                while !self.at("}", 0) {
                    let fname = self.ident()?;
                    self.expect(":")?;
                    let value = self.expr()?;
                    inits.push(FieldInit {
                        line: fname.line,
                        col: fname.col,
                        name: fname.val,
                        value,
                    });
                    if !self.at("}", 0) {
                        self.expect(",")?;
                    }
                }
                self.expect("}")?;
                return Ok(Expr::StructLit(StructLit {
                    line,
                    col,
                    name: t.val.clone(),
                    fields: inits,
                    ty: None,
                    targs,
                    inst: None,
                }));
            }
            if self.at("(", 0) {
                self.bump();
                let mut args = Vec::new();
                while !self.at(")", 0) {
                    args.push(self.arg_expr()?); // G5: `inout name` marker
                    if !self.at(")", 0) {
                        self.expect(",")?;
                    }
                }
                self.expect(")")?;
                return Ok(Expr::Call(Call {
                    line,
                    col,
                    name: t.val.clone(),
                    args,
                    ty: None,
                    targs,
                    inst: None,
                    old: None,
                    opaque_c: false,
                    ens_c: false,
                }));
            }
            return Ok(Expr::Var(Var {
                line,
                col,
                name: t.val,
                ty: None,
            }));
        }
        Err(self.err(
            format!("expected an expression, found {}", t.repr()),
            "",
            None,
        ))
    }

    fn quant(t: &Tok, var: String, lo: Expr, hi: Expr, body: Expr, triggers: Vec<Expr>) -> Expr {
        Expr::Quant(Quant {
            line: t.line,
            col: t.col,
            kind: t.val.clone(),
            var,
            lo: Box::new(lo),
            hi: Box::new(hi),
            body: Box::new(body),
            ty: None,
            triggers,
        })
    }

    /// R-6-3: `trigger t1, t2` right after the hi bound; `trigger` is a contextual word (an ordinary identifier elsewhere).
    fn quant_triggers(&mut self) -> R<Vec<Expr>> {
        let mut out = Vec::new();
        let t = self.peek(0);
        if !(t.kind == Kind::Id && t.val == "trigger") {
            return Ok(out);
        }
        self.bump();
        out.push(self.add()?);
        while self.at(",", 0) {
            self.bump();
            out.push(self.add()?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ret_expr(src: &str) -> Expr {
        let p = parse_source(&format!("fn f() -> i64 {{ return {}; }}", src)).unwrap();
        match &p.functions[0].body[0] {
            Stmt::Return(Return { value: Some(e), .. }) => e.clone(),
            _ => panic!("not a return"),
        }
    }

    fn int_of(e: &Expr) -> (String, i64) {
        match e {
            Expr::IntLit(i) => (i.value.clone(), i.col),
            other => panic!("not an IntLit: {:?}", other),
        }
    }

    #[test]
    fn lang48_at_binders_cannot_shadow_constants() {
        for src in [
            "fn f<const N: i64>(x: Option<i64>) -> i64 {
                match x { Some(N @ _) => { return N; } None => { return 0; } }
            }",
            "const T: [i64; 1] = [7];
             fn f(x: Option<i64>) -> i64 {
                match x { Some(T @ _) => { return 1; } None => { return 0; } }
             }",
        ] {
            assert_eq!(parse_source(src).unwrap_err().code, "const_shadow");
        }
    }

    #[test]
    fn cold_attribute() {
        let p = parse_source("#[cold] fn f() -> i64 { return 1; }\nfn g() -> i64 { return 2; }")
            .unwrap();
        assert_eq!(p.functions[0].attribute, Some(FnAttribute::Cold));
        assert_eq!(p.functions[1].attribute, None);
        let e = parse_source("#[hot] fn f() -> i64 { return 1; }").unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.line, e.col),
            ("unknown_attribute", 1, 1)
        );
        let e = parse_source("#[cold] pub fn f() -> i64 { return 1; }").unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.line, e.col),
            ("attribute_position", 1, 1)
        );
        let e = parse_source("fn f() -> i64 {\n  #[cold]\n  return 1;\n}").unwrap_err();
        assert_eq!(
            (e.code.as_str(), e.line, e.col),
            ("attribute_position", 2, 3)
        );
    }

    #[test]
    fn negative_folding() {
        assert_eq!(int_of(&ret_expr("--5")).0, "5");
        assert_eq!(int_of(&ret_expr("-(5)")).0, "-5");
        assert_eq!(int_of(&ret_expr("-0")).0, "0");
        assert_eq!(
            int_of(&ret_expr("-9223372036854775808")),
            ("-9223372036854775808".to_string(), 24)
        );
        assert!(matches!(ret_expr("!5"), Expr::Unary(_)));
        assert_eq!(
            int_of(&ret_expr("340282366920938463463374607431768211456")).0,
            "340282366920938463463374607431768211456"
        );
    }

    #[test]
    fn unicode_column_and_errors() {
        let e = parse_source("fn // éé").unwrap_err();
        assert_eq!((e.line, e.col), (1, 9));
        assert_eq!(e.message, "expected identifier, found None");
        let e = parse_source("fn f() -> i64 {\r\n  return 1\r\n}").unwrap_err();
        assert_eq!((e.line, e.col), (3, 1));
        assert_eq!(e.message, "expected ';' but found '}'");
        assert_eq!(e.fix, "insert ';'");
    }

    #[test]
    fn crlf_and_cr() {
        let e = parse_source("fn f() -> i64 {\r  $").unwrap_err();
        assert_eq!((e.code.as_str(), e.line, e.col), ("bad_char", 2, 3));
    }
}

fn cost_syntax(t: &Tok) -> PruvError {
    PruvError::new(
        "parse",
        t.line,
        t.col,
        "cost_syntax",
        "cost needs one expression and must be the last header clause",
        "write requires* ensures* decreases? cost <i64 expression>",
    )
}
