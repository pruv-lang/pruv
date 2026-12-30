//! G3: the shared specialization plan (counterpart of pruvc/mono.py, G3_SPEC 5.1, 5.2).
//!
//! ```text
//! let plan = specialize(&prog)?;   // prog: a fully checked Program; never mutated
//! ```
//!
//! `plan.program` is a NEW, fully concrete Program in which
//!  * every generic function specialization is an ordinary Function named by its stem (`pruv_g3_f_...`);
//!    code generation treats the reserved prefix as "private" (the Python AST has a `private` flag, this AST none),
//!  * every generic nominal application is an ordinary StructDecl / EnumDecl named by its stem (`pruv_g3_t_...`),
//!  * every type key is concrete: a nominal application is its stem, Option<X> / Result<X> keep their argument unless
//!    X is i64 (legacy `option` / `result`), concrete arrays use builtin keys.
//!
//! Roots are all non-generic functions. Concrete generic calls, struct literals and enum constructors (recorded in
//! `.inst` by the checker) are substituted and followed with a work list. `ensures` is dropped; loop invariants,
//! `decreases` and `requires` are copied (and followed) exactly like Python `cp`, in the same field order, so the
//! first limit trigger (and the position recorded for it) is the same.
//!
//! Limits: 4096 function specializations, 4096 nominal applications, instantiated type depth 128, 65536 type nodes
//! -> `MonoError::Limit` (a PruvError codegen/specialization_limit with Python's exact text); no plan is produced.
//!
//! Python shares sub-types between substitutions, so `measure` there is linear. Here a type is measured
//! "virtually" (template + substitution, without building the substituted type); the type is built only after
//! it passed the limits.

use crate::ast::*;
use crate::diagnostic::{plain_line, PruvError};
use crate::foreign::is_catalog;
use crate::gtype::{
    bind_args, decl_owner, encode, fn_owner, format_type, is_g3_key, mk_array, mk_option,
    mk_result_with_error, spec_fn_stem, spec_type_stem, substitute, GType, Mapping, ParamId,
};
use crate::modules::{encode_name, encode_stem, ident_key, safe_type, G4};
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

// Shared with pruvc (pruvc/data/mono_limits.json, tools/gen_shared.py).
pub use crate::shared_tables::mono_limits::{
    MAX_DEPTH, MAX_FN_SPECS, MAX_TYPE_APPS, MAX_TYPE_NODES,
};

/// Failure of `specialize`: a limit diagnostic (exit 1) or an internal defect (exit 3).
#[derive(Debug, Clone)]
pub enum MonoError {
    Limit(PruvError),
    Internal(String),
}

type MR<T> = Result<T, MonoError>;

/// One specialization of a generic function (the concrete Function is taken out when the plan is assembled).
struct FnSpec {
    name: String,
    args: Vec<GType>,
    stem: String,
    encs: Vec<String>,
    func: Option<Function>,
}

/// One application of a generic struct/enum.
struct TySpec {
    name: String,
    args: Vec<GType>,
    stem: String,
    encs: Vec<String>,
    decl: Option<TypeDecl>,
}

/// Result of `specialize`: the concrete program, the generic specialization stems in output order and the roots.
#[derive(Debug, Clone)]
pub struct SpecPlan {
    pub program: Program,
    pub fn_stems: Vec<String>,
    pub type_stems: Vec<String>,
    /// Type arguments retained for LLVM layout diagnostics after nominal lowering.
    pub args: HashMap<String, Vec<GType>>,
    /// non-generic function names in declaration order
    pub roots: Vec<String>,
}

enum Item {
    Fn(usize),
    Ty(usize),
}

/// (depth, tree node count) of a (virtually substituted) type; `kind` tells whether it is exactly i64 (1), bool (2)
/// u8 (3) or u16 (4) so `[X]` / `Option<X>` / `Result<X>` normalize like gtype::substitute; `args` whether it has arguments.
#[derive(Clone, Copy)]
struct Meas {
    depth: u64,
    nodes: u64,
    kind: u8,
    args: bool,
}

const LEAF: Meas = Meas {
    depth: 1,
    nodes: 1,
    kind: 0,
    args: false,
};

fn meas_with(t: &GType, pm: &HashMap<ParamId, Meas>) -> Meas {
    if let Some(o) = &t.owner {
        return pm.get(&(o.clone(), t.index)).copied().unwrap_or(LEAF);
    }
    if t.args.is_empty() {
        let kind = match t.name.as_str() {
            "i64" => 1,
            "bool" => 2,
            "u8" => 3,
            "u16" => 4,
            _ => 0,
        };
        // the legacy Option<i64> / Result<i64> constants stand for a one-argument application (depth 2)
        if t.name == "option" || t.name == "result" {
            return Meas {
                depth: 2,
                nodes: 2,
                kind: 0,
                args: false,
            };
        }
        return Meas {
            depth: 1,
            nodes: 1,
            kind,
            args: false,
        };
    }
    let mut ms: Vec<Meas> = t.args.iter().map(|a| meas_with(a, pm)).collect();
    if t.name == "result" && ms.len() == 2 && ms[1].kind == 1 {
        ms.pop();
    }
    let depth = 1 + ms.iter().map(|m| m.depth).max().unwrap_or(0);
    let nodes = ms.iter().fold(1u64, |s, m| s.saturating_add(m.nodes));
    if ms.len() == 1 {
        let k = ms[0].kind;
        if t.name == "array" && (1..=4).contains(&k) {
            return LEAF; // mk_array normalizes to the legacy array
        }
        if (t.name == "option" || t.name == "result") && k == 1 {
            return Meas {
                depth: 2,
                nodes: 2,
                kind: 0,
                args: false,
            }; // legacy Option<i64> / Result<i64>
        }
    }
    Meas {
        depth,
        nodes,
        kind: 0,
        args: true,
    }
}

fn put(parts: &mut String, size: &mut usize, limit: usize, s: &str) -> Result<(), ()> {
    parts.push_str(s);
    *size += s.chars().count();
    if *size > limit {
        Err(())
    } else {
        Ok(())
    }
}

struct Mono<'a> {
    prog: &'a Program,
    tindex: HashMap<String, usize>,
    findex: HashMap<String, usize>,
    fns: Vec<FnSpec>,
    fn_idx: HashMap<String, usize>,
    types: Vec<TySpec>,
    ty_idx: HashMap<String, usize>,
    queue: VecDeque<Item>,
    map: Mapping,
    pmeas: HashMap<ParamId, Meas>,
    pos: (i64, i64),
    /// G4: Some in explicit visibility mode (Python `prog.explicit`)
    g4: Option<&'a G4>,
    /// G4 (explicit mode only): identity -> Rust stem of every NONGENERIC function / type. Root host entries and root
    /// `pub` types keep their source spelling; everything else gets its encoded stem (modules::encode_stem).
    rfns: HashMap<String, String>,
    rtypes: HashMap<String, String>,
}

