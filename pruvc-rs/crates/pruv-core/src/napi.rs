//! Native Node-API wrappers for the Rust backend's checked public entry points.
//! Use the same concrete Rust header parser as wasm. Never call a private body:
//! checked entries implement the executable contract language, including budgets.

use crate::ast::{Program, TypeDecl};
use crate::diagnostic::PruvError;
use crate::wasm::{parse_header, split_params, Header};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

const PRELUDE: &str = r#"
#[cfg(not(panic = "unwind"))]
compile_error!("Pruv Node-API requires panic = 'unwind' for checked entry contracts");
#[allow(non_snake_case, non_camel_case_types, unused_imports)]
mod pruv_node {
    use napi_derive::napi;
    use napi::bindgen_prelude::{Buffer, Uint8Array};

    #[allow(dead_code)]
    fn integer(n: f64, lo: f64, hi: f64) -> napi::Result<f64> {
        // Both bounds are within JS's safe integers. An i64 round trip
        // rejects fractions and NaN without calling the Windows CRT trunc.
        if n < lo || n > hi || n as i64 as f64 != n {
            return Err(napi::Error::new(napi::Status::InvalidArg, "expected a safe integer in range"));
        }
        Ok(n)
    }

    fn checked<T>(call: impl FnOnce() -> T) -> napi::Result<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).map_err(|p| {
            let msg = p.downcast_ref::<String>().map(String::as_str)
                .or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("Pruv entry failed");
            let status = if msg.starts_with("pruv: requires") || msg.starts_with("pruv: invalid representation") {
                napi::Status::InvalidArg
            } else {
                napi::Status::GenericFailure
            };
            napi::Error::new(status, msg.to_owned())
        })
    }
"#;

// Read the actual typed array only after all argument conversions (including
// object getters). Do not create Rust references until all ranges are checked.
const BYTE_VIEW: &str = r#"
    fn byte_view(arg: napi::bindgen_prelude::Unknown<'_>) -> napi::Result<(*mut u8, usize)> {
        use napi::{JsValue, sys};
        let a = arg.value();
        let mut kind = 0;
        let mut len = 0;
        let mut data = std::ptr::null_mut();
        let mut buffer = std::ptr::null_mut();
        let mut ordinary = false;
        // Node keeps the arguments rooted throughout this synchronous callback.
        // SharedArrayBuffer cannot provide exclusive access, even for one view.
        let valid = unsafe {
            sys::napi_get_typedarray_info(a.env, a.value, &mut kind, &mut len, &mut data,
                &mut buffer, std::ptr::null_mut()) == sys::Status::napi_ok
                && kind == sys::TypedarrayType::uint8_array
                && sys::napi_is_arraybuffer(a.env, buffer, &mut ordinary) == sys::Status::napi_ok
                && ordinary
        };
        if !valid || len > isize::MAX as usize || (len != 0 && data.is_null()) {
            return Err(napi::Error::new(napi::Status::InvalidArg, "expected a non-shared Uint8Array"));
        }
        Ok((if len == 0 { std::ptr::NonNull::<u8>::dangling().as_ptr() } else { data.cast() }, len))
    }
"#;

fn js_name(name: &str) -> String {
    if name == crate::lexer::REF_IDENT {
        return "ref".into();
    }
    let mut upper = false;
    let mut out = String::new();
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else {
            out.push(if upper { c.to_ascii_uppercase() } else { c });
            upper = false;
        }
    }
    out
}

// One conversion from an owned JS value to the entry argument, or vice versa.
// Expressions run inside a napi::Result context. Keep borrowed arguments alive
// until a borrowed result has been copied into its JS representation.
struct Mapping {
    js: String,
    expr: String,
}

struct Emitter<'a> {
    program: &'a Program,
    records: String,
    emitted: HashSet<String>,
}

