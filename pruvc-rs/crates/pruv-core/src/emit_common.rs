//! Common Python-output functions (counterparts of codegen.py's rty, cty, conv, emit_public_types, show,
//! match_sorted_requires, rstr). The output must be byte-identical to Python's.

use crate::ast::*;
use crate::gtype::{is_g3_key, GType};
use crate::typeinfo::{is_user_type, TypeTable};

use std::collections::{HashMap, HashSet};

/// Last syntactic mention in this block, including declarations and nested bodies.
/// At a statement boundary, a name occurs in the suffix iff its last index is >= next.
pub(crate) struct UseFrame {
    pub(crate) declared: HashSet<String>,
    last: HashMap<String, usize>,
    next: usize,
    returns: bool,
    loop_body: bool,
}

impl UseFrame {
    pub(crate) fn new(stmts: &[Stmt], declared: HashSet<String>, loop_body: bool) -> Self {
        let mut last = HashMap::new();
        for (i, stmt) in stmts.iter().enumerate() {
            let mut names = HashSet::new();
            crate::refine::stmt_names(std::slice::from_ref(stmt), &mut names);
            last.extend(names.into_iter().map(|name| (name, i)));
        }
        Self {
            declared,
            last,
            next: 0,
            returns: false,
            loop_body,
        }
    }

    pub(crate) fn advance(&mut self, stmts: &[Stmt], next: usize) {
        self.next = next;
        self.returns = matches!(stmts.get(next), Some(Stmt::Return(_)));
    }

    fn used_later(&self, name: &str) -> bool {
        self.last.get(name).is_some_and(|&i| i >= self.next)
    }

    /// Stop at the nearest declaration. A loop may re-enter and use an outer name again.
    pub(crate) fn dead_after(frames: &[Self], name: &str) -> bool {
        for frame in frames.iter().rev() {
            if frame.used_later(name) {
                return false;
            }
            if frame.declared.contains(name) {
                return true;
            }
            if frame.loop_body {
                return false;
            }
        }
        false
    }

    /// A following return exits before any loop back edge.
    pub(crate) fn return_next(frames: &[Self], name: &str) -> bool {
        frames
            .last()
            .is_some_and(|f| f.returns && !f.used_later(name))
    }
}

/// Rust may move any single use. LLVM additionally distinguishes the result position
/// and a String buffer taken by string_to_str. Repeated names still alias other owners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReturnUse {
    Direct,
    StringView,
    Other,
    Repeated,
}

pub(crate) fn return_uses(e: &Expr) -> HashMap<&str, ReturnUse> {
    use ReturnUse::*;
    fn visit<'a>(e: &'a Expr, site: ReturnUse, uses: &mut HashMap<&'a str, ReturnUse>) {
        let name = match e {
            Expr::Var(v) => Some(v.name.as_str()),
            Expr::Move(m) => Some(m.name.as_str()),
            _ => None,
        };
        if let Some(n) = name {
            uses.entry(n).and_modify(|v| *v = Repeated).or_insert(site);
            return;
        }
        for (i, child) in e.children(ChildMode::All).enumerate() {
            let next = match e {
                _ if site != Direct => Other,
                Expr::Ctor(_) | Expr::StructLit(_) | Expr::EnumCtor(_) => Direct,
                Expr::Call(c) if i == 0 && matches!(child, Expr::Var(_)) => {
                    match (c.name.as_str(), c.args.len()) {
                        ("copy", 1) | ("truncate", 2) => Direct,
                        ("string_to_str", 1) => StringView,
                        _ => Other,
                    }
                }
                _ => Other,
            };
            visit(child, next, uses);
        }
    }
    let mut uses = HashMap::new();
    visit(e, Direct, &mut uses);
    uses
}

/// A directly declared u16 buffer in an internal function's signature.
pub(crate) fn has_u16_buffer_sig(f: &Function) -> bool {
    f.ret == "array_u16" || f.params.iter().any(|p| p.ty == "array_u16")
}

/// G3: a generic specialization function (stem `pruv_g3_f_...`); such functions are private Rust items.
/// The prefix `pruv_` is reserved, so no user function can carry it.
pub fn is_spec_fn(name: &str) -> bool {
    name.starts_with("pruv_g3_f_")
}