impl<'a> Mono<'a> {
    fn new(prog: &'a Program, g4: Option<&'a G4>) -> Mono<'a> {
        let mut tindex = HashMap::new();
        for (i, d) in prog.types.iter().enumerate() {
            tindex.entry(d.name().to_string()).or_insert(i); // first declaration wins
        }
        let mut findex = HashMap::new();
        for (i, f) in prog.functions.iter().enumerate() {
            findex.entry(f.name.clone()).or_insert(i);
        }
        let mut rfns: HashMap<String, String> = HashMap::new();
        let mut rtypes: HashMap<String, String> = HashMap::new();
        if let Some(g) = g4 {
            // A standalone source has no module namespace to encode for these Rust items.
            let standalone = g.modules.len() == 1;
            for (i, f) in prog.functions.iter().enumerate() {
                if f.tparams.is_empty() && findex.get(&f.name) == Some(&i) {
                    let m = &g.fn_meta[i];
                    let stem = if let Some(pkg) = &m.pkg {
                        // G4b-1: a dependency item, stem from the package name
                        let mut comps = vec![pkg.clone()];
                        comps.extend(g.modules[m.module].path.iter().cloned());
                        comps.push(m.src_name.clone());
                        format!("pruv_p_f_{}", encode_name(&comps))
                    } else if (m.host_entry && g.modules[m.module].path.is_empty())
                        || (standalone && f.borrow_from.is_some())
                    {
                        m.src_name.clone()
                    } else {
                        let mut comps = g.modules[m.module].path.clone();
                        comps.push(m.src_name.clone());
                        encode_stem("f", &comps)
                    };
                    rfns.insert(f.name.clone(), stem);
                }
            }
            for (i, d) in prog.types.iter().enumerate() {
                if d.tparams().is_empty() && tindex.get(d.name()) == Some(&i) {
                    let m = &g.ty_meta[i];
                    let path = &g.modules[m.module].path;
                    let stem = if let Some(pkg) = &m.pkg {
                        let mut comps = vec![pkg.clone()];
                        comps.extend(path.iter().cloned());
                        comps.push(m.src_name.clone());
                        format!("pruv_p_t_{}", encode_name(&comps))
                    } else if path.is_empty()
                        && (m.is_pub || standalone && crate::borrowed::borrowing_decl(d))
                    {
                        m.src_name.clone()
                    } else {
                        let mut comps = path.clone();
                        comps.push(m.src_name.clone());
                        encode_stem("t", &comps)
                    };
                    rtypes.insert(d.name().to_string(), stem);
                }
            }
        }
        Mono {
            prog,
            g4,
            rfns,
            rtypes,
            tindex,
            findex,
            fns: Vec::new(),
            fn_idx: HashMap::new(),
            types: Vec::new(),
            ty_idx: HashMap::new(),
            queue: VecDeque::new(),
            map: Mapping::new(),
            pmeas: HashMap::new(),
            pos: (1, 1),
        }
    }

    fn set_map(&mut self, m: Mapping) {
        let empty: HashMap<ParamId, Meas> = HashMap::new();
        let mut pm = HashMap::new();
        for (k, v) in &m {
            pm.insert(k.clone(), meas_with(v, &empty));
        }
        self.map = m;
        self.pmeas = pm;
    }

    fn meas(&self, t: &GType) -> Meas {
        meas_with(t, &self.pmeas)
    }

    // ---------- G4 naming (explicit mode) ----------
    /// the name token of a generic declaration inside a pruv_g3 stem / argument encoding
    /// borrowed outside explicit mode, so legacy specialization requests copy nothing before the lookup
    fn gname<'n>(&self, name: &'n str) -> Cow<'n, str> {
        if self.g4.is_some() {
            Cow::Owned(ident_key(name)) // G4b-1: a dependency identity (@pkg::..) gets the "p" key token
        } else {
            Cow::Borrowed(name)
        }
    }

    fn enc(&self, t: &GType) -> Result<String, String> {
        if self.g4.is_some() {
            encode(&safe_type(t))
        } else {
            encode(t)
        }
    }

    fn safe_args<'n>(&self, args: &'n [GType]) -> Cow<'n, [GType]> {
        if self.g4.is_some() {
            Cow::Owned(args.iter().map(safe_type).collect())
        } else {
            Cow::Borrowed(args)
        }
    }

    /// explicit mode: a nongeneric nominal type gets its Rust stem
    fn nom(&self, c: &GType) -> GType {
        if self.g4.is_some() && c.owner.is_none() && c.args.is_empty() {
            if let Some(r) = self.rtypes.get(&c.name) {
                return GType::new(r, Vec::new());
            }
        }
        c.clone()
    }

    /// G9 metadata of the concrete program: in explicit mode the same metadata over the Rust stems
    fn g9_meta(&self, m: &G9Meta) -> G9Meta {
        if self.g4.is_none() {
            return m.clone();
        }
        let ren = |n: &str| self.rtypes.get(n).cloned().unwrap_or_else(|| n.to_string());
        let mut boxed: Vec<String> = Vec::new();
        for lab in &m.boxed {
            // "Type.field" / "Type::Variant.field" over identities
            let (head, field) = match lab.rfind('.') {
                Some(i) => (&lab[..i], &lab[i + 1..]),
                None => ("", lab.as_str()),
            };
            if self.rtypes.contains_key(head) {
                boxed.push(format!("{}.{}", ren(head), field));
            } else {
                let (tn, v) = match head.rfind("::") {
                    Some(i) => (&head[..i], &head[i + 2..]),
                    None => ("", head),
                };
                boxed.push(format!("{}::{}.{}", ren(tn), v, field));
            }
        }
        G9Meta {
            type_sccs: m
                .type_sccs
                .iter()
                .map(|g| g.iter().map(|n| ren(n.as_str())).collect())
                .collect(),
            boxed,
            resources: m.resources.iter().map(|n| ren(n.as_str())).collect(),
            extended: m.extended.iter().map(|n| ren(n.as_str())).collect(),
            fn_sccs: m.fn_sccs.clone(),
        }
    }

    // ---------- errors ----------
    fn limit(&self, msg: String) -> MonoError {
        MonoError::Limit(PruvError::new(
            "codegen",
            plain_line(self.pos.0), // Python raises this without `file`
            self.pos.1,
            "specialization_limit",
            msg,
            "reduce the number or the nesting depth of generic instantiations",
        ))
    }

    /// format_type, cut off after about `limit` characters, of `t` under the current substitution
    fn short_type(&self, t: &GType, limit: usize) -> String {
        let mut parts = String::new();
        let mut size = 0usize;
        let r = self.short_go(t, limit, &mut parts, &mut size);
        if r.is_err() {
            parts.push_str("...");
        }
        parts
    }

    fn short_go(
        &self,
        x: &GType,
        limit: usize,
        parts: &mut String,
        size: &mut usize,
    ) -> Result<(), ()> {
        if let Some(o) = &x.owner {
            return match self.map.get(&(o.clone(), x.index)) {
                Some(r) => self.short_go(r, limit, parts, size),
                None => put(parts, size, limit, &format_type(x)),
            };
        }
        if x.args.is_empty() {
            return put(parts, size, limit, &format_type(x));
        }
        let args = if x.name == "result" && x.args.len() == 2 && self.meas(&x.args[1]).kind == 1 {
            &x.args[..1]
        } else {
            &x.args
        };
        if args.len() == 1 {
            let k = self.meas(&x.args[0]).kind;
            let leaf = match (x.name.as_str(), k) {
                ("option", 1) => Some("Option<i64>"),
                ("result", 1) => Some("Result<i64>"),
                ("array", 1) => Some("[i64]"),
                ("array", 2) => Some("[bool]"),
                ("array", 3) => Some("[u8]"),
                ("array", 4) => Some("[u16]"),
                _ => None,
            };
            if let Some(s) = leaf {
                return put(parts, size, limit, s);
            }
        }
        if x.name == "array" {
            put(parts, size, limit, "[")?;
            self.short_go(&x.args[0], limit, parts, size)?;
            return put(parts, size, limit, "]");
        }
        let shown = match x.name.as_str() {
            "option" => "Option",
            "result" => "Result",
            other => other,
        };
        put(parts, size, limit, &format!("{}<", shown))?;
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                put(parts, size, limit, ", ")?;
            }
            self.short_go(a, limit, parts, size)?;
        }
        put(parts, size, limit, ">")
    }

    /// depth and size limits of one (virtual) type, checked before it is built, encoded or lowered
    fn check_shape(&self, m: Meas, what: &str, shown: &GType) -> MR<()> {
        if m.depth > MAX_DEPTH {
            return Err(self.limit(format!(
                "instantiated type nesting depth {} exceeds the limit of {} ({}: {})",
                m.depth,
                MAX_DEPTH,
                what,
                self.short_type(shown, 64)
            )));
        }
        if m.nodes > MAX_TYPE_NODES {
            return Err(self.limit(format!(
                "instantiated type has more than {} nodes ({}: {})",
                MAX_TYPE_NODES,
                what,
                self.short_type(shown, 64)
            )));
        }
        Ok(())
    }

    // ---------- types ----------
    fn ty_key(&mut self, k: &str) -> MR<String> {
        if !is_g3_key(k) {
            // G4: a nongeneric nominal type gets its Rust stem
            if let Some(r) = self.rtypes.get(k) {
                return Ok(r.clone());
            }
            return Ok(k.to_string()); // a legacy name: no arguments, no parameter
        }
        let g = GType::try_from_key(k).map_err(MonoError::Internal)?;
        Ok(self.ty_g(&g)?.to_key())
    }

    fn ty_opt(&mut self, k: &Option<String>) -> MR<Option<String>> {
        match k {
            None => Ok(None),
            Some(s) => Ok(Some(self.ty_key(s)?)),
        }
    }

    /// concrete, lowered form of a declared/checked type in the current substitution
    fn ty_g(&mut self, t: &GType) -> MR<GType> {
        if t.owner.is_none() && t.args.is_empty() {
            return Ok(self.nom(t));
        }
        if let Some(o) = &t.owner {
            if !self.map.contains_key(&(o.clone(), t.index)) {
                return Err(MonoError::Internal(format!(
                    "specialization: unbound type parameter {}",
                    t.name
                )));
            }
        }
        let m = self.meas(t);
        if !m.args {
            return Ok(self.nom(&substitute(t, &self.map)));
        }
        self.check_shape(m, "type", t)?;
        let c = substitute(t, &self.map);
        self.lower(&c)
    }

    fn lower(&mut self, c: &GType) -> MR<GType> {
        if c.owner.is_some() {
            return Err(MonoError::Internal(format!(
                "specialization: unbound type parameter {}",
                c.name
            )));
        }
        if c.args.is_empty() {
            return Ok(self.nom(c));
        }
        match c.name.as_str() {
            "@ref" => Ok(c.clone()),
            _ if c.is_fixed() => Ok(GType::new(&c.name, vec![self.lower(&c.args[0])?])),
            "array" => Ok(mk_array(self.lower(&c.args[0])?)),
            "option" => Ok(mk_option(self.lower(&c.args[0])?)),
            "result" => {
                let x = self.lower(&c.args[0])?;
                let e = match c.result_error() {
                    Some(e) => self.lower(e)?,
                    None => GType::i64(),
                };
                Ok(mk_result_with_error(x, e))
            }
            // G6: Vec<T> / HashMap<K, V> keep their name, the arguments are lowered
            "vec" | "vecdeque" | "hashmap" | "hashset" => {
                let mut args = Vec::with_capacity(c.args.len());
                for a in &c.args {
                    args.push(self.lower(a)?);
                }
                Ok(GType::new(&c.name, args))
            }
            _ => {
                let stem = self.request_type(&c.name, &c.args)?;
                Ok(GType::new(&stem, Vec::new()))
            }
        }
    }

    /// register the application name<args> (concrete args, already within the limits); returns its stem
    fn request_type(&mut self, name: &str, args: &[GType]) -> MR<String> {
        let stem = spec_type_stem(&self.gname(name), &self.safe_args(args))
            .map_err(MonoError::Internal)?;
        if self.ty_idx.contains_key(&stem) {
            return Ok(stem);
        }
        if self.types.len() >= MAX_TYPE_APPS {
            let shown: Vec<String> = args.iter().map(|a| self.short_type(a, 32)).collect();
            return Err(self.limit(format!(
                "more than {} distinct generic type applications (trigger: {}<{}>)",
                MAX_TYPE_APPS,
                name,
                shown.join(", ")
            )));
        }
        let mut encs = Vec::new();
        for a in args {
            encs.push(self.enc(a).map_err(MonoError::Internal)?);
        }
        let i = self.types.len();
        self.types.push(TySpec {
            name: name.to_string(),
            args: args.to_vec(),
            stem: stem.clone(),
            encs,
            decl: None,
        });
        self.ty_idx.insert(stem.clone(), i);
        self.queue.push_back(Item::Ty(i));
        Ok(stem)
    }

    /// the application written at a struct literal / enum constructor (templates: `inst.args`)
    fn request_type_inst(&mut self, name: &str, targs: &[GType]) -> MR<String> {
        let whole = GType::new(name, targs.to_vec());
        // an application is never normalized away (a nominal name): depth/size of Type(name, args)
        let m = if targs.is_empty() {
            LEAF
        } else {
            self.app_meas(targs)
        };
        self.check_shape(m, &format!("application of {}", name), &whole)?;
        let args: Vec<GType> = targs.iter().map(|a| substitute(a, &self.map)).collect();
        self.request_type(name, &args)
    }

    fn app_meas(&self, targs: &[GType]) -> Meas {
        let ms: Vec<Meas> = targs.iter().map(|a| self.meas(a)).collect();
        let depth = 1 + ms.iter().map(|m| m.depth).max().unwrap_or(0);
        let nodes = ms.iter().fold(1u64, |s, m| s.saturating_add(m.nodes));
        Meas {
            depth,
            nodes,
            kind: 0,
            args: true,
        }
    }

    fn request_fn_inst(&mut self, name: &str, targs: &[GType]) -> MR<String> {
        for a in targs {
            let m = self.meas(a);
            self.check_shape(m, &format!("type argument of function {}", name), a)?;
        }
        let args: Vec<GType> = targs.iter().map(|a| substitute(a, &self.map)).collect();
        let stem =
            spec_fn_stem(&self.gname(name), &self.safe_args(&args)).map_err(MonoError::Internal)?;
        if self.fn_idx.contains_key(&stem) {
            return Ok(stem);
        }
        if self.fns.len() >= MAX_FN_SPECS {
            let shown: Vec<String> = args.iter().map(|a| self.short_type(a, 32)).collect();
            return Err(self.limit(format!(
                "more than {} distinct generic function specializations (trigger: {}<{}>)",
                MAX_FN_SPECS,
                name,
                shown.join(", ")
            )));
        }
        let mut encs = Vec::new();
        for a in &args {
            encs.push(self.enc(a).map_err(MonoError::Internal)?);
        }
        let i = self.fns.len();
        self.fns.push(FnSpec {
            name: name.to_string(),
            args,
            stem: stem.clone(),
            encs,
            func: None,
        });
        self.fn_idx.insert(stem.clone(), i);
        self.queue.push_back(Item::Fn(i));
        Ok(stem)
    }

    // ---------- copying with substitution (field order = Python dataclass field order) ----------
    fn cp_es(&mut self, es: &[Expr]) -> MR<Vec<Expr>> {
        let mut out = Vec::with_capacity(es.len());
        for e in es {
            out.push(self.cp_e(e)?);
        }
        Ok(out)
    }

    fn bx(&mut self, e: &Expr) -> MR<Box<Expr>> {
        Ok(Box::new(self.cp_e(e)?))
    }

    // Specialization rebuilds typed nodes in discovery order and resets inout refinement metadata.
    fn cp_e(&mut self, e: &Expr) -> MR<Expr> {
        Ok(match e {
            Expr::Spent(x) => Expr::Spent(Spent {
                line: x.line,
                col: x.col,
                ty: self.ty_opt(&x.ty)?,
            }),
            Expr::IntLit(x) => Expr::IntLit(IntLit {
                line: x.line,
                col: x.col,
                value: x.value.clone(),
                ty: self.ty_opt(&x.ty)?,
                kind: x.kind.clone(),
            }),
            Expr::BoolLit(x) => Expr::BoolLit(BoolLit {
                line: x.line,
                col: x.col,
                value: x.value,
                ty: self.ty_opt(&x.ty)?,
            }),
            Expr::StrLit(x) => Expr::StrLit(StrLit {
                line: x.line,
                col: x.col,
                value: x.value.clone(),
                ty: self.ty_opt(&x.ty)?,
                empty: x.empty,
            }),
            Expr::Var(x) => Expr::Var(Var {
                line: x.line,
                col: x.col,
                name: x.name.clone(),
                ty: self.ty_opt(&x.ty)?,
            }),
            Expr::Move(x) => Expr::Move(Move {
                line: x.line,
                col: x.col,
                name: x.name.clone(),
                fields: x.fields.clone(),
                ty: self.ty_opt(&x.ty)?,
            }),
            Expr::InoutArg(x) => {
                let expr = self.bx(&x.expr)?;
                Expr::InoutArg(InoutArg {
                    line: x.line,
                    col: x.col,
                    expr,
                    ty: self.ty_opt(&x.ty)?,
                    fill_range: None,
                    post_refine: Vec::new(),
                })
            }
            Expr::Unary(x) => {
                let operand = self.bx(&x.operand)?;
                Expr::Unary(Unary {
                    line: x.line,
                    col: x.col,
                    op: x.op.clone(),
                    operand,
                    ty: self.ty_opt(&x.ty)?,
                })
            }
            Expr::Binary(x) => {
                let left = self.bx(&x.left)?;
                let right = self.bx(&x.right)?;
                Expr::Binary(Binary {
                    line: x.line,
                    col: x.col,
                    op: x.op.clone(),
                    left,
                    right,
                    ty: self.ty_opt(&x.ty)?,
                })
            }
            Expr::Call(x) if x.name == CONST_VALUE => {
                let len = substitute(&x.targs.as_ref().unwrap()[0], &self.map)
                    .const_value()
                    .ok_or_else(|| {
                        MonoError::Internal("specialization: unresolved const value".into())
                    })?;
                Expr::IntLit(IntLit {
                    line: x.line,
                    col: x.col,
                    value: len.to_string(),
                    ty: Some("i64".into()),
                    kind: LitKind::Int,
                })
            }
            Expr::Call(x) => {
                let mut args = self.cp_es(&x.args)?;
                if crate::foreign::is_vec_callback(&x.name) {
                    if let Some(Expr::Var(callback)) = args.get_mut(1) {
                        if let Some(stem) = self.rfns.get(&callback.name) {
                            callback.name = stem.clone();
                        }
                    }
                    // A lifted comparator closure (a partial call) is renamed like its function
                    if let Some(Expr::Call(lit)) = args.get_mut(1) {
                        if let Some(stem) = self.rfns.get(&lit.name) {
                            lit.name = stem.clone();
                        }
                    }
                }
                let ty = self.ty_opt(&x.ty)?;
                // Casts keep their spelling and their checked operand and result types.
                if crate::intwidth::of(&x.name).is_some() {
                    return Ok(Expr::Call(Call {
                        line: x.line,
                        col: x.col,
                        name: x.name.clone(),
                        args,
                        ty,
                        targs: x.targs.clone(),
                        inst: x.inst.clone(),
                        old: x.old.clone(),
                        opaque_c: x.opaque_c,
                        ens_c: x.ens_c,
                    }));
                }
                let mut name = x.name.clone();
                let mut new_inst: Option<Inst> = None;
                if x.name == SYMBOLIC_REPEAT {
                    let n = ty
                        .as_deref()
                        .map(GType::from_key)
                        .and_then(|ty| ty.fixed_parts().map(|(_, n)| n))
                        .ok_or_else(|| {
                            MonoError::Internal("specialization: unresolved repeat length".into())
                        })?;
                    name = format!("{}{}", ARRAY_REPEAT, n);
                } else if crate::ast::ValueMatch::matches(x) {
                    // The arms name the scrutinee's (lowered) enum, as in Stmt::Match
                    let mut arms = crate::ast::ValueMatch::arms(x);
                    let low = args
                        .first()
                        .and_then(|s| expr_ty_of(s).clone())
                        .map(|t| t.split('<').next().unwrap_or("").to_string());
                    for a in arms.iter_mut() {
                        let Some(en) = &a.enum_name else { continue };
                        let r = match &low {
                            Some(l) => Some(l.clone()),
                            None if self.g4.is_some() => self.rtypes.get(en).cloned(),
                            None => None,
                        };
                        if let Some(r) = r {
                            a.enum_name = Some(r);
                        }
                    }
                    name = crate::ast::ValueMatch::rename(x, &arms);
                } else if is_catalog(&x.name) {
                    // G6: the name stays; `args` = lowered concrete type arguments, `src_args` = concrete but not
                    // lowered (source-level spelling and the structural encoding of helper names)
                    if let Some(inst) = &x.inst {
                        self.pos = (x.line, x.col);
                        for a in &inst.args {
                            let m = self.meas(a);
                            self.check_shape(
                                m,
                                &format!("type argument of function {}", x.name),
                                a,
                            )?;
                        }
                        let src: Vec<GType> =
                            inst.args.iter().map(|a| substitute(a, &self.map)).collect();
                        let mut low: Vec<GType> = Vec::with_capacity(inst.args.len());
                        for a in &inst.args {
                            low.push(self.ty_g(a)?);
                        }
                        new_inst = Some(Inst {
                            decl: inst.decl.clone(),
                            args: low,
                            subst: Vec::new(),
                            src_args: Some(src),
                        });
                    }
                } else if let (Some((_, m)), Some(inst)) =
                    (crate::traits::stub_parts(&x.name), &x.inst)
                {
                    // SPEC 6z: static dispatch: the stub's Self is concrete here, so the call goes to its impl
                    let ty = inst
                        .args
                        .first()
                        .map(|a| substitute(a, &self.map))
                        .ok_or_else(|| {
                            MonoError::Internal("specialization: trait call without Self".into())
                        })?;
                    let target = format!("{}__{}", ty.name, m);
                    name = self.rfns.get(&target).cloned().unwrap_or(target);
                } else if let Some(inst) = &x.inst {
                    self.pos = (x.line, x.col);
                    name = self.request_fn_inst(&x.name, &inst.args)?;
                } else if let Some(r) = self.rfns.get(&x.name) {
                    name = r.clone(); // G4: a nongeneric user function -> its Rust stem
                }
                // A `[u8]` view list's `vec_new::<ref [u8]>()` keeps its element type argument for the code generators
                let targs = if crate::borrowed::key_call(x)
                    || crate::borrowed::view_list_targ(&x.targs).is_some()
                {
                    x.targs.clone()
                } else {
                    None
                };
                Expr::Call(Call {
                    line: x.line,
                    col: x.col,
                    name,
                    args,
                    ty,
                    targs,
                    inst: new_inst,
                    old: x.old.clone(),
                    opaque_c: x.opaque_c,
                    ens_c: x.ens_c,
                })
            }
            Expr::Index(x) => {
                let array = self.bx(&x.array)?;
                let index = self.bx(&x.index)?;
                Expr::Index(Index {
                    line: x.line,
                    col: x.col,
                    array,
                    index,
                    ty: self.ty_opt(&x.ty)?,
                })
            }
            Expr::Ctor(x) => {
                let arg = match &x.arg {
                    Some(a) => Some(self.bx(a)?),
                    None => None,
                };
                Expr::Ctor(Ctor {
                    line: x.line,
                    col: x.col,
                    name: x.name.clone(),
                    arg,
                    ty: self.ty_opt(&x.ty)?,
                    targs: None,
                    inst: None,
                })
            }
            Expr::Quant(x) => {
                let lo = self.bx(&x.lo)?;
                let hi = self.bx(&x.hi)?;
                let body = self.bx(&x.body)?;
                let mut triggers = Vec::with_capacity(x.triggers.len());
                for t in &x.triggers {
                    triggers.push(self.cp_e(t)?);
                }
                Expr::Quant(Quant {
                    line: x.line,
                    col: x.col,
                    kind: x.kind.clone(),
                    var: x.var.clone(),
                    lo,
                    hi,
                    body,
                    ty: self.ty_opt(&x.ty)?,
                    triggers,
                })
            }
            Expr::StructLit(x) => {
                let mut fields = Vec::with_capacity(x.fields.len());
                for f in &x.fields {
                    fields.push(FieldInit {
                        line: f.line,
                        col: f.col,
                        name: f.name.clone(),
                        value: self.cp_e(&f.value)?,
                    });
                }
                let ty = self.ty_opt(&x.ty)?;
                let mut name = x.name.clone();
                if let Some(inst) = &x.inst {
                    self.pos = (x.line, x.col);
                    name = self.request_type_inst(&x.name, &inst.args)?;
                } else if let Some(r) = self.rtypes.get(&x.name) {
                    name = r.clone(); // G4
                }
                Expr::StructLit(StructLit {
                    line: x.line,
                    col: x.col,
                    name,
                    fields,
                    ty,
                    targs: None,
                    inst: None,
                })
            }
            Expr::EnumCtor(x) => {
                let args = self.cp_es(&x.args)?;
                let ty = self.ty_opt(&x.ty)?;
                let mut enum_name = x.enum_name.clone();
                if let Some(inst) = &x.inst {
                    self.pos = (x.line, x.col);
                    enum_name = self.request_type_inst(&x.enum_name, &inst.args)?;
                } else if let Some(r) = self.rtypes.get(&x.enum_name) {
                    enum_name = r.clone(); // G4
                }
                Expr::EnumCtor(EnumCtor {
                    line: x.line,
                    col: x.col,
                    enum_name,
                    variant: x.variant.clone(),
                    args,
                    ty,
                    targs: None,
                    inst: None,
                })
            }
            Expr::FieldAccess(x) => {
                let base = self.bx(&x.base)?;
                Expr::FieldAccess(FieldAccess {
                    line: x.line,
                    col: x.col,
                    base,
                    field: x.field.clone(),
                    ty: self.ty_opt(&x.ty)?,
                })
            }
            Expr::IsVariant(x) => {
                let value = self.bx(&x.value)?;
                let ty = self.ty_opt(&x.ty)?;
                let mut enum_name = x.enum_name.clone();
                if let Some(et) = &x.enum_ty {
                    enum_name = self.ty_g(et)?.name;
                } else if let Some(r) = self.rtypes.get(&x.enum_name) {
                    enum_name = r.clone(); // G4
                }
                Expr::IsVariant(IsVariant {
                    line: x.line,
                    col: x.col,
                    value,
                    enum_name,
                    variant: x.variant.clone(),
                    ty,
                    enum_ty: None,
                })
            }
            Expr::VariantField(x) => {
                let value = self.bx(&x.value)?;
                let ty = self.ty_opt(&x.ty)?;
                let mut enum_name = x.enum_name.clone();
                if let Some(et) = &x.enum_ty {
                    enum_name = self.ty_g(et)?.name;
                } else if let Some(r) = self.rtypes.get(&x.enum_name) {
                    enum_name = r.clone(); // G4
                }
                Expr::VariantField(VariantField {
                    line: x.line,
                    col: x.col,
                    value,
                    enum_name,
                    variant: x.variant.clone(),
                    field: x.field.clone(),
                    ty,
                    enum_ty: None,
                })
            }
        })
    }

    fn cp_stmts(&mut self, ss: &[Stmt]) -> MR<Vec<Stmt>> {
        let mut out = Vec::with_capacity(ss.len());
        for s in ss {
            out.push(self.cp_s(s)?);
        }
        Ok(out)
    }

    // Rebuild statements with substituted types and new specialization identities.
    fn cp_s(&mut self, s: &Stmt) -> MR<Stmt> {
        Ok(match s {
            Stmt::Let(x) => {
                let ty = self.ty_key(&x.ty)?;
                let value = self.cp_e(&x.value)?;
                Stmt::Let(Let {
                    ghost: x.ghost,
                    borrowed: x.borrowed,
                    line: x.line,
                    col: x.col,
                    name: x.name.clone(),
                    mutable: x.mutable,
                    ty,
                    value,
                    refine: x.refine.clone(),
                })
            }
            Stmt::Assign(x) => Stmt::Assign(Assign {
                line: x.line,
                col: x.col,
                name: x.name.clone(),
                value: self.cp_e(&x.value)?,
                deref: x.deref,
            }),
            Stmt::IndexAssign(x) => {
                let index = self.cp_e(&x.index)?;
                let value = self.cp_e(&x.value)?;
                Stmt::IndexAssign(IndexAssign {
                    line: x.line,
                    col: x.col,
                    name: x.name.clone(),
                    index,
                    value,
                    elem_refine: x.elem_refine.clone(),
                    fields: x.fields.clone(),
                })
            }
            Stmt::If(x) => {
                let cond = self.cp_e(&x.cond)?;
                let then = self.cp_stmts(&x.then)?;
                let els = self.cp_stmts(&x.els)?;
                Stmt::If(If {
                    capacity_guard: x.capacity_guard,
                    line: x.line,
                    col: x.col,
                    cond,
                    then,
                    els,
                })
            }
            Stmt::While(x) => {
                let cond = self.cp_e(&x.cond)?;
                let invariants = self.cp_es(&x.invariants)?;
                let decreases = self.cp_e(&x.decreases)?;
                let body = self.cp_stmts(&x.body)?;
                Stmt::While(While {
                    line: x.line,
                    col: x.col,
                    cond,
                    invariants,
                    decreases,
                    body,
                    for_head: x.for_head.clone(),
                    label: x.label.clone(),
                    bare: x.bare,
                })
            }
            Stmt::ForMap(x) => Stmt::ForMap(ForMap {
                line: x.line,
                col: x.col,
                key: x.key.clone(),
                val: x.val.clone(),
                place: self.cp_e(&x.place)?,
                invariants: self.cp_es(&x.invariants)?,
                body: self.cp_stmts(&x.body)?,
            }),
            Stmt::Break(_) | Stmt::Continue(_) => s.clone(),
            Stmt::Return(x) => {
                let value = match &x.value {
                    Some(v) => Some(self.cp_e(v)?),
                    None => None,
                };
                Stmt::Return(Return {
                    line: x.line,
                    col: x.col,
                    value,
                })
            }
            Stmt::Assert(x) => Stmt::Assert(Assert {
                line: x.line,
                col: x.col,
                cond: self.cp_e(&x.cond)?,
                origin_code: x.origin_code.clone(),
                origin_what: x.origin_what.clone(),
                reveal: x.reveal.clone(),
                reveal_scope: x.reveal_scope,
            }),
            Stmt::ParFor(x) => {
                let mut p = x.clone();
                for scratch in &mut p.scratch {
                    scratch.ty = self.ty_key(&scratch.ty)?;
                }
                for e in p.exprs_mut() {
                    *e = self.cp_e(e)?;
                }
                Stmt::ParFor(p)
            }
            Stmt::Par(x) => Stmt::Par(Par {
                line: x.line,
                col: x.col,
                calls: x
                    .calls
                    .iter()
                    .map(|c| self.cp_e(c))
                    .collect::<Result<_, _>>()?,
            }),
            Stmt::ExprStmt(x) => Stmt::ExprStmt(ExprStmt {
                line: x.line,
                col: x.col,
                expr: self.cp_e(&x.expr)?,
            }),
            Stmt::FieldAssign(x) => Stmt::FieldAssign(FieldAssign {
                line: x.line,
                col: x.col,
                name: x.name.clone(),
                fields: x.fields.clone(),
                value: self.cp_e(&x.value)?,
                ref_store: x.ref_store,
            }),
            Stmt::Match(x) => {
                let scrutinee = self.cp_e(&x.scrutinee)?;
                let mut arms = Vec::with_capacity(x.arms.len());
                for a in &x.arms {
                    arms.push(MatchArm {
                        line: a.line,
                        col: a.col,
                        enum_name: a.enum_name.clone(),
                        ctor: a.ctor.clone(),
                        binders: a.binders.clone(),
                        body: self.cp_stmts(&a.body)?,
                        pats: a.pats.clone(),
                        pat_lets: a.pat_lets,
                    });
                }
                // the arms name the scrutinee's (lowered) enum
                if let Some(sty) = expr_ty_of(&scrutinee) {
                    let name = sty.split('<').next().unwrap_or("").to_string();
                    for a in arms.iter_mut() {
                        if a.enum_name.is_some() {
                            a.enum_name = Some(name.clone());
                        }
                    }
                } else if self.g4.is_some() {
                    // G4: no recorded scrutinee type: the arms name the Rust stem of a nongeneric enum
                    for a in arms.iter_mut() {
                        let r = a
                            .enum_name
                            .as_ref()
                            .and_then(|en| self.rtypes.get(en))
                            .cloned();
                        if let Some(r) = r {
                            a.enum_name = Some(r);
                        }
                    }
                }
                Stmt::Match(Match {
                    line: x.line,
                    col: x.col,
                    scrutinee,
                    arms,
                    form: x.form,
                    els: self.cp_stmts(&x.els)?,
                    borrow: x.borrow,
                    mutable_option: x.mutable_option,
                })
            }
        })
    }

    fn function(&mut self, f: &Function, name: &str, mapping: Mapping) -> MR<Function> {
        self.set_map(mapping);
        self.pos = (f.line, f.col);
        let mut params = Vec::with_capacity(f.params.len());
        for p in &f.params {
            // G5: the mode survives specialization
            params.push(Param {
                nominal_slice: p.nominal_slice,
                proof_read: p.proof_read,
                borrowed_keys: p.borrowed_keys,
                view_source: p.view_source,
                by_ref: p.by_ref,
                name: p.name.clone(),
                ty: self.ty_key(&p.ty)?,
                refine: p.refine.clone(),
                take: p.take,
                mode_pos: p.mode_pos,
            });
        }
        let ret = self.ty_key(&f.ret)?;
        let requires = self.cp_es(&f.requires)?;
        // G6: the ensures of a trusted rust fn are kept (checked by `--foreign-checks all`)
        let ensures = if f.foreign.is_some() {
            self.cp_es(&f.ensures)?
        } else {
            Vec::new()
        };
        let body = self.cp_stmts(&f.body)?;
        let small_bound = crate::small::declared_bound(f);
        Ok(Function {
            products: f.products.clone(),
            borrow_from: f.borrow_from.clone(),
            borrowed_result: f.borrowed_result,
            line: f.line,
            col: f.col,
            name: name.to_string(),
            params,
            ret,
            effects: f.effects.clone(),
            requires,
            ensures,
            body,
            ret_refine: f.ret_refine.clone(),
            tparams: Vec::new(),
            foreign: f.foreign.clone(),
            cost: f.cost.as_ref().map(|e| self.cp_e(e)).transpose()?,
            decreases: None, // G9: G9 programs are rejected before specialization
            small_bound,
            output: crate::napi::output_buffer(f),
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: f.lemma,
            ens_sym: f.ens_sym,
            trusted_key: f.trusted_key,
            attribute: f.attribute,
        })
    }

    fn fields(&mut self, fs: &[FieldDecl]) -> MR<Vec<FieldDecl>> {
        let mut out = Vec::with_capacity(fs.len());
        for fd in fs {
            out.push(FieldDecl {
                borrowed: fd.borrowed,
                line: fd.line,
                col: fd.col,
                name: fd.name.clone(),
                ty: self.ty_key(&fd.ty)?,
            });
        }
        Ok(out)
    }

    fn type_decl(&mut self, d: &TypeDecl, stem: &str, mapping: Mapping) -> MR<TypeDecl> {
        self.set_map(mapping);
        self.pos = (d.line(), d.col());
        Ok(match d {
            TypeDecl::Struct(s) => TypeDecl::Struct(StructDecl {
                sealed: s.sealed,
                drop_effects: s.drop_effects.clone(),
                line: s.line,
                col: s.col,
                name: stem.to_string(),
                fields: self.fields(&s.fields)?,
                tparams: Vec::new(),
                invariants: Vec::new(), // proof-only; the verifier runs on the checked program, not the concrete one
                invariant_lines: Vec::new(),
                host: s.host.clone(),
                ghost_fields: s.ghost_fields.clone(),
            }),
            TypeDecl::Enum(e) => {
                let mut variants = Vec::with_capacity(e.variants.len());
                for v in &e.variants {
                    variants.push(VariantDecl {
                        line: v.line,
                        col: v.col,
                        name: v.name.clone(),
                        fields: self.fields(&v.fields)?,
                    });
                }
                TypeDecl::Enum(EnumDecl {
                    borrowing: e.borrowing,
                    line: e.line,
                    col: e.col,
                    name: stem.to_string(),
                    variants,
                    tparams: Vec::new(),
                })
            }
        })
    }

    // ---------- driver ----------
    fn run(mut self) -> MR<SpecPlan> {
        let prog = self.prog;
        // A tuple's Rust spelling embeds the lowered component types, including generic specializations.
        if self.g4.is_some() {
            let mut tuples: Vec<_> = prog
                .types
                .iter()
                .filter_map(|d| crate::gtype::tuple_components(d.name()).map(|cs| (d.name(), cs)))
                .collect();
            // Each nested tuple key is shorter than its enclosing tuple key.
            tuples.sort_by_key(|(name, _)| name.len());
            for (name, keys) in tuples {
                let components = keys
                    .iter()
                    .map(|k| self.ty_g(&GType::from_key(k)))
                    .collect::<MR<Vec<_>>>()?;
                self.rtypes
                    .insert(name.to_string(), crate::gtype::tuple_name(&components));
            }
        }
        let mut plain_types: Vec<(usize, TypeDecl)> = Vec::new();
        for (i, d) in prog.types.iter().enumerate() {
            if !d.tparams().is_empty() || self.tindex.get(d.name()) != Some(&i) {
                continue;
            }
            let stem = self
                .rtypes
                .get(d.name())
                .cloned()
                .unwrap_or_else(|| d.name().to_string());
            let nd = self.type_decl(d, &stem, Mapping::new())?;
            plain_types.push((i, nd));
        }
        let mut roots: HashMap<String, Function> = HashMap::new();
        for (i, f) in prog.functions.iter().enumerate() {
            if f.tparams.is_empty() && self.findex.get(&f.name) == Some(&i) {
                let stem = self
                    .rfns
                    .get(&f.name)
                    .cloned()
                    .unwrap_or_else(|| f.name.clone());
                let nf = self.function(f, &stem, Mapping::new())?;
                roots.insert(f.name.clone(), nf);
            }
        }
        while let Some(item) = self.queue.pop_front() {
            match item {
                Item::Fn(i) => {
                    let (name, stem, args) = {
                        let s = &self.fns[i];
                        (s.name.clone(), s.stem.clone(), s.args.clone())
                    };
                    let fi = self.findex[&name];
                    let f = &prog.functions[fi];
                    let m = bind_args(&fn_owner(&f.name), f.tparams.len(), &args)
                        .map_err(|e| MonoError::Internal(e.to_string()))?;
                    let nf = self.function(f, &stem, m)?;
                    self.fns[i].func = Some(nf);
                }
                Item::Ty(i) => {
                    let (name, stem, args) = {
                        let s = &self.types[i];
                        (s.name.clone(), s.stem.clone(), s.args.clone())
                    };
                    let ti = self.tindex[&name];
                    let d = &prog.types[ti];
                    let m = bind_args(&decl_owner(d.name()), d.tparams().len(), &args)
                        .map_err(|e| MonoError::Internal(e.to_string()))?;
                    let nd = self.type_decl(d, &stem, m)?;
                    self.types[i].decl = Some(nd);
                }
            }
        }
        // ---- output order ----
        let mut by_fn: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, s) in self.fns.iter().enumerate() {
            by_fn.entry(s.name.clone()).or_default().push(i);
        }
        let mut fn_stems: Vec<String> = Vec::new();
        let mut functions: Vec<Function> = Vec::new();
        let mut root_names: Vec<String> = Vec::new();
        // G4: the attributes of the concrete declarations (a specialization inherits the generic declaration's visibility;
        // it is never a host entry)
        let mut fmarks: Vec<FnMark> = Vec::new();
        let mark_fn = |g: &G4, i: usize, private: bool| FnMark {
            is_pub: g.fn_meta[i].is_pub,
            host_entry: g.fn_meta[i].host_entry && !private,
            // A method shows as `crate::m::T::f` in messages, not as its lowered name `crate::m::T__f`
            disp: prog
                .methods
                .iter()
                .find(|m| m.func == prog.functions[i].name)
                .map_or_else(
                    || prog.functions[i].name.clone(),
                    |m| format!("{}::{}", m.owner, m.name),
                ),
        };
        for (i, f) in prog.functions.iter().enumerate() {
            if self.findex.get(&f.name) != Some(&i) {
                continue;
            }
            if f.tparams.is_empty() {
                if let Some(nf) = roots.remove(&f.name) {
                    functions.push(nf);
                    if let Some(g) = self.g4 {
                        fmarks.push(mark_fn(g, i, false));
                    }
                }
                root_names.push(f.name.clone());
            } else {
                let mut specs = by_fn.remove(&f.name).unwrap_or_default();
                specs.sort_by(|a, b| self.fns[*a].encs.cmp(&self.fns[*b].encs));
                for si in specs {
                    fn_stems.push(self.fns[si].stem.clone());
                    if let Some(nf) = self.fns[si].func.take() {
                        functions.push(nf);
                        if let Some(g) = self.g4 {
                            fmarks.push(mark_fn(g, i, true));
                        }
                    }
                }
            }
        }
        let mut keyed: Vec<((usize, Vec<String>), TypeDecl, bool)> = plain_types
            .into_iter()
            .map(|(i, d)| {
                (
                    (i, Vec::new()),
                    d,
                    self.g4.map_or(false, |g| g.ty_meta[i].is_pub),
                )
            })
            .collect();
        let mut order: Vec<usize> = (0..self.types.len()).collect();
        order.sort_by(|a, b| {
            let (x, y) = (&self.types[*a], &self.types[*b]);
            (self.tindex[&x.name], &x.encs).cmp(&(self.tindex[&y.name], &y.encs))
        });
        let mut type_stems: Vec<String> = Vec::new();
        for i in order {
            type_stems.push(self.types[i].stem.clone());
            let ti = self.tindex[&self.types[i].name];
            let key = (ti, self.types[i].encs.clone());
            if let Some(d) = self.types[i].decl.take() {
                keyed.push((key, d, self.g4.map_or(false, |g| g.ty_meta[ti].is_pub)));
            }
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        let explicit = self.g4.map(|_| {
            // stem -> identity: the nongeneric declarations and every application of a generic one
            let mut tdisp: HashMap<String, String> = HashMap::new();
            for (ident, stem) in &self.rtypes {
                tdisp.insert(stem.clone(), ident.clone());
            }
            for s in &self.types {
                tdisp.insert(s.stem.clone(), s.name.clone());
            }
            Explicit {
                fns: fmarks,
                type_pub: keyed.iter().map(|k| k.2).collect(),
                tdisp,
            }
        });
        // impl functions and owners by their Rust stems (identities in explicit mode); a method of a
        // generic impl gives one entry per specialization, owned by the application of its owner at the impl's type
        // arguments (the leading ones of the specialization); without that application it stays a free function
        // (owner "")
        let mut methods = Vec::new();
        for m in &prog.methods {
            let generic = self
                .findex
                .get(&m.func)
                .map_or(false, |i| !prog.functions[*i].tparams.is_empty());
            if !generic {
                let mut m = m.clone();
                if let Some(s) = self.rfns.get(&m.func) {
                    m.func = s.clone();
                }
                if let Some(s) = self.rtypes.get(&m.owner) {
                    m.owner = s.clone();
                }
                methods.push(m);
                continue;
            }
            for spec in self.fns.iter().filter(|s| s.name == m.func) {
                if spec.args.len() < m.impl_params {
                    continue;
                }
                let tstem = if m.impl_params == 0 {
                    self.rtypes
                        .get(&m.owner)
                        .cloned()
                        .unwrap_or_else(|| m.owner.clone())
                } else {
                    let targs = &spec.args[..m.impl_params];
                    // Without that application the entry keeps an empty owner, so messages still name
                    // the method `Name::f` (codegen disp_of, llvmgen fn_disp) while impl_shape prints a free function
                    match spec_type_stem(&self.gname(&m.owner), &self.safe_args(targs)) {
                        Ok(t) if self.ty_idx.contains_key(&t) => t,
                        _ => String::new(),
                    }
                };
                let mut mm = m.clone();
                mm.func = spec.stem.clone();
                mm.owner = tstem;
                methods.push(mm);
            }
        }
        let program = Program {
            closures: prog.closures.concrete(&self.rfns, &functions),
            functions,
            types: keyed.into_iter().map(|(_, d, _)| d).collect(),
            refined: prog.refined,
            // G9: the concrete program keeps the checker's G9 metadata (extended types are never generic); G4: in
            // explicit mode over the Rust stems
            g9: prog.g9.as_ref().map(|m| self.g9_meta(m)),
            explicit,
            uses_inout: prog.uses_inout,
            contract_vec_slice: prog.contract_vec_slice,
            // raw entry visibility of the manifest (applied by codegen)
            raw_entries: prog.raw_entries.clone(),
            // program package name (prefix of every global C symbol)
            pkg_name: prog.pkg_name.clone(),
            // module-level constants (evaluated at parse time)
            consts: prog.consts.clone(),
            aliases: prog.aliases.clone(),
            methods,
            impls: prog
                .impls
                .iter()
                .map(|(o, l, c, n)| {
                    (
                        self.rtypes.get(o).cloned().unwrap_or_else(|| o.clone()),
                        *l,
                        *c,
                        *n,
                    )
                })
                .collect(),
            traits: Default::default(),
        };
        let args = self
            .types
            .into_iter()
            .map(|spec| (spec.stem, spec.args))
            .chain(self.fns.into_iter().map(|spec| (spec.stem, spec.args)))
            .collect();
        Ok(SpecPlan {
            program,
            fn_stems,
            type_stems,
            roots: root_names,
            args,
        })
    }
}