impl Emitter<'_> {
    fn map(&mut self, ty: &str, value: &str, input: bool) -> Result<Mapping, String> {
        let make = |js: &str, expr: String| Ok(Mapping { js: js.into(), expr });
        let inner = |prefix| ty.strip_prefix(prefix).and_then(|s| s.strip_suffix('>'));
        match ty {
            "" | "()" if !input => return make("()", value.into()),
            "bool" | "f64" => return make(ty, value.into()),
            // Rust emission qualifies the standard string. A bare String can be a Pruv record.
            "::std::string::String" => return make("String", value.into()),
            "::std::collections::HashMap<::std::string::String, ::std::string::String>" if input =>
                return make("std::collections::HashMap<String, String>", value.into()),
            "str" if input => return make("String", value.into()),
            "&str" if !input => return make("String", format!("{value}.to_owned()")),
            "Vec<u8>" if input => return make("Uint8Array", format!("{value}.to_vec()")),
            "Vec<u8>" => return make("Buffer", format!("Buffer::from({value})")),
            "[u8]" if input => return make("Uint8Array", value.into()),
            "&[u8]" if !input => return make("Buffer", format!("Buffer::from({value}.to_vec())")),
            _ => {}
        }
        if let Some(w) = crate::intwidth::of(ty).filter(|_| ty != "char") {
            const SAFE: i128 = (1 << 53) - 1;
            let lo = w.min.max(-SAFE);
            let hi = w.max.min(SAFE);
            if input {
                return make("f64", format!("integer({value}, {lo}.0, {hi}.0)? as {ty}"));
            }
            if w.bits <= 32 {
                return make("f64", format!("{value} as f64"));
            }
            return make("f64", format!("integer({value} as f64, {lo}.0, {hi}.0)?"));
        }
        if let Some(item) = inner("Option<") {
            if item.starts_with("Option<") {
                return Err(ty.into());
            }
            let m = self.map(item, "v", input)?;
            return make(&format!("Option<{}>", m.js),
                format!("{value}.map(|v| -> napi::Result<_> {{ Ok({}) }}).transpose()?", m.expr));
        }
        let slice = ty.strip_prefix('[').and_then(|s| s.strip_suffix(']')).filter(|_| input);
        if let Some(item) = inner("Vec<").or(slice) {
            let m = self.map(item, "v", input)?;
            let expr = if m.expr == "v" { value.into() } else {
                format!("{value}.into_iter().map(|v| -> napi::Result<_> {{ Ok({}) }}).collect::<napi::Result<Vec<_>>>()?", m.expr)
            };
            return make(&format!("Vec<{}>", m.js), expr);
        }
        let Some(TypeDecl::Struct(record)) = self.program.types.iter().find(|d| d.name() == ty) else {
            return Err(ty.into());
        };
        if record.sealed || record.host.is_some() || record.fields.iter().any(|f| f.borrowed) {
            return Err(ty.into());
        }
        let dir = if input { "In" } else { "Out" };
        let name = format!("Pruv{dir}_{ty}");
        if self.emitted.insert(name.clone()) {
            let mut fields = String::new();
            let mut init = String::new();
            let mut names = HashSet::new();
            for f in &record.fields {
                let key = &f.name;
                let js = js_name(key);
                if js.is_empty() || !names.insert(js.clone()) {
                    return Err(format!("{ty}.{key} (ambiguous JS field)"));
                }
                let field_ty = normalize(&crate::emit_common::rty(&f.ty, false));
                let m = self.map(&field_ty, &format!("v.{key}"), input)?;
                writeln!(fields, "        #[napi(js_name = {js:?})]\n        pub {key}: {},", m.js).unwrap();
                writeln!(init, "            {key}: {},", m.expr).unwrap();
            }
            let native = format!("super::pruv_impl::{ty}");
            let (from,to) = if input { (&name,&native) } else { (&native,&name) };
            writeln!(self.records, "    #[napi(object)]\n    pub struct {name} {{\n{fields}    }}\n    fn convert_{name}(v: {from}) -> napi::Result<{to}> {{\n        Ok({to} {{\n{init}        }})\n    }}").unwrap();
        }
        make(&name, format!("convert_{name}({value})?"))
    }

    // The class owns the resource. Only an Arc travels across the worker boundary.
    // One JS-thread lane per type orders asynchronous reads and consumes.
    fn handle(&mut self, ty: &str) -> Option<String> {
        let TypeDecl::Struct(s) = self.program.types.iter().find(|d| d.name() == ty)? else { return None };
        if !s.is_handle() { return None; }
        let name = format!("PruvHandle_{ty}");
        if self.emitted.insert(name.clone()) {
            let path = s.host.as_deref()?;
            writeln!(self.records, r#"
    #[napi]
    pub struct {name} {{
        value: std::sync::Arc<std::sync::Mutex<Option<{path}>>>,
    }}"#).unwrap();
        }
        Some(name)
    }

    fn wrapper(&mut self, h: &Header, js: &str, worker: bool, serial: bool, sync_fs: bool) -> Result<String, String> {
        let mut params = Vec::new();
        let mut args = Vec::new();
        let mut bindings = String::new();
        let mut acquire = String::new();
        let mut lane = None;
        let mut ts = "";
        let mutable_bytes = h.params.iter().any(|(_, raw)| normalize(raw) == "&mut [u8]");
        if worker && mutable_bytes {
            return Err("inout [u8] (requires a synchronous Node call)".into());
        }
        let mut views = Vec::new();
        if mutable_bytes && self.emitted.insert("&mut [u8]".into()) {
            self.records.push_str(BYTE_VIEW);
        }
        for (i, (_, raw)) in h.params.iter().enumerate() {
            let ty = normalize(raw);
            let n = format!("a{i}");
            if let Some(class) = self.handle(ty.trim_start_matches('&')) {
                if !(worker || sync_fs) || i != 0 { return Err(ty); }
                params.push(format!("a0: &{class}"));
                if worker {
                    bindings.push_str("        let resource = a0.value.clone();\n");
                    let queue = format!("LANE_{}", ty.trim_start_matches('&'));
                    if self.emitted.insert(queue.clone()) {
                        writeln!(self.records, "    thread_local! {{ #[allow(non_upper_case_globals)] static {queue}: Queue = Default::default(); }}").unwrap();
                    }
                    lane = Some(queue);
                } else {
                    // Only the JS owner can submit work. Every queued or running job
                    // owns a clone, so a sync take cannot overtake an earlier read.
                    bindings.push_str("        let resource = &a0.value;\n");
                    acquire.push_str(r#"        if std::sync::Arc::strong_count(resource) != 1 {
            return Err(napi::Error::from_reason("handle busy"));
        }
"#);
                }
                let (mode, access) = if ty.starts_with('&') { ("", "as_ref") } else { ("mut ", "take") };
                let indent = if worker { "            " } else { "        " };
                write!(acquire, r#"{indent}let {mode}guard = resource.lock().map_err(|_| napi::Error::from_reason("handle poisoned"))?;
{indent}let a0 = guard.{access}().ok_or_else(|| napi::Error::from_reason("handle closed"))?;
"#).unwrap();
                args.push("a0".to_string());
                continue;
            }
            if ty == STRINGS {
                if self.emitted.insert(STRINGS.into()) {
                    self.records.push_str("    use napi::bindgen_prelude::Array;\n");
                    self.records.push_str(STREAM);
                }
                ts = ", ts_args_type = \"a0: string[]\"";
                params.push(format!("{n}: Array<'_>"));
                args.push(format!("&Strings({n})"));
                continue;
            }
            if mutable_bytes && matches!(ty.as_str(), "&mut [u8]" | "&[u8]") {
                let write = ty == "&mut [u8]";
                params.push(format!("#[napi(ts_arg_type = \"Uint8Array\")] {n}: napi::bindgen_prelude::Unknown<'_>"));
                views.push((i, write));
                let suffix = if write { "_mut" } else { "" };
                args.push(format!("unsafe {{ std::slice::from_raw_parts{suffix}({n}.0, {n}.1) }}"));
                continue;
            }
            let m = self.map(ty.trim_start_matches('&'), &n, true)?;
            params.push(format!("{n}: {}", m.js));
            if worker && ty == "&[u8]" {
                writeln!(bindings, "        let {n} = {n}.to_vec();").unwrap();
            } else if m.expr != n {
                writeln!(bindings, "        let {n} = {};", m.expr).unwrap();
            }
            args.push(if ty.starts_with('&') { format!("&{n}") } else { n });
        }
        // No JS calls between acquiring the pointers and completing the entry.
        // Compare byte ranges, since Buffer subarrays can share a backing store.
        for (index, &(i, write)) in views.iter().enumerate() {
            writeln!(bindings, "        let a{i} = byte_view(a{i})?;").unwrap();
            for &(j, other_write) in &views[..index] {
                if write || other_write {
                    writeln!(bindings, "        if a{i}.1 != 0 && a{j}.1 != 0 && (a{i}.0 as usize) < a{j}.0 as usize + a{j}.1 && (a{j}.0 as usize) < a{i}.0 as usize + a{i}.1 {{
            return Err(napi::Error::new(napi::Status::InvalidArg, \"overlapping byte arguments\"));
        }}").unwrap();
                }
            }
        }
        let ret = normalize(&h.ret);
        let (ty, unwrap) = match ret.strip_prefix("Result<").and_then(|s| s.strip_suffix('>')) {
            Some(parts) => (split_params(parts)[0], r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#),
            None => (ret.as_str(), ""),
        };
        let optional = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>'));
        let m = if let Some(class) = optional.and_then(|t| self.handle(t)) {
            if !(worker || sync_fs) || !unwrap.is_empty() { return Err(ty.into()); }
            Mapping {
                expr: format!(r#"{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer.ok_or_else(|| napi::Error::from_reason("handle creation failed"))?))) }}"#),
                js: class,
            }
        } else if let Some(class) = self.handle(ty) {
            if !(worker || sync_fs) || !unwrap.is_empty() { return Err(ty.into()); }
            Mapping { expr: format!("{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer))) }}"), js: class }
        } else if ty == "pruv_Process" && serial {
            // Even a handle returned synchronously has async wait and close.
            if self.emitted.insert("#process".into()) { self.records.push_str(PROCESS); }
            Mapping {
                js: "ProcessHandle".into(),
                expr: r#"ProcessHandle { child: Some(answer.node_transfer().map_err(|e| napi::Error::from_reason(format!("Process spawn error: {e}")))?) }"#.into(),
            }
        } else {
            self.map(ty, "answer", false)?
        };
        let name = &h.name;
        if worker {
            params.insert(0, "env: napi::Env".into());
            let queue = if let Some(lane) = lane {
                format!("        let queue = Some(&{lane});")
            } else if serial {
                format!("        thread_local! {{ static QUEUE: Queue = Default::default(); }}\n        let queue = Some(&QUEUE);")
            } else {
                "        let queue = None;".into()
            };
            return Ok(format!(r#"    #[napi(js_name = {js:?})]
    pub fn export_{name}({}) -> napi::Result<PromiseRaw<'static, {}>> {{
{bindings}{queue}
        submit(env, queue, move || {{
{acquire}            let answer = checked(|| super::pruv_impl::{name}({}))?{unwrap};
            Ok({})
        }})
    }}
"#, params.join(", "), m.js, args.join(", "), m.expr));
        }
        Ok(format!("    #[napi(js_name = {js:?}{ts})]\n    pub fn export_{name}({}) -> napi::Result<{}> {{\n{bindings}{acquire}        let answer = checked(|| super::pruv_impl::{name}({}))?{unwrap};\n        Ok({})\n    }}\n", params.join(", "), m.js, args.join(", "), m.expr))
    }
}

fn normalize(ty: &str) -> String {
    ty.replace("&'a ", "&").replace("&'static ", "&")
        .replace("::std::vec::", "")
        .replace("::std::option::", "").replace("::std::result::", "")
}

// Pruv escapes the Rust keyword ref in every component, including module names.
fn source_path(identity: &str) -> std::borrow::Cow<'_, str> {
    if !identity.contains(crate::lexer::REF_IDENT) {
        return identity.into();
    }
    identity.split("::").map(crate::lexer::source_ident)
        .collect::<Vec<_>>().join("::").into()
}

// Resolve before selecting, but select before any boundary checks or monomorphization.
// Keep the encoded Rust stem for child entries, even if two JS names will collide.
pub fn select_entries(program: &mut Program, graph: Option<&mut crate::modules::G4>, paths: &[String]) -> Result<(), PruvError> {
    let mut pending: HashSet<_> = paths.iter().map(String::as_str).collect();
    if let Some(g) = graph {
        crate::modules::resolve(program, g)?;
        let methods: HashSet<_> = program.methods.iter().map(|m| m.func.as_str()).collect();
        for (f, meta) in program.functions.iter().zip(&mut g.fn_meta) {
            if meta.pkg.is_some() || g.modules[meta.module].path.is_empty() || !meta.is_pub
                || !f.tparams.is_empty() || f.foreign.is_some() || f.pred || f.lemma || methods.contains(f.name.as_str())
            {
                continue;
            }
            if pending.remove(source_path(&f.name).as_ref()) {
                meta.host_entry = true;
                g.entries.push(f.name.clone());
            }
        }
    }
    if let Some(path) = pending.into_iter().min() {
        return Err(PruvError::new("codegen", 0, 0, "napi_glue",
            format!("--napi-entry: no eligible child entry named {path}"),
            "use crate::module::name for a public non-generic free function"));
    }
    Ok(())
}

pub fn glue(rs: &str, program: &Program, sync: &[String]) -> Result<String, PruvError> {
    let headers: HashMap<_, _> = rs.lines().filter_map(parse_header).map(|h| (h.name.clone(), h)).collect();
    // Legacy impl members are lowered into functions, then moved back into impl blocks.
    let methods: HashSet<_> = program.methods.iter().map(|m| m.func.as_str()).collect();
    let mut emitter = Emitter { program, records: String::new(), emitted: HashSet::new() };
    let mut names = HashSet::new();
    let mut wrappers = String::new();
    let mut workers = 0;
    let mut immediate: HashSet<_> = sync.iter().map(String::as_str).collect();
    for (i, f) in program.functions.iter().enumerate() {
        let name = &f.name;
        if let Some(x) = &program.explicit {
            if !x.fns[i].host_entry || !x.fns[i].is_pub {
                continue;
            }
        } else if f.pred || f.lemma || f.trusted() || crate::emit_common::is_spec_fn(name)
            || methods.contains(name.as_str())
        {
            continue;
        }
        let child = program.explicit.as_ref().map(|x| &x.fns[i].disp)
            .filter(|path| path.strip_prefix("crate::").is_some_and(|rest| rest.contains("::")));
        let public_name = source_path(child.unwrap_or(name));
        let js = js_name(public_name.rsplit("::").next().unwrap());
        let error = |detail: String| PruvError::new("codegen", f.line, f.col, "napi_glue",
            format!("cannot export {public_name} to Node-API: {detail}"), "use a supported checked Rust entry signature");
        let Some(header) = headers.get(name) else {
            return Err(error(format!("no checked public Rust header for ({}) -> {}", f.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(", "), f.ret)));
        };
        if js.is_empty() || !names.insert(js.clone()) {
            return Err(error(format!("ambiguous JS name {js:?}")));
        }
        let proc = f.effects.iter().any(|e| e == "proc");
        let inline = immediate.remove(public_name.as_ref());
        let sync_fs = inline && f.effects.iter().any(|e| e == "fs");
        if inline && (!(proc || sync_fs) || f.effects.iter().any(|e| !matches!(e.as_str(), "proc" | "fs" | "alloc"))) {
            return Err(error("--napi-sync requires proc or fs with no other effects except alloc".into()));
        }
        let worker = !inline && f.effects.iter().any(|e| e != "alloc");
        workers += usize::from(worker);
        wrappers.push_str(&emitter.wrapper(header, &js, worker, proc, sync_fs).map_err(|ty| error(format!("unsupported type {ty}")))?);
    }
    if emitter.emitted.contains("#process") && names.contains("ProcessHandle") {
        return Err(PruvError::new("codegen", 0, 0, "napi_glue",
            "ambiguous JS name ProcessHandle", "rename the entry that conflicts with the Process class"));
    }
    if let Some(name) = immediate.into_iter().min() {
        return Err(PruvError::new("codegen", 0, 0, "napi_glue",
            format!("--napi-sync: no exported entry named {name}"), "use the public Pruv function name"));
    }
    if workers != 0 {
        emitter.records.push_str(TASK);
        // A single closure fits directly in napi-rs's AsyncWork allocation.
        // Keep sharing the task implementation by result type across exports.
        emitter.records.push_str(if workers == 1 { "    use self::submit_job as submit;\n" } else { SHARED_SUBMIT });
    }
    Ok(format!("{PRELUDE}{}{wrappers}}}\n", emitter.records))
}

// Use the same checked entry and the same lazy element-length checks as Rust.
// A JS getter can run arbitrary code. Only fetch each index once, and never
// stream alongside a second argument (which might borrow mutable JS storage).
pub(crate) fn streams(
    program: &Program,
    lazy: &HashSet<(String, String)>,
) -> HashMap<String, String> {
    use crate::ast::{Expr, Stmt};
    use crate::foreign_shim::{walk_expr, walk_stmts, Node};

    // The first let below always consumes this iteration's element. After it,
    // a branch may finish the entry, but cannot skip or repeat a later read.
    fn scan_body(body: &[Stmt], result: bool) -> bool {
        body.iter().all(|s| match s {
            Stmt::Let(_) | Stmt::Assign(_) | Stmt::ExprStmt(_) => true,
            // Plain return values may encode a sentinel (e.g. an empty byte buffer).
            // For Result, require an explicit error rather than skipping checks on success.
            Stmt::Return(r) => !result || matches!(&r.value, Some(Expr::Ctor(c)) if c.name == "Err"),
            Stmt::If(i) => scan_body(&i.then, result) && scan_body(&i.els, result),
            _ => false,
        })
    }

    let mut candidates = HashMap::new();
    for f in &program.functions {
        let [p] = f.params.as_slice() else { continue };
        // Conversion can still fail on a later element. Do not expose effects
        // (for example, printing) before all argument checks have succeeded.
        if f.effects.iter().any(|effect| effect != "alloc") {
            continue;
        }
        let key = (f.name.clone(), p.name.clone());
        if p.ty != "vec<string>" || !lazy.contains(&key) || f.borrow_from.is_some() {
            continue;
        }
        let input = |e: &Expr| matches!(e, Expr::Var(v) if v.name == p.name);
        // Count every occurrence, including contracts and loop annotations.
        // Only len(input) and one executable vec_get(input, i) may mention it.
        let (mut uses, mut lengths) = (0, 0);
        let mut visit = |n: Node<'_>| {
            if let Node::Expr(e) = n {
                uses += usize::from(input(e));
                if matches!(e, Expr::Call(c) if c.name == "len" && c.args.first().is_some_and(input)) {
                    lengths += 1;
                }
            }
        };
        for e in f.requires.iter().chain(&f.ensures) {
            walk_expr(e, &mut visit);
        }
        walk_stmts(&f.body, &mut visit);
        if uses != lengths + 1 {
            continue;
        }
        // Simple statements, then a complete ascending range. The read's
        // temporary lives through its consuming call, never beyond the let.
        let Some(Stmt::If(i)) = f.body.iter().find(|s| !matches!(s, Stmt::Let(_) | Stmt::Assign(_) | Stmt::ExprStmt(_))) else { continue };
        let Some(w) = crate::check::for_loop_of(i) else { continue };
        let Some(head) = &w.for_head else { continue };
        let [Stmt::Let(lo), Stmt::Let(hi), Stmt::Let(_), Stmt::While(_)] = i.then.as_slice() else { continue };
        if head.slice || head.rev || !matches!(&lo.value, Expr::IntLit(n) if n.value == "0")
            || !matches!(&hi.value, Expr::Call(c) if c.name == "len" && c.args.first().is_some_and(input))
            || !scan_body(&w.body, f.ret == "result" || f.ret.starts_with("result<"))
        {
            continue;
        }
        let Some(Stmt::Let(first)) = w.body.first() else { continue };
        let Expr::Call(call) = &first.value else { continue };
        if first.ghost || first.borrowed || crate::intwidth::of(&first.ty).is_none()
            || (call.name != "len" && !program.functions.iter().any(|callee| callee.name == call.name))
        {
            continue;
        }
        if call.args.iter().any(|a| matches!(a, Expr::Call(get) if get.name == "vec_get"
            && get.ty.as_deref() == Some("str")
            && matches!(get.args.as_slice(), [v, Expr::Var(index)] if input(v) && index.name == head.var)))
        {
            candidates.insert(key.0, key.1);
        }
    }
    // Internal calls still pass native Vecs, including calls from other entries.
    if !candidates.is_empty() {
        let mut remove = |n: Node<'_>| {
            if let Node::Expr(Expr::Call(c)) = n {
                candidates.remove(&c.name);
            }
        };
        for f in &program.functions {
            walk_stmts(&f.body, &mut remove);
            for e in f.requires.iter().chain(&f.ensures) {
                walk_expr(e, &mut remove);
            }
        }
    }
    candidates
}

pub(crate) const STRINGS: &str = "&super::pruv_node::Strings<'_>";
const STREAM: &str = r#"
    pub struct Strings<'a>(Array<'a>);

    impl Strings<'_> {
        pub fn len(&self) -> usize { self.0.len() as usize }

        #[inline]
        pub fn read(&self, i: u32) -> String {
            match self.0.get::<String>(i) {
                Ok(Some(s)) => s,
                // Unwind to checked() without running the host's panic hook.
                _ => std::panic::resume_unwind(Box::new(format!(
                    "pruv: invalid representation: expected string at index {i}"))),
            }
        }
    }