thread_local! {
    /// G4: Rust name of a nominal type -> its source-qualified identity, for the program being generated (Python keeps it
    /// as `src_name` on the specialized nodes). Empty outside explicit visibility mode.
    static TYPE_DISP: std::cell::RefCell<std::collections::HashMap<String, String>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// G4: registers the identities of the explicit-mode program about to be generated (an empty map clears them).
pub fn set_type_disp(m: std::collections::HashMap<String, String>) {
    TYPE_DISP.with(|t| *t.borrow_mut() = m);
}

/// G4 (Python `getattr(d, "disp", name)`): the registered source-qualified identity of a nominal type, or the name itself
/// outside explicit visibility mode (unlike `src_name`, a G3 stem is NOT unwrapped here).
pub fn type_disp(name: &str) -> String {
    TYPE_DISP
        .with(|t| t.borrow().get(name).cloned())
        .unwrap_or_else(|| name.to_string())
}

/// G3: the declaration name a generated type stem (`pruv_g3_t_<len>_<name>_...`) was made from; any other name as is.
/// G4: in explicit mode the identity the type was declared with (`crate::m::Name`).
/// Used where Python keeps `src_name` (panic messages of requires).
pub fn src_name(name: &str) -> String {
    if let Some(d) = TYPE_DISP.with(|t| t.borrow().get(name).cloned()) {
        return d;
    }
    if let Some(rest) = name.strip_prefix("pruv_g3_t_") {
        if let Some(us) = rest.find('_') {
            if let Ok(n) = rest[..us].parse::<usize>() {
                let start = us + 1;
                if let Some(s) = rest.get(start..start + n) {
                    return s.to_string();
                }
            }
        }
    }
    name.to_string()
}

/// The type name of a key: the text before the argument list (`option` for `option<bool>`).
pub fn key_name(t: &str) -> &str {
    t.split('<').next().unwrap_or(t)
}

/// A user struct/enum name; a structured key (`option<bool>`) is not one.
pub fn is_user_key(t: &str) -> bool {
    !is_g3_key(t) && !crate::intwidth::is_narrow(t) && is_user_type(t)
}

pub(crate) const SMALL_INT_HOST_MESSAGE: &str = "unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads are not available yet";
pub(crate) const SMALL_INT_HOST_ERROR: &str = "small_int_unsupported: unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads are not available yet";

/// A narrow integer or fixed-length array, directly in the signature or inside a nominal type.
pub(crate) fn has_narrow_scalar_sig(f: &Function, tt: &TypeTable) -> bool {
    has_int_sig(f, tt, false)
}

/// Scalar widths, struct integer fields and read/result u16 buffers have an LLVM host layout.
pub(crate) fn has_llvm_unsupported_int_sig(f: &Function, tt: &TypeTable) -> bool {
    fn unsupported(
        ty: &str,
        tt: &TypeTable,
        seen: &mut std::collections::HashSet<String>,
        ret: bool,
    ) -> bool {
        if crate::llvmgen::sealed_record(
            tt,
            ty.strip_prefix("option<")
                .and_then(|s| s.strip_suffix('>'))
                .unwrap_or(ty),
        )
        .is_some()
            || crate::llvmgen::host_tuple(tt, ty).is_some()
            || crate::llvmgen::host_vec_struct(tt, ty).is_some()
            || crate::llvmgen::host_enum(tt, ty).is_some()
            || crate::llvmgen::host_record_result(tt, ty).is_some()
        {
            return false;
        }
        // R-6f-23: so is an `Option<Vec<w>>` result (tagged descriptor of the scalar Vec)
        if crate::llvmgen::host_vec_enum(tt, ty).is_some() || crate::llvmgen::wide_option(ty) || crate::gtype::key_is_scalar_vec(ty) || crate::llvmgen::host_opt_vec_ret(ty) || ret && crate::llvmgen::option_record_vec_element(ty).is_some()
            // A `Result<Vec<R|E>, F>` result (tagged descriptor and error word)
            || ret && crate::llvmgen::result_vec_ok_elem(tt, ty).is_some()
            // A native `PruvOption<R>` record result carries narrow fields in their own slots (an
            // `Option<E>` enum payload keeps the scan: the u32 refusal)
            || ret && crate::llvmgen::native_option_result(tt, ty)
                && ty.strip_prefix("option<").and_then(|r| r.strip_suffix('>')).is_some_and(|p| matches!(tt.decl(p), Some(TypeDecl::Struct(_))))
        {
            return false;
        }
        if let Some(width) = crate::intwidth::of(ty) {
            return width.is_char();
        }
        if let Some(TypeDecl::Struct(s)) = tt.decl(ty) {
            return seen.insert(ty.into())
                && s.fields
                    .iter()
                    .any(|field| unsupported(&field.ty, tt, seen, false));
        }
        // R-6e-33a: direct u32 uses the low 32 bits of a word. u64 and usize use all 64 bits.
        // (any other payload keeps the old whole-type narrow scan: a `u8` inside a tuple payload stays out)
        if let Some(TypeDecl::Enum(e)) = tt.decl(ty) {
            return e.variants.iter().flat_map(|v| &v.fields).any(|field| {
                !matches!(field.ty.as_str(), "u32" | "u64" | "usize")
                    && has_narrow(tt, &field.ty, &mut Default::default(), true)
            });
        }
        // R-6p-9: the word codec sign/zero extends integer fields on output and
        // truncates on input. Only plain value records have this new sum form.
        if (ty.starts_with("option<")
            || ret && ty.starts_with("result<") && crate::llvmgen::g_error(ty) == "i64")
            && matches!(tt.decl(crate::llvmgen::g_arg(ty)), Some(TypeDecl::Struct(s))
                if !s.sealed && s.host.is_none() && !crate::gtype::is_tuple_name(&s.name)
                    && s.fields.iter().all(|f| !f.borrowed && (f.ty == "bool"
                        || crate::intwidth::of(&f.ty).is_some_and(|w| !w.is_char()))))
        {
            return false;
        }
        // The word codec preserves all 64 success bits and the enum tag.
        if ty.starts_with("result<u64,")
            && crate::llvmgen::fieldless_enum(tt, crate::llvmgen::g_error(ty))
        {
            return false;
        }
        // Preserve the earlier full-word exceptions for enums and mixed records.
        let payload = ty.strip_prefix("option<").and_then(|r| r.strip_suffix('>'));
        if payload.is_some_and(|p| crate::llvmgen::value_enum(tt, p).is_some()) {
            return false;
        }
        if let Some(TypeDecl::Struct(s)) = payload.and_then(|p| tt.decl(p)) {
            // The word serializer handles a full-width optional integer
            // and zero-extends unsigned scalar fields of flat text records.
            if ret
                && !tt.raw_c
                && !s.sealed
                && s.host.is_none()
                && !crate::gtype::is_tuple_name(&s.name)
                && !s.fields.iter().any(|f| f.borrowed)
            {
                if s.fields.iter().all(|f| {
                    matches!(
                        f.ty.as_str(),
                        "i64" | "bool" | "u64" | "usize" | "option<u64>" | "option<usize>"
                    )
                }) {
                    return false;
                }
                if s.fields.iter().any(|f| f.ty == "string")
                    && s.fields.iter().all(|f| {
                        matches!(
                            f.ty.as_str(),
                            "string" | "bool" | "i64" | "usize" | "u64" | "u16"
                        )
                    })
                {
                    return false;
                }
            }
            return s.fields.iter().any(|field| {
                !matches!(field.ty.as_str(), "u64" | "usize")
                    && has_narrow(tt, &field.ty, &mut Default::default(), true)
            });
        }
        has_narrow(tt, ty, &mut Default::default(), true)
    }
    let mut seen = Default::default();
    // The borrowed entry returns a slot pointer. Still check every argument.
    (crate::borrowed::record_result(f).is_none()
        && f.ret != "array_u16"
        && crate::llvmgen::enum_error_record(tt, &f.ret).is_none()
        && unsupported(&f.ret, tt, &mut seen, true))
        || f.params.iter().any(|p| {
            if p.ty == "array_u16" {
                p.take || p.mode_pos.is_some()
            } else if crate::llvmgen::host_opt_u16(f, p)
                || crate::llvmgen::owning_record_option(tt, &p.ty)
                || crate::llvmgen::host_record_param(tt, p).is_some()
            {
                false // A read Option<[u16]> param has a (flag, ptr, len) host layout
            } else if crate::llvmgen::host_state(tt, p).is_some_and(crate::llvmgen::nested_state) {
                // The native state mirror uses the actual field width, including inside Option<Record>.
                false
            } else {
                unsupported(&p.ty, tt, &mut seen, false)
            }
        })
}

pub(crate) fn has_int_sig(f: &Function, tt: &TypeTable, include_u16_buffers: bool) -> bool {
    let mut seen = std::collections::HashSet::new();
    std::iter::once(&f.ret)
        .chain(f.params.iter().map(|p| &p.ty))
        .any(|ty| has_narrow(tt, ty, &mut seen, include_u16_buffers))
}

fn has_narrow(
    tt: &TypeTable,
    ty: &str,
    seen: &mut std::collections::HashSet<String>,
    include_u16_buffers: bool,
) -> bool {
    ty.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.' || c == ':'))
        .filter(|n| !n.is_empty())
        .any(|n| {
            crate::intwidth::is_narrow(n)
                || (include_u16_buffers && n == "array_u16")
                || n.starts_with(&crate::gtype::FIXED_PREFIX[1..]) // `[T; N]` stays off the host boundary too
                || (seen.insert(n.to_string())
                    && tt.decl(n).is_some_and(|d| d.all_fields().iter().any(|x| has_narrow(tt, &x.ty, seen, include_u16_buffers))))
        })
}

fn structured_builtin(g: &GType) -> bool {
    g.owner.is_none() && !g.args.is_empty() && (g.name == "option" || g.name == "result")
}

/// Rust spelling of a view wrapper, with the optional result lifetime on its payload.
pub(crate) fn view_wrapper_rty(g: &GType, base: &GType, lifetime: &str) -> String {
    let view = rty_g(base, true);
    let payload = format!("&{lifetime}{}", &view[1..]);
    if g.name == "option" {
        format!("Option<{payload}>")
    } else {
        format!("Result<{payload}, i64>")
    }
}

/// Rust type spelling of a structured Option or Result.
pub fn rty_g(g: &GType, param: bool) -> String {
    if let Some(base) = g.view_base() {
        return rty_g(base, true);
    }
    if let Some(base) = g.view_payload() {
        return view_wrapper_rty(g, base, "");
    }
    if let Some((elem, n)) = g.fixed_parts() {
        // A fixed-length array is a Rust array by value
        let elem = if *elem == GType::str() {
            "&'static str".into()
        } else {
            rty_g(elem, false)
        };
        return format!("[{}; {}]", elem, n);
    }
    if g.name == "array" && g.args.len() == 1 {
        let elem = rty_g(&g.args[0], false);
        return if param {
            format!("&[{elem}]")
        } else {
            format!("::std::vec::Vec<{elem}>")
        };
    }
    if structured_builtin(g) {
        let x = rty_g(&g.args[0], false);
        if g.name == "option" {
            let option = format!("::std::option::Option<{}>", x);
            return if param && g.owns_string() {
                format!("&{}", option)
            } else {
                option
            };
        }
        let e = result_error_rty(g);
        let result = format!("::std::result::Result<{}, {}>", x, e);
        return if param && g.owns_string() {
            format!("&{}", result)
        } else {
            result
        };
    }
    // G6: owned collections; a borrowed parameter is a reference
    if g.owner.is_none() {
        let r = match (g.name.as_str(), g.args.len()) {
            ("vecdeque", 1) => Some(format!("::std::collections::VecDeque<{}>", rty_g(&g.args[0], false))),
            ("vec", 1) => Some(format!("::std::vec::Vec<{}>", rty_g(&g.args[0], false))),
            ("hashset", 1) => Some(format!("::std::collections::HashSet<{}>", rty_g(&g.args[0], false))),
            ("hashmap", 3) if g.is_fx_map() => Some(format!(
                "::std::collections::HashMap<{}, {}, ::std::hash::BuildHasherDefault<pruv_FxHasher>>",
                rty_g(&g.args[0], false), rty_g(&g.args[1], false)
            )),
            ("hashmap", 2) => Some(format!(
                "::std::collections::HashMap<{}, {}>",
                rty_g(&g.args[0], false),
                rty_g(&g.args[1], false)
            )),
            _ => None,
        };
        if let Some(r) = r {
            return if param { format!("&{}", r) } else { r };
        }
    }
    rty_name(&g.name, param)
}

pub(crate) fn result_error_rty(g: &GType) -> String {
    if g.has_string_error() {
        "::std::string::String".to_string()
    } else {
        g.result_error()
            .map_or_else(|| "i64".to_string(), |e| rty_g(e, false))
    }
}

/// Rust type spelling for execution. It covers all 6 built-ins and user types, so there is no failure path.
pub fn rty(t: &str, param: bool) -> String {
    if is_g3_key(t) {
        if let Ok(g) = GType::try_from_key(t) {
            return rty_g(&g, param);
        }
    }
    rty_name(t, param)
}

fn rty_name(t: &str, param: bool) -> String {
    if let Some(comps) = crate::gtype::tuple_components(t) {
        // A native Rust tuple; a component is stored by value, so it uses the non-parameter spelling
        let cs: Vec<String> = comps.iter().map(|k| rty(k, false)).collect();
        return format!("({})", cs.join(", "));
    }
    match t {
        _ if crate::intwidth::of(t).is_some() => t.to_string(),
        "bool" => "bool".to_string(),
        "unit" => "()".to_string(),
        "option" => "::std::option::Option<i64>".to_string(),
        "result" => "::std::result::Result<i64, i64>".to_string(),
        "array" => {
            if param {
                "&[i64]".to_string()
            } else {
                "::std::vec::Vec<i64>".to_string()
            }
        }
        "array_u8" | "array_u16" => {
            let elem = crate::typeinfo::array_elem_name(t).unwrap();
            if param {
                format!("&[{elem}]")
            } else {
                format!("::std::vec::Vec<{elem}>")
            }
        }
        // G2: stated explicitly instead of relying on the fallback
        "array_bool" => {
            if param {
                "&[bool]".to_string()
            } else {
                "::std::vec::Vec<bool>".to_string()
            }
        }
        // G2: str is &str as a parameter, String as a local or return value
        "str" => {
            if param {
                "&str".to_string()
            } else {
                "::std::string::String".to_string()
            }
        }
        // G10: File is owned; a borrowed parameter is a reference
        "file" => {
            if param {
                "&pruv_File".to_string()
            } else {
                "pruv_File".to_string()
            }
        }
        // G10 proc: Process and ProcessArgs are owned; a borrowed parameter is a reference
        "process" => {
            if param {
                "&pruv_Process".to_string()
            } else {
                "pruv_Process".to_string()
            }
        }
        "process_args" => {
            if param {
                "&pruv_ProcessArgs".to_string()
            } else {
                "pruv_ProcessArgs".to_string()
            }
        }
        // G10 net: Socket and Listener are owned; a borrowed parameter is a reference
        "socket" => {
            if param {
                "&pruv_Socket".to_string()
            } else {
                "pruv_Socket".to_string()
            }
        }
        "loop" => {
            if param {
                "&pruv_Loop".to_string()
            } else {
                "pruv_Loop".to_string()
            }
        }
        "listener" => {
            if param {
                "&pruv_Listener".to_string()
            } else {
                "pruv_Listener".to_string()
            }
        }
        // G6: String is owned; a borrowed parameter is a reference
        "boxed_str" => {
            if param {
                "&::std::boxed::Box<str>".into()
            } else {
                "::std::boxed::Box<str>".into()
            }
        }
        "string" => {
            if param {
                "&::std::string::String".to_string()
            } else {
                "::std::string::String".to_string()
            }
        }
        other => other.to_string(),
    }
}

/// A Type printed with Python's `%r`.
fn type_repr(t: &str) -> String {
    format!("Type(name='{}')", t)
}

/// Contract mirror of a structured Option or Result.
pub fn try_cty_g(g: &GType) -> Result<String, String> {
    if let Some((e, n)) = g.fixed_parts() {
        // A `[T; N]` struct field mirrors to `[i128; N]` (`[bool; N]`)
        if *e == GType::str() {
            return Ok(rty_g(g, false));
        }
        return Ok(format!("[{}; {}]", try_cty_g(e)?, n));
    }
    if let Some(base) = g.view_base() {
        return Ok(rty_g(base, true));
    }
    if g.has_buffer_value() {
        // R-6e-31: an owned array / Vec payload is read in a contract through a shared borrow
        // (`as_deref()` / `as_ref()` of the runtime `Option<Vec<T>>`), never copied
        return Ok(format!(
            "::std::option::Option<{}>",
            rty_g(&g.args[0], true)
        ));
    }
    if structured_builtin(g) {
        // The Ok payload of Result<(), E> mirrors to ()
        let x = if g.name == "result" && g.args[0].name == "unit" && g.args[0].owner.is_none() {
            "()".to_string()
        } else {
            try_cty_g(&g.args[0])?
        };
        if g.name == "option" {
            return Ok(format!("::std::option::Option<{}>", x));
        }
        let e = g
            .result_error()
            .map(try_cty_g)
            .transpose()?
            .unwrap_or_else(|| "i128".to_string());
        return Ok(format!("::std::result::Result<{}, {}>", x, e));
    }
    try_cty_name(&g.name)
}

/// Contract (i128) mirror type. Err for unit and array.
pub fn try_cty(t: &str) -> Result<String, String> {
    if is_g3_key(t) {
        if let Ok(g) = GType::try_from_key(t) {
            return try_cty_g(&g);
        }
    }
    try_cty_name(t)
}

fn try_cty_name(t: &str) -> Result<String, String> {
    if let Some(comps) = crate::gtype::tuple_components(t) {
        let cs: Result<Vec<String>, String> = comps.iter().map(|k| try_cty(k)).collect();
        return Ok(format!("({})", cs?.join(", ")));
    }
    match t {
        _ if crate::intwidth::of(t).is_some() => Ok("i128".to_string()),
        "bool" => Ok("bool".to_string()),
        // an f64 mirrors as itself (IEEE in the program and in the contract alike)
        "f64" => Ok("f64".to_string()),
        "option" => Ok("::std::option::Option<i128>".to_string()),
        "result" => Ok("::std::result::Result<i128, i128>".to_string()),
        "boxed_str" => Ok("::std::boxed::Box<str>".into()),
        "string" => Ok("::std::string::String".to_string()),
        _ if is_user_type(t) => Ok(format!("pruv_contract__{}", t)),
        _ => Err(format!(
            "codegen: type {} has no contract representation",
            type_repr(t)
        )),
    }
}

/// Normal path only (panics for a type with no contract representation; use try_cty to receive the failure).
pub fn cty(t: &str) -> String {
    try_cty(t).unwrap()
}

/// Contract conversion of a structured type (G3): recursive, the payload first.
pub fn try_conv_g(g: &GType, x: &str) -> Result<String, String> {
    if let Some((e, _)) = g.fixed_parts() {
        let inner = try_conv_g(e, "pruv_e")?;
        return Ok(if inner == "pruv_e" {
            x.to_string()
        } else {
            format!("{}.map(|pruv_e| {})", x, inner)
        });
    }
    if g.view_base().is_some() {
        return Ok(x.to_string());
    }
    if g.has_buffer_value() {
        let borrow = if g.args[0].is_array() {
            "as_deref"
        } else {
            "as_ref"
        };
        return Ok(format!("{}.{}()", x, borrow));
    }
    if structured_builtin(g) {
        let inner = if g.name == "result" && g.args[0].name == "unit" && g.args[0].owner.is_none() {
            "v".to_string()
        } else {
            try_conv_g(&g.args[0], "v")?
        };
        let value = if g.owns_string() {
            format!("{}.clone()", x)
        } else {
            x.to_string()
        };
        let mapped = if inner == "v" {
            value
        } else {
            format!("{}.map(|v| {})", value, inner)
        };
        if g.name == "option" {
            return Ok(mapped);
        }
        let err = match g.result_error() {
            Some(e) => try_conv_g(e, "v")?,
            None => "v as i128".to_string(),
        };
        if err == "v" {
            return Ok(mapped);
        }
        return Ok(format!("{}.map_err(|v| {})", mapped, err));
    }
    try_conv_name(&g.name, x)
}

/// Rust expression converting the runtime value `x` (of type t) to a contract value. Err for unit and array.
pub fn try_conv(t: &str, x: &str) -> Result<String, String> {
    if is_g3_key(t) {
        if let Ok(g) = GType::try_from_key(t) {
            return try_conv_g(&g, x);
        }
    }
    try_conv_name(t, x)
}

fn try_conv_name(t: &str, x: &str) -> Result<String, String> {
    match t {
        _ if crate::intwidth::of(t).is_some() => Ok(format!("({} as i128)", x)),
        "bool" | "f64" => Ok(x.to_string()),
        "option" => Ok(format!("{}.map(|v| v as i128)", x)),
        "result" => Ok(format!("{}.map(|v| v as i128).map_err(|v| v as i128)", x)),
        "string" | "boxed_str" => Ok(x.to_string()),
        _ if is_user_type(t) => Ok(format!("pruv_to_c__{}({})", t, x)),
        _ => Err(format!(
            "codegen: type {} has no contract representation",
            type_repr(t)
        )),
    }
}

/// Normal path only (panics on failure; use try_conv to receive the failure).
pub fn conv(t: &str, x: &str) -> String {
    try_conv(t, x).unwrap()
}

/// G9 (Python `condensed_type_order`): indices into `tt.decls` in dependency-first order over the SCC condensation of
/// the field-dependency graph. Iterative Tarjan: roots in declaration order, successors in field order (first
/// occurrence), a component is emitted when its root finishes, the members of one component in declaration order.
pub fn condensed_type_order(tt: &TypeTable) -> Vec<usize> {
    let count = tt.decls.len();
    let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (i, d) in tt.decls.iter().enumerate() {
        index.insert(d.name(), i);
    }
    let mut adj: Vec<Vec<usize>> = Vec::with_capacity(count);
    for d in &tt.decls {
        let mut out: Vec<usize> = Vec::new();
        for f in d.all_fields() {
            for m in crate::gtype::dependencies(&GType::from_key(&f.ty)) {
                if let Some(&j) = index.get(m.as_str()) {
                    if !out.contains(&j) {
                        out.push(j);
                    }
                }
            }
        }
        adj.push(out);
    }
    let mut num: Vec<i64> = vec![-1; count];
    let mut low: Vec<i64> = vec![0; count];
    let mut onstack: Vec<bool> = vec![false; count];
    let mut stack: Vec<usize> = Vec::new();
    let mut comps: Vec<Vec<usize>> = Vec::new();
    let mut counter: i64 = 0;
    for root in 0..count {
        if num[root] != -1 {
            continue;
        }
        num[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root);
        onstack[root] = true;
        let mut work: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some((v, pos)) = work.pop() {
            if pos < adj[v].len() {
                work.push((v, pos + 1));
                let w = adj[v][pos];
                if num[w] == -1 {
                    num[w] = counter;
                    low[w] = counter;
                    counter += 1;
                    stack.push(w);
                    onstack[w] = true;
                    work.push((w, 0));
                } else if onstack[w] {
                    low[v] = low[v].min(num[w]);
                }
            } else {
                if low[v] == num[v] {
                    let mut comp: Vec<usize> = Vec::new();
                    loop {
                        let w = stack.pop().unwrap();
                        onstack[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comps.push(comp);
                }
                if let Some(&(parent, _)) = work.last() {
                    low[parent] = low[parent].min(low[v]);
                }
            }
        }
    }
    let mut out: Vec<usize> = Vec::with_capacity(count);
    for mut comp in comps {
        comp.sort();
        out.extend(comp);
    }
    out
}

/// G9 (Python `make_type_table`): the type table of a program; a G9 program gets the condensed dependency order.
pub fn make_type_table(prog: &Program) -> TypeTable {
    let mut tt = TypeTable::new(&prog.types);
    tt.raw_c = prog.raw_entries.as_deref() == Some("c");
    if prog.g9.is_some() {
        tt.order = condensed_type_order(&tt);
    }
    tt
}

/// The LLVM module and its Rust bindings must agree on layouts, host entries and
/// the ordered nested shim paths. Transfer the analysis with the generated module.
pub(crate) struct HostAnalysis {
    pub tt: TypeTable,
    pub verified: bool,
    pub hosts: Vec<bool>,
    pub entries: HashSet<String>,
    pub host_views: HashSet<(String, String)>,
    pub host_nested: HashMap<(String, String), Vec<crate::llvmgen::HvNested>>,
}

impl HostAnalysis {
    pub(crate) fn new(prog: &Program, verified: bool, checked_table: Option<TypeTable>) -> Self {
        // Standalone bindings can reuse the layout table from their stricter signature check.
        let tt = checked_table.unwrap_or_else(|| crate::llvmgen::new_tt(prog));
        let hosts: Vec<_> = prog
            .explicit
            .iter()
            .flat_map(|x| &x.fns)
            .map(|m| m.host_entry)
            .collect();
        let entries = prog
            .functions
            .iter()
            .zip(&hosts)
            .filter(|(_, host)| verified && **host)
            .map(|(f, _)| f.name.clone())
            .collect();
        let host_views = crate::llvmgen::host_view_params(prog, &tt, verified);
        let host_nested = if host_views.is_empty() {
            HashMap::new()
        } else {
            crate::llvmgen::host_view_nested(prog, &tt, &host_views)
        };
        Self {
            tt,
            verified,
            hosts,
            entries,
            host_views,
            host_nested,
        }
    }
}

/// names of the declarations that hold an `f64` in a field or payload, directly or through
/// another declaration (a generic parameter is not counted: its derive bound drops `Eq` for an f64 argument).
pub fn f64_types<'a>(
    types: impl IntoIterator<Item = &'a TypeDecl>,
) -> std::collections::HashSet<&'a str> {
    let types: Vec<&TypeDecl> = types.into_iter().collect();
    let mut set: std::collections::HashSet<&str> = std::collections::HashSet::new();
    loop {
        let before = set.len();
        for d in types.iter().copied() {
            if !set.contains(d.name())
                && d.all_fields().iter().any(|f| {
                    let g = GType::from_key(&f.ty);
                    g.mentions_f64()
                        || crate::gtype::dependencies(&g)
                            .iter()
                            .any(|n| set.contains(n.as_str()))
                })
            {
                set.insert(d.name());
            }
        }
        if set.len() == before {
            return set;
        }
    }
}

/// Records whose LLVM fields have the same layout as repr(C), holding an `f64` (R-6z1-13c: also in a
/// nested flat record field).
pub(crate) fn f64_map_record(d: &TypeDecl, types: &[TypeDecl]) -> bool {
    fn has_f64(d: &TypeDecl, types: &[TypeDecl], depth: usize) -> bool {
        depth < 16
            && d.all_fields().iter().any(|f| {
                f.ty == "f64"
                    || types
                        .iter()
                        .find(|t| t.name() == f.ty)
                        .is_some_and(|t| has_f64(t, types, depth + 1))
            })
    }
    flat_abi_record(d, types) && has_f64(d, types, 0)
}

/// A record of `f64` / `i64` / `bool` fields, or (R-6z1-7d) fields that are such records themselves
/// (nested by value, no cycle): its LLVM layout is the C layout of the matching nested repr(C) structs.
pub(crate) fn flat_abi_record(d: &TypeDecl, types: &[TypeDecl]) -> bool {
    flat_record_within(d, types, 16)
}

pub(crate) fn flat_record_within(d: &TypeDecl, types: &[TypeDecl], remaining: usize) -> bool {
    remaining > 0
        && matches!(d, TypeDecl::Struct(s) if s.host.is_none() && !s.fields.is_empty()
        && !crate::gtype::is_tuple_name(&s.name)
        && s.fields.iter().all(|f| !f.borrowed && (matches!(f.ty.as_str(), "f64" | "i64" | "bool")
            || types.iter().find(|t| t.name() == f.ty).is_some_and(|t| flat_record_within(t, types, remaining - 1)))))
}

/// the nested flat records a flat record holds (transitively, dependencies first), the record itself last
pub(crate) fn flat_record_closure<'a>(
    d: &'a TypeDecl,
    types: &'a [TypeDecl],
    out: &mut Vec<&'a str>,
) {
    if out.contains(&d.name()) {
        return;
    }
    for f in d.all_fields() {
        if let Some(t) = types.iter().find(|t| t.name() == f.ty) {
            flat_record_closure(t, types, out);
        }
    }
    out.push(d.name());
}