fn expr_ty_of(e: &Expr) -> &Option<String> {
    match e {
        Expr::Spent(x) => &x.ty,
        Expr::IntLit(x) => &x.ty,
        Expr::BoolLit(x) => &x.ty,
        Expr::StrLit(x) => &x.ty,
        Expr::Var(x) => &x.ty,
        Expr::Unary(x) => &x.ty,
        Expr::Binary(x) => &x.ty,
        Expr::Call(x) => &x.ty,
        Expr::Index(x) => &x.ty,
        Expr::Ctor(x) => &x.ty,
        Expr::Quant(x) => &x.ty,
        Expr::StructLit(x) => &x.ty,
        Expr::EnumCtor(x) => &x.ty,
        Expr::FieldAccess(x) => &x.ty,
        Expr::IsVariant(x) => &x.ty,
        Expr::VariantField(x) => &x.ty,
        Expr::Move(x) => &x.ty,
        Expr::InoutArg(x) => &x.ty,
    }
}

/// The specialization plan of a checked program (does not mutate it). `MonoError::Limit` carries the
/// codegen/specialization_limit diagnostic when a limit of G3_SPEC 5.1 is exceeded.
pub fn specialize(prog: &Program) -> Result<SpecPlan, MonoError> {
    Mono::new(prog, None).run()
}

/// `specialize` for a program of explicit visibility mode (G4): `g4` names every function and type by its Rust stem and
/// supplies `pub` / host entries; the concrete program carries them in `Program.explicit`.
pub fn specialize_g4(prog: &Program, g4: Option<&G4>) -> Result<SpecPlan, MonoError> {
    Mono::new(prog, g4).run()
}