"#;

// Env::spawn schedules a napi-rs Task on libuv. Only the active call occupies
// a worker. A queued promise adopts the next task's promise on the JS thread.
const TASK: &str = r#"
    use napi::{Env, JsValue, bindgen_prelude::{PromiseRaw, ToNapiValue, TypeName}};
    type Start = Box<dyn FnOnce(&Env) -> (bool, napi::Result<()>)>;
    type Queue = std::cell::RefCell<Option<std::collections::VecDeque<Start>>>;
    type Lane = &'static std::thread::LocalKey<Queue>;

    struct Job<F> {
        run: Option<F>,
        queue: Option<Lane>,
    }

    impl<T: Send + ToNapiValue + TypeName + 'static, F: FnOnce() -> napi::Result<T> + Send + 'static> napi::Task for Job<F> {
        type Output = T;
        type JsValue = T;
        fn compute(&mut self) -> napi::Result<T> { self.run.take().unwrap()() }
        fn resolve(&mut self, _: Env, value: T) -> napi::Result<T> { Ok(value) }
        fn finally(self, env: Env) -> napi::Result<()> {
            if let Some(q) = self.queue { advance(q, &env)?; }
            Ok(())
        }
    }

    fn advance(queue: Lane, env: &Env) -> napi::Result<()> {
        let mut result = Ok(());
        loop {
            let next = queue.with(|q| {
                let mut state = q.borrow_mut();
                let next = state.as_mut()?.pop_front();
                if next.is_none() { *state = None; }
                next
            });
            let Some(start) = next else { return result };
            // A failed submission has no finally callback. Keep draining even if
            // rejecting the deferred also failed. A started task owns the lane.
            let (started, settled) = start(env);
            result = result.and(settled);
            if started { return result; }
        }
    }

    fn submit_job<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let job = Job { run: Some(run), queue };
        if let Some(q) = queue {
            let busy = q.with(|q| {
                let mut state = q.borrow_mut();
                if state.is_some() { return true; }
                *state = Some(Default::default());
                false
            });
            if busy {
                let mut deferred = std::ptr::null_mut();
                let mut promise = std::ptr::null_mut();
                // Only the deferred handle survives this callback, in the JS
                // thread's FIFO. No JS references cross to the pool.
                napi::check_status!(unsafe { napi::sys::napi_create_promise(env.raw(), &mut deferred, &mut promise) })?;
                q.with(|q| q.borrow_mut().as_mut().unwrap().push_back(Box::new(move |env| {
                    match env.spawn(job) {
                        Ok(work) => {
                            let p = work.promise_object().value().value;
                            (true, napi::check_status!(unsafe { napi::sys::napi_resolve_deferred(env.raw(), deferred, p) }))
                        }
                        Err(e) => {
                            let rejected = unsafe { ToNapiValue::to_napi_value(env.raw(), e) }.and_then(|err| {
                                napi::check_status!(unsafe { napi::sys::napi_reject_deferred(env.raw(), deferred, err) })
                            });
                            (false, rejected)
                        }
                    }
                })));
                return Ok(PromiseRaw::new(env.raw(), promise));
            }
        }
        match env.spawn(job) {
            Ok(work) => Ok(work.promise_object()),
            Err(e) => {
                if let Some(q) = queue { advance(q, &env)?; }
                Err(e)
            }
        }
    }