pub(crate) fn f64_map_records(prog: &Program) -> std::collections::HashSet<&str> {
    prog.types
        .iter()
        .filter(|d| f64_map_record(d, &prog.types))
        .map(TypeDecl::name)
        .collect()
}

/// A `pub struct`/`pub enum` per user type, dependencies first (TypeTable.order).
pub fn emit_public_types(prog: &Program) -> String {
    emit_public_types_with(prog, &make_type_table(prog))
}

/// `emit_public_types` over a given table (Python `emit_public_types(prog, order)`): G9: an extended type derives Clone,
/// never Copy; a boxed field (recursive edge) is `::std::boxed::Box<Child>`.
pub fn emit_public_types_with(prog: &Program, tt: &TypeTable) -> String {
    emit_record_types(prog, tt, &Default::default(), false)
}

pub(crate) fn emit_record_types(
    prog: &Program,
    tt: &TypeTable,
    float_records: &std::collections::HashSet<&str>,
    llvm_bindings: bool,
) -> String {
    let (ext, boxed): (
        std::collections::HashSet<&str>,
        std::collections::HashSet<&str>,
    ) = match &prog.g9 {
        Some(m) => (
            m.extended.iter().map(|s| s.as_str()).collect(),
            m.boxed.iter().map(|s| s.as_str()).collect(),
        ),
        None => (Default::default(), Default::default()),
    };
    let fty = |ty: &str, label: &str| -> String {
        let r = rty(ty, false);
        if boxed.contains(label) {
            format!("::std::boxed::Box<{}>", r)
        } else {
            r
        }
    };
    // G4: in explicit mode only a source-`pub` type is a `pub` Rust item
    let explicit = prog.explicit.as_ref();
    let pubs: std::collections::HashMap<&str, bool> = match explicit {
        Some(x) => prog
            .types
            .iter()
            .zip(x.type_pub.iter())
            .map(|(d, p)| (d.name(), *p))
            .collect(),
        None => Default::default(),
    };
    let fp = f64_types(&prog.types);
    let mut out: Vec<String> = Vec::new();
    for d in tt.ordered() {
        if crate::gtype::is_tuple_name(d.name()) {
            continue; // A tuple is a native Rust tuple, no declaration
        }
        let pv = if explicit.is_none() || pubs.get(d.name()).copied().unwrap_or(true) {
            "pub "
        } else {
            ""
        };
        if let TypeDecl::Struct(StructDecl {
            host: Some(path), ..
        }) = d
        {
            // R-6d-4: the host crate owns the record type (fields, Clone, PartialEq, Debug)
            out.push("#[allow(unused_imports)]".to_string());
            out.push(format!("{}use {} as {};", pv, path, d.name()));
            out.push(String::new());
            continue;
        }
        out.push(format!(
            "#[allow(dead_code, non_camel_case_types, non_snake_case{})]",
            if explicit.is_some() {
                ", private_interfaces"
            } else {
                ""
            }
        ));
        let sealed = matches!(d, TypeDecl::Struct(s) if s.sealed);
        if llvm_bindings && tt.byte_enums.contains(d.name()) {
            out.push("#[repr(u8)]".into());
        } else if llvm_bindings
            && matches!(d, TypeDecl::Enum(_))
            && float_records.contains(d.name())
        {
            out.push("#[repr(C, u8)]".into());
        } else if !sealed && float_records.contains(d.name()) {
            out.push("#[repr(C)]".into());
        }
        if prog.contains_resource(d.name()) {
            // R-6d-12: the host type need not implement any derive traits.
        } else if sealed || ext.contains(d.name()) {
            out.push("#[derive(Clone, Debug)]".to_string());
        } else if fp.contains(d.name()) {
            // an f64 field has no `Eq`; hand Rust derives `PartialEq` only
            out.push("#[derive(Clone, Copy, Debug, PartialEq)]".to_string());
        } else {
            out.push("#[derive(Clone, Copy, Debug, PartialEq, Eq)]".to_string());
        }
        match d {
            TypeDecl::Struct(s) => {
                if !s.fields.is_empty() {
                    let body: Vec<String> = s
                        .fields
                        .iter()
                        .map(|f| {
                            let ty = if f.borrowed {
                                format!("&'a {}", &rty(&f.ty, true)[1..])
                            } else if llvm_bindings && sealed && f.ty == "vec<string>" {
                                "pruv_strings::PruvStrings".into()
                            } else if tt
                                .decl(&f.ty)
                                .is_some_and(crate::borrowed::borrowing_struct)
                            {
                                format!("{}<'a>", f.ty)
                            } else {
                                fty(&f.ty, &format!("{}.{}", s.name, f.name))
                            };
                            format!("{}{}: {}", if sealed { "" } else { pv }, f.name, ty)
                        })
                        .collect();
                    let lifetime = if crate::borrowed::borrowing_struct(d) {
                        "<'a>"
                    } else {
                        ""
                    };
                    out.push(format!(
                        "{}struct {}{} {{ {} }}",
                        pv,
                        s.name,
                        lifetime,
                        body.join(", ")
                    ));
                } else {
                    if sealed {
                        out.push(format!("{}struct {} {{ pruv_seal: () }}", pv, s.name));
                    } else {
                        out.push(format!("{}struct {} {{}}", pv, s.name));
                    }
                }
            }
            TypeDecl::Enum(e) => {
                let mut vs: Vec<String> = Vec::new();
                for v in &e.variants {
                    if !v.fields.is_empty() {
                        let fs: Vec<String> = v
                            .fields
                            .iter()
                            .map(|f| {
                                if tt
                                    .decl(&f.ty)
                                    .is_some_and(crate::borrowed::borrowing_struct)
                                {
                                    format!("{}<'a>", f.ty)
                                } else {
                                    fty(&f.ty, &format!("{}::{}.{}", e.name, v.name, f.name))
                                }
                            })
                            .collect();
                        vs.push(format!("{}({})", v.name, fs.join(", ")));
                    } else {
                        vs.push(v.name.clone());
                    }
                }
                out.push(format!(
                    "{}enum {}{} {{ {} }}",
                    pv,
                    e.name,
                    if e.borrowing { "<'a>" } else { "" },
                    vs.join(", ")
                ));
            }
        }
        out.push(String::new());
    }
    let mut s = out.join("\n");
    if !out.is_empty() {
        s.push('\n');
    }
    s
}

/// Rust module paths for the public types declared in modules of an explicit program: `crate::a::b::T` is also
/// reachable as `pruv_paths::a::b::T` and, through a glob re-export, as `a::b::T` from the crate root. Each path is
/// a `pub use` of the encoded item, which stays as it is. The tree mirrors the Pruv module path (`ref` is written
/// `r#ref`), so equal names in different modules never meet; `pruv_` is reserved in Pruv, so `pruv_paths` and
/// `pruv_paths_root` cannot meet a user name. The root names come in through a glob, so an item of the same name
/// in a host that `include!`s the file wins over them instead of clashing. Top-level names that would hide a
/// crate from code that glob-imports this one (`core`, `std` and the `--rust-extern` crates in `externs`) stay
/// under `pruv_paths` only. Dependency package types and generic types are not mirrored.
pub fn module_type_paths(prog: &Program, externs: &[String]) -> String {
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Node {
        items: BTreeMap<String, String>,
        children: BTreeMap<String, Node>,
    }
    fn rust_name(c: &str) -> String {
        if c == crate::lexer::REF_IDENT {
            "r#ref".to_string()
        } else {
            c.to_string()
        }
    }
    fn write(node: &Node, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        let sup = "super::".repeat(depth);
        for (name, stem) in &node.items {
            out.push_str(&format!("{pad}pub use {sup}{stem} as {name};\n"));
        }
        for (name, child) in &node.children {
            out.push_str(&format!("{pad}pub mod {} {{\n", rust_name(name)));
            write(child, depth + 1, out);
            out.push_str(&format!("{pad}}}\n"));
        }
    }
    let Some(x) = prog.explicit.as_ref() else {
        return String::new();
    };
    let mut root = Node::default();
    for (d, public) in prog.types.iter().zip(x.type_pub.iter()) {
        let stem = d.name();
        // nongeneric program-package types declared outside the root (root types keep their source name)
        if !*public || !stem.starts_with("pruv_m_t_") {
            continue;
        }
        let Some(ident) = x.tdisp.get(stem).and_then(|i| i.strip_prefix("crate::")) else {
            continue;
        };
        let comps: Vec<&str> = ident.split("::").collect();
        if comps.len() < 2 {
            continue;
        }
        let mut node = &mut root;
        for c in &comps[..comps.len() - 1] {
            node = node.children.entry(c.to_string()).or_default();
        }
        node.items
            .insert(comps[comps.len() - 1].to_string(), stem.to_string());
    }
    if root.children.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n// Module paths of the public module types: crate::a::T is pruv_paths::a::T and a::T here.\n");
    out.push_str("#[allow(unused_imports)]\npub mod pruv_paths {\n");
    write(&root, 1, &mut out);
    out.push_str("}\n");
    let kept: Vec<&String> = root
        .children
        .keys()
        // The Rust spelling is compared: the module `ref` is `r#ref` and meets no crate, not even one named pruv_ident_ref.
        .filter(|m| {
            let r = rust_name(m);
            !matches!(r.as_str(), "core" | "std") && !externs.iter().any(|e| *e == r)
        })
        .collect();
    for m in root.children.keys().filter(|m| !kept.contains(m)) {
        let m = rust_name(m);
        out.push_str(&format!("// {m} stays under pruv_paths: at the crate root it would hide the crate of that name\n"));
    }
    if !kept.is_empty() {
        let names: Vec<String> = kept.iter().map(|m| rust_name(m)).collect();
        out.push_str("#[allow(unused_imports)]\nmod pruv_paths_root {\n");
        out.push_str(&format!(
            "    pub use super::pruv_paths::{{{}}};\n",
            names.join(", ")
        ));
        out.push_str("}\n#[allow(unused_imports)]\npub use self::pruv_paths_root::*;\n");
    }
    out
}