"#;

const SHARED_SUBMIT: &str = r#"
    fn submit<T: Send + ToNapiValue + TypeName + 'static>(env: Env, queue: Option<Lane>,
        run: impl FnOnce() -> napi::Result<T> + Send + 'static) -> napi::Result<PromiseRaw<'static, T>> {
        let run: Box<dyn FnOnce() -> napi::Result<T> + Send> = Box::new(run);
        submit_job(env, queue, run)
    }
"#;

// Keep the native child and the Job private to the generated implementation.
pub(crate) fn process_access(has_loop: bool, direct: bool) -> String {
    if direct { return DIRECT_PROCESS.into(); }
    let start = if has_loop { "if !pruv_proc_start(q) { return Err(3); }" } else { "" };
    r#"
#[allow(non_camel_case_types, dead_code)]
pub(super) type pruv_NodeProcess = pruv_Process;
#[allow(dead_code)]
impl pruv_Process {
    pub(super) fn node_transfer(mut self) -> ::std::result::Result<Self, i64> {
        self.node_pid()?;
        // JS has no stream API. Close input, discard output and start any
        // deferred readers before publishing the handle.
        self.stdin = None;
        self.stdin_open = false;
        for q in [&mut self.outq, &mut self.errq].into_iter().flatten() {
            pruv_proc_discard(q);
            START_READER
        }
        Ok(self)
    }
    pub(super) fn node_pid(&self) -> ::std::result::Result<u32, i64> {
        self.child.as_ref().map(|c| c.id()).ok_or(self.error)
    }
    pub(super) fn node_poll(&mut self) -> ::std::io::Result<bool> {
        pruv_proc_poll(self)
    }
    pub(super) fn node_finish(self, kill: bool) -> ::std::result::Result<i64, i64> {
        pruv_proc_finish(self, kill)
    }
}
"#.replace("START_READER", start)
}