fn show_list(xs: &[Expr]) -> String {
    xs.iter().map(show).collect::<Vec<_>>().join(", ")
}

/// Human-readable text of a contract expression (for panic messages).
pub fn show(e: &Expr) -> String {
    match e {
        Expr::Spent(_) => "spent".to_string(),
        Expr::IntLit(x) => x.value.clone(),
        Expr::BoolLit(x) => (if x.value { "true" } else { "false" }).to_string(),
        Expr::StrLit(_) => "<str>".to_string(),
        Expr::Var(x) => x.name.clone(),
        Expr::Move(x) => {
            let place = std::iter::once(x.name.as_str())
                .chain(x.fields.iter().map(String::as_str))
                .collect::<Vec<_>>();
            format!("move {}", place.join("."))
        }
        Expr::InoutArg(x) => format!("inout {}", show(&x.expr)), // G5: never reaches a generator (guarded in the driver)
        Expr::Unary(x) => format!("{}{}", x.op, show(&x.operand)),
        Expr::Binary(x) => format!("({} {} {})", show(&x.left), x.op, show(&x.right)),
        Expr::Index(x) => format!("{}[{}]", show(&x.array), show(&x.index)),
        Expr::Call(x) => format!("{}({})", x.name, show_list(&x.args)),
        Expr::Ctor(x) => match &x.arg {
            None => x.name.clone(),
            Some(a) => format!("{}({})", x.name, show(a)),
        },
        Expr::Quant(x) => format!(
            "{} {} in {}..{}: {}",
            x.kind,
            x.var,
            show(&x.lo),
            show(&x.hi),
            show(&x.body)
        ),
        // G3: a specialized node is named by its stem; the message shows the declaration name as written
        Expr::StructLit(x) => {
            if x.fields.is_empty() {
                format!("{} {{}}", src_name(&x.name))
            } else {
                let fs: Vec<String> = x
                    .fields
                    .iter()
                    .map(|f| format!("{}: {}", f.name, show(&f.value)))
                    .collect();
                format!("{} {{ {} }}", src_name(&x.name), fs.join(", "))
            }
        }
        Expr::EnumCtor(x) => {
            if x.args.is_empty() {
                format!("{}::{}", src_name(&x.enum_name), x.variant)
            } else {
                format!(
                    "{}::{}({})",
                    src_name(&x.enum_name),
                    x.variant,
                    show_list(&x.args)
                )
            }
        }
        Expr::FieldAccess(x) => format!("{}.{}", show(&x.base), x.field),
        Expr::IsVariant(x) => format!(
            "is_variant({}, {}::{})",
            show(&x.value),
            src_name(&x.enum_name),
            x.variant
        ),
        Expr::VariantField(x) => {
            format!(
                "variant_field({}, {}::{}, {})",
                show(&x.value),
                src_name(&x.enum_name),
                x.variant,
                x.field
            )
        }
    }
}

/// The name of a if this is a `len(a)` call.
fn len_of(x: &Expr) -> Option<&str> {
    if let Expr::Call(c) = x {
        if c.name == "len" && c.args.len() == 1 {
            if let Expr::Var(v) = &c.args[0] {
                return Some(&v.name);
            }
        }
    }
    None
}

/// The array name a if e is structurally `forall i in 0..len(a): forall j in i..len(a): a[i] <= a[j]`
/// (inner start `i` or `i + 1`), otherwise None.
pub fn match_sorted_requires(e: &Expr) -> Option<String> {
    let q1 = match e {
        Expr::Quant(q) if q.kind == "forall" => q,
        _ => return None,
    };
    match &*q1.lo {
        Expr::IntLit(l) if l.value == "0" => {}
        _ => return None,
    }
    let a = len_of(&q1.hi)?;
    if a.is_empty() {
        return None;
    }
    let q2 = match &*q1.body {
        Expr::Quant(q) if q.kind == "forall" => q,
        _ => return None,
    };
    if q2.var == q1.var || a == q1.var || a == q2.var {
        return None;
    }
    let mut lo: &Expr = &q2.lo;
    if let Expr::Binary(b) = lo {
        if b.op == "+" {
            if let Expr::IntLit(r) = &*b.right {
                if r.value == "1" {
                    lo = &*b.left;
                }
            }
        }
    }
    match lo {
        Expr::Var(v) if v.name == q1.var => {}
        _ => return None,
    }
    if len_of(&q2.hi) != Some(a) {
        return None;
    }
    let b = match &*q2.body {
        Expr::Binary(b) if b.op == "<=" => b,
        _ => return None,
    };
    let (l, r) = match (&*b.left, &*b.right) {
        (Expr::Index(l), Expr::Index(r)) => (l, r),
        _ => return None,
    };
    for (ix, v) in [(l, &q1.var), (r, &q2.var)] {
        let ok = matches!(&*ix.array, Expr::Var(x) if x.name == a)
            && matches!(&*ix.index, Expr::Var(x) if &x.name == v);
        if !ok {
            return None;
        }
    }
    Some(a.to_string())
}

/// A Rust string literal using ASCII only.
pub fn rstr(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        let c = ch as u32;
        if ch == '\\' || ch == '"' {
            out.push('\\');
            out.push(ch);
        } else if (32..127).contains(&c) {
            out.push(ch);
        } else {
            out.push_str(&format!("\\u{{{:x}}}", c));
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_mentions_match_statement_suffixes() {
        let prog = crate::parser::parse_source(
            "fn f(x: i64) -> i64 {
                let a: i64 = x;
                let b: i64 = a;
                if b == 0 { return x; } else { let x: i64 = a; }
                return b;
            }",
        )
        .unwrap();
        let body = &prog.functions[0].body;
        let mut frame = UseFrame::new(body, HashSet::new(), false);
        for next in 1..=body.len() {
            frame.advance(body, next);
            let mut names = HashSet::new();
            crate::refine::stmt_names(&body[next..], &mut names);
            for name in ["x", "a", "b", "absent"] {
                assert_eq!(frame.used_later(name), names.contains(name));
            }
        }
        frame.declared.insert("a".into());
        let mut frames = [frame, UseFrame::new(body, HashSet::new(), false)];
        frames[1].advance(body, body.len() - 1);
        assert!(UseFrame::dead_after(&frames, "a"));
        frames[0].advance(body, 1);
        assert!(!UseFrame::dead_after(&frames, "a"));
        frames[0].advance(body, body.len());
        frames[1].loop_body = true;
        assert!(!UseFrame::dead_after(&frames, "a"));
        assert!(UseFrame::return_next(&frames, "a"));
        assert!(!UseFrame::return_next(&frames, "b"));
        frames[1].declared.insert("a".into());
        assert!(UseFrame::dead_after(&frames, "a"));
    }

    #[test]
    fn return_next_requires_an_immediate_unused_inner_return() {
        let prog = crate::parse("fn f(x: i64) -> i64 { let a: i64 = x; return a; }").unwrap();
        let body = &prog.functions[0].body;
        assert!(!UseFrame::return_next(&[], "x"));
        let mut frames = [
            UseFrame::new(body, HashSet::new(), false),
            UseFrame::new(body, HashSet::new(), true),
        ];
        frames[0].advance(body, 1);
        frames[1].advance(body, 0);
        assert!(!UseFrame::return_next(&frames, "absent"));
        frames[1].advance(body, 1);
        assert!(!UseFrame::return_next(&frames, "a"));
        assert!(UseFrame::return_next(&frames, "x"));
        frames[1].advance(body, body.len());
        assert!(!UseFrame::return_next(&frames, "x"));
    }

    #[test]
    fn return_positions_count_even_non_result_uses() {
        use ReturnUse::*;
        let prog = crate::parse(
            "fn f() -> i64 {
            return Row { a: copy(x), b: truncate(y, n), c: string_to_str(z),
                         d: g(copy(t), move x), e: move u, f: copy(w) };
        }",
        )
        .unwrap();
        let Stmt::Return(r) = &prog.functions[0].body[0] else {
            panic!()
        };
        assert_eq!(
            return_uses(r.value.as_ref().unwrap()),
            HashMap::from([
                ("x", Repeated),
                ("y", Direct),
                ("n", Other),
                ("z", StringView),
                ("t", Other),
                ("u", Direct),
                ("w", Direct)
            ])
        );
    }

    #[test]
    fn exact_bool_map_needs_a_full_reserve_and_one_append() {
        let src = "pub struct Flags { a: bool, b: bool }
            pub fn project(items: Vec<Flags>) -> Vec<bool> ! alloc {
                let n: usize = len(items);
                let mut out: Vec<bool> = vec_new::<bool>();
                vec_reserve::<bool>(inout out, len(items));
                let mut i: usize = 0;
                while i < n invariant i <= n decreases n - i {
                    let row: Flags = vec_get::<Flags>(items, i);
                    out = vec_push::<bool>(move out, row.a && row.b);
                    i = i + 1;
                }
                return move out;
            }";
        let selected = |src: &str| {
            let mut prog = crate::parser::parse_source(src).unwrap();
            let table = crate::check::check(&mut prog).unwrap();
            exact_bool_map(&prog.functions[0], &table, |_| false).is_some()
        };
        assert!(selected(src));
        assert!(!selected(
            &src.replace("inout out, len(items)", "inout out, 0")
        ));
        assert!(!selected(&src.replace(
            "out = vec_push",
            "if row.a { return move out; } out = vec_push"
        )));
    }

    fn var(n: &str) -> Expr {
        Expr::Var(Var {
            line: 1,
            col: 1,
            name: n.into(),
            ty: None,
        })
    }
    fn int(v: &str) -> Expr {
        Expr::IntLit(IntLit {
            line: 1,
            col: 1,
            value: v.into(),
            ty: None,
            kind: Default::default(),
        })
    }
    fn bin(op: &str, l: Expr, r: Expr) -> Expr {
        Expr::Binary(Binary {
            line: 1,
            col: 1,
            op: op.into(),
            left: Box::new(l),
            right: Box::new(r),
            ty: None,
        })
    }
    fn len(n: &str) -> Expr {
        Expr::Call(Call {
            line: 1,
            col: 1,
            name: "len".into(),
            args: vec![var(n)],
            ty: None,
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        })
    }
    fn idx(a: &str, i: &str) -> Expr {
        Expr::Index(Index {
            line: 1,
            col: 1,
            array: Box::new(var(a)),
            index: Box::new(var(i)),
            ty: None,
        })
    }
    fn forall(v: &str, lo: Expr, hi: Expr, body: Expr) -> Expr {
        Expr::Quant(Quant {
            line: 1,
            col: 1,
            kind: "forall".into(),
            var: v.into(),
            lo: Box::new(lo),
            hi: Box::new(hi),
            body: Box::new(body),
            ty: None,
            triggers: Vec::new(),
        })
    }
    fn sorted(inner_lo: Expr) -> Expr {
        forall(
            "i",
            int("0"),
            len("a"),
            forall(
                "j",
                inner_lo,
                len("a"),
                bin("<=", idx("a", "i"), idx("a", "j")),
            ),
        )
    }

    #[test]
    fn show_basic() {
        let e = bin(
            "+",
            var("x"),
            Expr::BoolLit(BoolLit {
                line: 1,
                col: 1,
                value: true,
                ty: None,
            }),
        );
        assert_eq!(show(&e), "(x + true)");
        assert_eq!(
            show(&sorted(var("i"))),
            "forall i in 0..len(a): forall j in i..len(a): (a[i] <= a[j])"
        );
        let c = Expr::Call(Call {
            line: 1,
            col: 1,
            name: "f".into(),
            args: vec![int("-3"), var("y")],
            ty: None,
            targs: None,
            inst: None,
            old: None,
            opaque_c: false,
            ens_c: false,
        });
        assert_eq!(show(&c), "f(-3, y)");
    }

    #[test]
    fn sorted_match() {
        assert_eq!(
            match_sorted_requires(&sorted(var("i"))),
            Some("a".to_string())
        );
        assert_eq!(
            match_sorted_requires(&sorted(bin("+", var("i"), int("1")))),
            Some("a".to_string())
        );
        assert_eq!(
            match_sorted_requires(&sorted(bin("+", var("i"), int("2")))),
            None
        );
        assert_eq!(match_sorted_requires(&var("a")), None);
    }

    #[test]
    fn rstr_escapes() {
        assert_eq!(rstr("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(rstr("é\n"), "\"\\u{e9}\\u{a}\"");
        assert_eq!(rstr("~\u{7f}"), "\"~\\u{7f}\"");
    }

    #[test]
    fn types() {
        assert_eq!(rty("array", true), "&[i64]");
        assert_eq!(rty("array", false), "::std::vec::Vec<i64>");
        assert_eq!(rty("array_u8", true), "&[u8]");
        assert_eq!(rty("array_u8", false), "::std::vec::Vec<u8>");
        assert_eq!(rty("array_u16", true), "&[u16]");
        assert_eq!(rty("array_u16", false), "::std::vec::Vec<u16>");
        assert_eq!(cty("Point"), "pruv_contract__Point");
        assert_eq!(conv("option", "x"), "x.map(|v| v as i128)");
        assert!(try_cty("unit").is_err());
    }
}

/// Share the existing escape analysis for fixed u16 buffers. Its byte-buffer
/// model gets twice the element count so the same stack limits apply.
#[derive(Default)]
pub struct BufferStackPlan {
    pub base: crate::stack::StackPlan,
    u16_lengths: std::collections::HashMap<usize, usize>,
}

impl BufferStackPlan {
    pub fn new(prog: &Program, storage: &crate::storage::StoragePlan, verified: bool) -> Self {
        let base = crate::stack::plan_stack(prog, storage, verified);
        let mut u16_lengths = std::collections::HashMap::new();
        if crate::typeinfo::uses_array_type(prog, "array_u16") {
            fn project(stmts: &mut [Stmt], lets: &mut Vec<usize>, ordinal: &mut usize) {
                for stmt in stmts {
                    let number = *ordinal;
                    *ordinal += 1;
                    if let Stmt::Let(l) = stmt {
                        lets.push(number);
                        if l.ty == "array_u16" && !l.borrowed {
                            if let Expr::Call(c) = &mut l.value {
                                if let Some(Expr::IntLit(n)) =
                                    c.args.first_mut().filter(|_| c.name == "alloc")
                                {
                                    if let Some(bytes) =
                                        n.value.parse::<usize>().ok().and_then(|n| n.checked_mul(2))
                                    {
                                        n.value = bytes.to_string();
                                        l.ty = "array_u8".into();
                                        continue;
                                    }
                                }
                            }
                        }
                        l.ty.clear();
                    }
                    for block in stmt.blocks_mut(MatchElse::Skip) {
                        project(block, lets, ordinal);
                    }
                }
            }

            let mut projected = prog.clone();
            let mut original = std::collections::HashMap::new();
            for (source, proxy) in prog.functions.iter().zip(&mut projected.functions) {
                if source.foreign.is_some() {
                    continue;
                }
                for p in &mut proxy.params {
                    if p.ty == "array_u16" {
                        p.ty = "array_u8".into();
                    }
                }
                let mut lets = Vec::new();
                let mut ordinal = 0;
                project(&mut proxy.body, &mut lets, &mut ordinal);
                let mut ordinals = lets.into_iter();
                crate::foreign_shim::walk_stmts(&source.body, &mut |node| {
                    if let crate::foreign_shim::Node::Let(l) = node {
                        original.insert(
                            (source.name.as_str(), ordinals.next().unwrap()),
                            l as *const Let as usize,
                        );
                    }
                });
            }
            let mut used = std::collections::HashMap::new();
            for (f, _, _, len, size) in &base.entries {
                *used.entry(f.as_str()).or_insert(0) += len * size;
            }
            let extra = crate::stack::plan_stack(&projected, &Default::default(), verified);
            for (f, ordinal, _, bytes, _) in &extra.entries {
                let total = used.entry(f.as_str()).or_insert(0);
                if *total + bytes <= crate::stack::MAX_TOTAL_BYTES {
                    *total += bytes;
                    u16_lengths.insert(original[&(f.as_str(), *ordinal)], bytes / 2);
                }
            }
        }
        Self { base, u16_lengths }
    }