// A successful direct spawn has no streams, pending error or tree. Keep the
// fallback kill/reap guard until compute, including when JS loses the handle.
const DIRECT_PROCESS: &str = r#"
#[allow(non_camel_case_types, dead_code)]
pub(super) struct pruv_NodeProcess(::std::option::Option<::std::process::Child>);

#[allow(non_camel_case_types, dead_code)]
struct pruv_ProcessArgs { args: pruv_ArgStorage }

// Direct children have no streams. Keep the public state for contract
// observers and --foreign-checks all, without any queues or buffer owners.
#[allow(non_camel_case_types, dead_code)]
pub(crate) struct pruv_Process {
    child: pruv_NodeProcess,
    error: i64,
    stdin_open: bool,
    stdout_eof: bool,
    stderr_eof: bool,
    stdout_buf: [u8; 0],
    stderr_buf: [u8; 0],
}

#[inline(always)]
fn pruv_proc_spawn_direct(program: &str, args: &pruv_ProcessArgs, cwd: &str) -> pruv_Process {
    use ::std::process::Stdio;
    let (child, error) = match pruv_proc_command(program, args.args.iter(), cwd, &pruv_ArgStorage::EMPTY, &pruv_ArgStorage::EMPTY) {
        Err(code) => (None, code),
        Ok(mut cmd) => {
            cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            match cmd.spawn() {
                Ok(child) => (Some(child), 0),
                Err(_) => (None, 2),
            }
        }
    };
    pruv_Process { child: pruv_NodeProcess(child), error, stdin_open: false,
        stdout_eof: false, stderr_eof: false, stdout_buf: [], stderr_buf: [] }
}

#[allow(dead_code)]
fn pruv_proc_pid(p: &pruv_Process) -> i64 {
    p.child.0.as_ref().map_or(0, |c| c.id() as i64)
}

#[allow(dead_code)]
impl pruv_Process {
    pub(super) fn node_transfer(self) -> ::std::result::Result<pruv_NodeProcess, i64> {
        if self.error == 0 { Ok(self.child) } else { Err(self.error) }
    }
}

impl ::std::ops::Drop for pruv_NodeProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[allow(dead_code)]
impl pruv_NodeProcess {
    pub(super) fn node_pid(&self) -> ::std::result::Result<u32, i64> {
        Ok(self.0.as_ref().unwrap().id())
    }
    pub(super) fn node_poll(&mut self) -> ::std::io::Result<bool> {
        Ok(self.0.as_mut().unwrap().try_wait()?.is_some())
    }
    #[inline(always)]
    pub(super) fn node_finish(mut self, kill: bool) -> ::std::result::Result<i64, i64> {
        let mut child = self.0.take().unwrap();
        // As in pruv_proc_finish, tolerate an exit racing the kill, and
        // always reap. Report a failed kill before a failed wait.
        let failed = kill && !matches!(child.try_wait(), Ok(Some(_)))
            && child.kill().is_err() && !matches!(child.try_wait(), Ok(Some(_)));
        let status = child.wait();
        if failed { Err(6) } else { status.map(pruv_proc_status).map_err(|_| 5) }
    }
}
"#;