    pub fn contains(&self, node: &Let) -> bool {
        self.base.contains(node)
            || self
                .u16_lengths
                .contains_key(&(node as *const Let as usize))
    }

    pub fn length(&self, node: &Let) -> usize {
        self.u16_lengths
            .get(&(node as *const Let as usize))
            .copied()
            .unwrap_or_else(|| self.base.length(node))
    }
}

/// Vectorization (codegen.py fast_forall): the array reads (name, offset), first occurrence order without repeats,
/// when the forall e can be prefiltered by a branch-free loop, else None. The body may use only comparisons of integer
/// atoms joined by !, &&, || and ==>; an atom is an integer literal, the quantified variable, a plain i64 variable,
/// len(a) or a[k + c] (k the quantified variable, c a literal of at most 2^31). arr_ok says whether the backend can
/// read the array variable directly.
pub fn fast_forall(e: &Quant, arr_ok: &dyn Fn(&Expr) -> bool) -> Option<Vec<(String, i128)>> {
    if e.kind != "forall" {
        return None;
    }
    fn arr(x: &Expr, q: &Quant, arr_ok: &dyn Fn(&Expr) -> bool) -> bool {
        match x {
            Expr::Var(v) => {
                matches!(
                    v.ty.as_deref(),
                    Some("array") | Some("array_u8") | Some("array_u16")
                ) && v.name != q.var
                    && arr_ok(x)
            }
            _ => false,
        }
    }
    fn atom(
        x: &Expr,
        q: &Quant,
        arr_ok: &dyn Fn(&Expr) -> bool,
        reads: &mut Vec<(String, i128)>,
    ) -> bool {
        match x {
            Expr::IntLit(_) => true,
            Expr::Var(v) => v.name == q.var || v.ty.as_deref() == Some("i64"),
            Expr::Call(c) => c.name == "len" && c.args.len() == 1 && arr(&c.args[0], q, arr_ok),
            Expr::Index(ix) => {
                if !arr(&ix.array, q, arr_ok) {
                    return false;
                }
                let c: i128 = match &*ix.index {
                    Expr::Var(v) if v.name == q.var => 0,
                    Expr::Binary(b) if b.op == "+" || b.op == "-" => {
                        let lv = matches!(&*b.left, Expr::Var(v) if v.name == q.var);
                        let rv = match &*b.right {
                            Expr::IntLit(l) => l
                                .value
                                .parse::<i128>()
                                .ok()
                                .filter(|n| *n >= 0 && *n <= 1i128 << 31),
                            _ => None,
                        };
                        match (lv, rv) {
                            (true, Some(n)) => {
                                if b.op == "+" {
                                    n
                                } else {
                                    -n
                                }
                            }
                            _ => return false,
                        }
                    }
                    _ => return false,
                };
                let name = match &*ix.array {
                    Expr::Var(v) => v.name.clone(),
                    _ => unreachable!(),
                };
                if !reads.iter().any(|(a, o)| *a == name && *o == c) {
                    reads.push((name, c));
                }
                true
            }
            _ => false,
        }
    }
    fn pred(
        x: &Expr,
        q: &Quant,
        arr_ok: &dyn Fn(&Expr) -> bool,
        reads: &mut Vec<(String, i128)>,
    ) -> bool {
        match x {
            Expr::BoolLit(_) => true,
            Expr::Unary(u) => u.op == "!" && pred(&u.operand, q, arr_ok, reads),
            Expr::Binary(b) => {
                if b.op == "&&" || b.op == "||" || b.op == "==>" {
                    pred(&b.left, q, arr_ok, reads) && pred(&b.right, q, arr_ok, reads)
                } else if ["==", "!=", "<", "<=", ">", ">="].contains(&b.op.as_str()) {
                    atom(&b.left, q, arr_ok, reads) && atom(&b.right, q, arr_ok, reads)
                } else {
                    false
                }
            }
            _ => false,
        }
    }
    let mut reads = Vec::new();
    if pred(&e.body, e, arr_ok, &mut reads) {
        Some(reads)
    } else {
        None
    }
}

/// codegen.py FusePlan: `start` = index of the first requires of the trailing run, `arrs` = the arrays of that run
/// in order, `n_arr` = X (the array whose length is the result length), `elem` = the map element expression E,
/// `idx` = the loop variable name.
#[derive(Debug, Clone)]
pub struct FusePlan {
    pub start: usize,
    pub arrs: Vec<String>,
    pub n_arr: String,
    pub elem: Expr,
    pub idx: String,
}

/// A checked reserve of exactly the input length followed by one total boolean
/// projection per element. No other writes, calls, early exits or owned elements.
pub(crate) fn exact_bool_map<'a>(
    f: &'a Function,
    tt: &TypeTable,
    user: impl Fn(&str) -> bool,
) -> Option<(&'a Let, &'a Expr)> {
    if f.ret != "vec<bool>" || f.cost.is_some() || f.ret_refine.is_some() {
        return None;
    }
    let [p] = f.params.as_slice() else {
        return None;
    };
    let [Stmt::Let(n), Stmt::Let(out), Stmt::ExprStmt(rs), Stmt::Let(i), Stmt::While(w), Stmt::Return(ret)] =
        f.body.as_slice()
    else {
        return None;
    };
    let [Stmt::Let(row), Stmt::Assign(push), Stmt::Assign(step)] = w.body.as_slice() else {
        return None;
    };
    let TypeDecl::Struct(sd) = tt.decl(&row.ty)? else {
        return None;
    };
    if p.take
        || p.mode_pos.is_some()
        || p.ty != format!("vec<{}>", row.ty)
        || row.borrowed
        || !sd.fields.iter().all(|fd| fd.ty == "bool")
        || [n, out, i, row]
            .iter()
            .any(|l| l.ghost || l.refine.is_some())
        || ["vec_new", "vec_reserve", "vec_get", "vec_push", "len"]
            .into_iter()
            .any(user)
    {
        return None;
    }
    let var = |e: &Expr, name: &str| matches!(e, Expr::Var(v) if v.name == name);
    let length = |e: &Expr| matches!(e, Expr::Call(c) if c.name == "len" && matches!(&c.args[..], [a] if var(a, &p.name)));
    let moved = |e: &Expr| matches!(e, Expr::Move(m) if m.name == out.name && m.fields.is_empty());
    if !length(&n.value)
        || n.ty != "usize"
        || out.ty != f.ret
        || i.ty != "usize"
        || !matches!(&out.value, Expr::Call(c) if c.name == "vec_new" && c.args.is_empty())
        || !matches!(&rs.expr, Expr::Call(c) if c.name == "vec_reserve"
            && matches!(&c.args[..], [Expr::InoutArg(a), b] if var(&a.expr, &out.name) && length(b)))
        || !matches!(&i.value, Expr::IntLit(z) if z.value == "0")
        || !matches!(&w.cond, Expr::Binary(b) if b.op == "<" && var(&b.left, &i.name) && var(&b.right, &n.name))
        || !matches!(&row.value, Expr::Call(c) if c.name == "vec_get"
            && matches!(&c.args[..], [a, b] if var(a, &p.name) && var(b, &i.name)))
        || step.name != i.name
        || push.name != out.name
        || !ret.value.as_ref().is_some_and(moved)
        || !matches!(&step.value, Expr::Binary(b) if b.op == "+" && var(&b.left, &i.name)
            && matches!(&*b.right, Expr::IntLit(one) if one.value == "1"))
    {
        return None;
    }
    let Expr::Call(c) = &push.value else {
        return None;
    };
    let [a, value] = &c.args[..] else { return None };
    fn projection(e: &Expr, row: &str) -> bool {
        match e {
            Expr::FieldAccess(f) => matches!(&*f.base, Expr::Var(v) if v.name == row),
            Expr::Binary(b) if matches!(b.op.as_str(), "||" | "&&") => {
                projection(&b.left, row) && projection(&b.right, row)
            }
            _ => false,
        }
    }
    (c.name == "vec_push" && moved(a) && projection(value, &row.name)).then_some((row, value))
}