const PROCESS: &str = r#"
    #[napi]
    pub struct ProcessHandle {
        child: Option<super::pruv_impl::pruv_NodeProcess>,
    }

    // Share one async-work implementation. Wait resolves to a number and close to undefined.
    // The async work itself owns the child until compute takes it.
    type ProcessCompletion = napi::bindgen_prelude::Either<f64, ()>;
    struct ProcessTask { child: Option<super::pruv_impl::pruv_NodeProcess>, kill: bool }

    impl napi::Task for ProcessTask {
        type Output = i64;
        type JsValue = ProcessCompletion;
        fn compute(&mut self) -> napi::Result<i64> {
            self.child.take().unwrap().node_finish(self.kill).map_err(|e| {
                let op = if self.kill { "close" } else { "wait" };
                napi::Error::from_reason(format!("Process {op} error: {e}"))
            })
        }
        fn resolve(&mut self, _: napi::Env, code: i64) -> napi::Result<ProcessCompletion> {
            Ok(if self.kill { ProcessCompletion::B(()) } else { ProcessCompletion::A(code as f64) })
        }
    }

    fn closed() -> napi::Error {
        napi::Error::new(napi::Status::InvalidArg, "Process handle is closed")
    }

    impl ProcessHandle {
        // Keep submission and its error paths shared between both napi callbacks.
        #[inline(never)]
        fn finish(&mut self, env: napi::Env, kill: bool) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            let child = self.child.take().ok_or_else(closed)?;
            let task = ProcessTask { child: Some(child), kill };
            Ok(env.spawn(task)?.promise_object())
        }
    }

    #[napi]
    impl ProcessHandle {
        #[napi]
        pub fn pid(&self) -> napi::Result<u32> {
            self.child.as_ref().ok_or_else(closed)?.node_pid().map_err(|_| closed())
        }

        #[napi]
        pub fn poll(&mut self) -> napi::Result<bool> {
            self.child.as_mut().ok_or_else(closed)?.node_poll()
                .map_err(|e| napi::Error::from_reason(e.to_string()))
        }

        // Each wait owns its child and bypasses the per-entry submission queue.
        #[napi(ts_return_type = "Promise<number>")]
        pub fn wait(&mut self, env: napi::Env) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            self.finish(env, false)
        }

        #[napi(ts_return_type = "Promise<void>")]
        pub fn close(&mut self, env: napi::Env) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, ProcessCompletion>> {
            self.finish(env, true)
        }
    }
"#;