/// codegen.py fuse_map: the plan of a fused requires check for an element-wise
/// map, or None. Purely syntactic. f returns [i64], has requires, no cost clause, no inout parameter, no refinement; its
/// maximal trailing run of requires f.requires[start..] are all `forall t in 0..len(x): P` over distinct [i64] parameters x
/// that fast_forall accepts reading exactly x[t]; its body is exactly
///     let c: [i64] = alloc(len(X), v); let i: i64 = 0;
///     while i < len(X) { c[i] = E; i = i + 1; }  return c;
/// with X one of those arrays and E built from + - *, integer literals and x[i] for x among them.
pub fn fuse_map(f: &Function) -> Option<FusePlan> {
    if f.requires.is_empty() || f.cost.is_some() || f.ret != "array" || f.ret_refine.is_some() {
        return None;
    }
    if f.params
        .iter()
        .any(|p| p.mode_pos.is_some() || p.refine.is_some())
    {
        return None;
    }
    let arrp: Vec<&str> = f
        .params
        .iter()
        .filter(|p| p.ty == "array")
        .map(|p| p.name.as_str())
        .collect();
    let mut start = f.requires.len();
    let mut arrs: Vec<String> = Vec::new();
    for r in f.requires.iter().rev() {
        let q = match r {
            Expr::Quant(q) => q,
            _ => break,
        };
        if q.kind != "forall" {
            break;
        }
        match &*q.lo {
            Expr::IntLit(l) if l.value == "0" => {}
            _ => break,
        }
        let x = match &*q.hi {
            Expr::Call(c) if c.name == "len" && c.args.len() == 1 => match &c.args[0] {
                Expr::Var(v) => v.name.clone(),
                _ => break,
            },
            _ => break,
        };
        let ok = |a: &Expr| matches!(a, Expr::Var(v) if arrp.contains(&v.name.as_str()));
        if !arrp.contains(&x.as_str()) || fast_forall(q, &ok) != Some(vec![(x.clone(), 0)]) {
            break;
        }
        start -= 1;
        arrs.insert(0, x);
    }
    if start == f.requires.len() {
        return None;
    }
    for (k, a) in arrs.iter().enumerate() {
        if arrs[..k].contains(a) {
            return None;
        }
    }
    if f.body.len() != 4 {
        return None;
    }
    let (s1, s2, s3, s4) = (&f.body[0], &f.body[1], &f.body[2], &f.body[3]);
    let s1 = match s1 {
        Stmt::Let(l) => l,
        _ => return None,
    };
    if !(s1.ty == "array" && s1.refine.is_none()) {
        return None;
    }
    let n = match &s1.value {
        Expr::Call(c)
            if c.name == "alloc" && c.args.len() == 2 && matches!(c.args[1], Expr::IntLit(_)) =>
        {
            &c.args[0]
        }
        _ => return None,
    };
    let c = s1.name.as_str();
    let xn = match n {
        Expr::Call(l) if l.name == "len" && l.args.len() == 1 => match &l.args[0] {
            Expr::Var(v) => v.name.clone(),
            _ => return None,
        },
        _ => return None,
    };
    let s2 = match s2 {
        Stmt::Let(l)
            if l.ty == "i64"
                && l.refine.is_none()
                && matches!(&l.value, Expr::IntLit(v) if v.value == "0") =>
        {
            l
        }
        _ => return None,
    };
    let i = s2.name.as_str();
    if !arrs.contains(&xn)
        || i == c
        || arrp.contains(&c)
        || arrp.contains(&i)
        || f.params.iter().any(|p| p.name == c)
        || f.params.iter().any(|p| p.name == i)
    {
        return None;
    }
    let w = match s3 {
        Stmt::While(w) => w,
        _ => return None,
    };
    let cond_ok = match &w.cond {
        Expr::Binary(b) if b.op == "<" => {
            matches!(&*b.left, Expr::Var(v) if v.name == i)
                && match &*b.right {
                    Expr::Call(l) if l.name == "len" && l.args.len() == 1 => {
                        matches!(&l.args[0], Expr::Var(v) if v.name == xn)
                    }
                    _ => false,
                }
        }
        _ => false,
    };
    if !cond_ok || w.body.len() != 2 {
        return None;
    }
    let st = match &w.body[0] {
        Stmt::IndexAssign(st)
            if st.name == c
                && matches!(&st.index, Expr::Var(v) if v.name == i)
                && st.elem_refine.is_none() =>
        {
            st
        }
        _ => return None,
    };
    let inc_ok = match &w.body[1] {
        Stmt::Assign(a) if a.name == i => match &a.value {
            Expr::Binary(b) if b.op == "+" => {
                matches!(&*b.left, Expr::Var(v) if v.name == i)
                    && matches!(&*b.right, Expr::IntLit(l) if l.value == "1")
            }
            _ => false,
        },
        _ => false,
    };
    if !inc_ok {
        return None;
    }
    match s4 {
        Stmt::Return(r) if matches!(&r.value, Some(Expr::Var(v)) if v.name == c) => {}
        _ => return None,
    }
    fn elem_ok(e: &Expr, arrs: &[String], i: &str) -> bool {
        match e {
            Expr::IntLit(_) => true,
            Expr::Binary(b) => {
                (b.op == "+" || b.op == "-" || b.op == "*")
                    && elem_ok(&b.left, arrs, i)
                    && elem_ok(&b.right, arrs, i)
            }
            Expr::Index(ix) => {
                matches!(&*ix.array, Expr::Var(v) if arrs.contains(&v.name))
                    && matches!(&*ix.index, Expr::Var(v) if v.name == i)
            }
            _ => false,
        }
    }
    if !elem_ok(&st.value, &arrs, i) {
        return None;
    }
    Some(FusePlan {
        start,
        arrs,
        n_arr: xn,
        elem: st.value.clone(),
        idx: i.to_string(),
    })
}

// R-6z1-15: the proof reads f64_pow / f64_ln as functions, so every run-time evaluation with equal arguments must
// give the same bits. LLVM rewrites a call with a constant argument (pow to exp2/exp10/ldexp, or folds it with the
// compiler host's libm), so both back ends use the one definition below: each branch depends on argument values only
// (the three exact IEEE forms keep a constant exponent as cheap as hand Rust), the libm call is hidden from the
// optimizer, and every NaN is quieted (glibc gives pow(sNaN, 0.0) = NaN and pow(qNaN, 0.0) = 1.0).
/// The Rust back end's helpers, emitted only for programs that call f64_pow or f64_ln
const F64_LIBM_RUST: &str = r##"#[allow(dead_code)]
#[inline(always)]
fn pruv_f64_opaque(mut x: f64) -> f64 {
#[cfg(target_arch = "aarch64")]
unsafe { core::arch::asm!("/* {0:d} */", inout(vreg) x, options(pure, nomem, nostack, preserves_flags)) }
#[cfg(target_arch = "x86_64")]
unsafe { core::arch::asm!("/* {0} */", inout(xmm_reg) x, options(pure, nomem, nostack, preserves_flags)) }
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
{ x = core::hint::black_box(x); }
x
}
#[allow(dead_code)]
#[inline(always)]
fn pruv_f64_pow(x: f64, y: f64) -> f64 {
let x = if x.is_nan() { f64::NAN } else { x };
let y = if y.is_nan() { f64::NAN } else { y };
if y == 2.0 { return x * x; }
if y == -1.0 { return 1.0 / x; }
if y == 0.5 { return if x == f64::NEG_INFINITY { f64::INFINITY } else { x.sqrt().abs() }; }
pruv_f64_opaque(x).powf(pruv_f64_opaque(y))
}
#[allow(dead_code)]
#[inline(always)]
fn pruv_f64_ln(x: f64) -> f64 { pruv_f64_opaque(x).ln() }"##;

/// The LLVM back end's f64_pow: the same definition; `nobuiltin` keeps the libm calls (this one and f64_ln's) as written
const F64_POW_LLVM: &str =
    "define internal double @pruv_f64_pow(double %x, double %y) alwaysinline nounwind {
entry:
  %x.nan = fcmp uno double %x, 0.0
  %a = select i1 %x.nan, double 0x7FF8000000000000, double %x
  %y.nan = fcmp uno double %y, 0.0
  %b = select i1 %y.nan, double 0x7FF8000000000000, double %y
  %two = fcmp oeq double %b, 2.0
  br i1 %two, label %square, label %not.two
square:
  %sq = fmul double %a, %a
  ret double %sq
not.two:
  %minus = fcmp oeq double %b, -1.0
  br i1 %minus, label %recip, label %not.minus
recip:
  %rc = fdiv double 1.0, %a
  ret double %rc
not.minus:
  %half = fcmp oeq double %b, 0.5
  br i1 %half, label %root, label %libm
root:
  %ninf = fcmp oeq double %a, 0xFFF0000000000000
  %s = call double @llvm.sqrt.f64(double %a)
  %abs = call double @llvm.fabs.f64(double %s)
  %rt = select i1 %ninf, double 0x7FF0000000000000, double %abs
  ret double %rt
libm:
  %p = call double @pow(double %a, double %b) nobuiltin
  ret double %p
}
declare double @pow(double, double) nounwind willreturn speculatable memory(none)";

/// Puts the Rust helpers in front of the functions (at `mark`) when the module calls one.
pub(crate) fn insert_f64_libm(out: &mut Vec<String>, mark: usize) {
    if out
        .iter()
        .any(|s| s.contains("pruv_f64_pow(") || s.contains("pruv_f64_ln("))
    {
        out.insert(mark, F64_LIBM_RUST.to_string());
    }
}

/// The LLVM definitions for the same two builtins.
pub(crate) fn f64_libm_llvm(pow: bool, log: bool) -> impl Iterator<Item = String> {
    let log_decl = "declare double @log(double) nounwind willreturn speculatable memory(none)";
    let parts = [(pow, F64_POW_LLVM), (log, log_decl)];
    parts
        .into_iter()
        .filter(|(used, _)| *used)
        .map(|(_, text)| text.to_string())
}
