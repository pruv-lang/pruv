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
        if n.fract() != 0.0 || n < lo || n > hi {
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

    fn wrapper(&mut self, h: &Header, js: &str) -> Result<String, String> {
        let mut params = Vec::new();
        let mut args = Vec::new();
        let mut bindings = String::new();
        for (i, (_, raw)) in h.params.iter().enumerate() {
            let ty = normalize(raw);
            let n = format!("a{i}");
            let m = self.map(ty.trim_start_matches('&'), &n, true)?;
            params.push(format!("{n}: {}", m.js));
            if m.expr != n {
                writeln!(bindings, "        let {n} = {};", m.expr).unwrap();
            }
            args.push(if ty.starts_with('&') { format!("&{n}") } else { n });
        }
        let ret = normalize(&h.ret);
        let (ty, unwrap) = match ret.strip_prefix("Result<").and_then(|s| s.strip_suffix('>')) {
            Some(parts) => (split_params(parts)[0], r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#),
            None => (ret.as_str(), ""),
        };
        let m = self.map(ty, "answer", false)?;
        let name = &h.name;
        Ok(format!("    #[napi(js_name = {js:?})]\n    pub fn export_{name}({}) -> napi::Result<{}> {{\n{bindings}        let answer = checked(|| super::pruv_impl::{name}({}))?{unwrap};\n        Ok({})\n    }}\n", params.join(", "), m.js, args.join(", "), m.expr))
    }
}

fn normalize(ty: &str) -> String {
    ty.replace("&'a ", "&").replace("&'static ", "&")
        .replace("::std::vec::", "")
        .replace("::std::option::", "").replace("::std::result::", "")
}

pub fn glue(rs: &str, program: &Program) -> Result<String, PruvError> {
    let headers: HashMap<_, _> = rs.lines().filter_map(parse_header).map(|h| (h.name.clone(), h)).collect();
    // Legacy impl members are lowered into functions, then moved back into impl blocks.
    let methods: HashSet<_> = program.methods.iter().map(|m| m.func.as_str()).collect();
    let mut emitter = Emitter { program, records: String::new(), emitted: HashSet::new() };
    let mut names = HashSet::new();
    let mut wrappers = String::new();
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
        let error = |detail: String| PruvError::new("codegen", f.line, f.col, "napi_glue",
            format!("cannot export {name} to Node-API: {detail}"), "use a supported checked Rust entry signature");
        let Some(header) = headers.get(name) else {
            return Err(error(format!("no checked public Rust header for ({}) -> {}", f.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(", "), f.ret)));
        };
        let js = js_name(name);
        if js.is_empty() || !names.insert(js.clone()) {
            return Err(error(format!("ambiguous JS name {js:?}")));
        }
        wrappers.push_str(&emitter.wrapper(header, &js).map_err(|ty| error(format!("unsupported type {ty}")))?);
    }
    Ok(format!("{PRELUDE}{}{wrappers}}}\n", emitter.records))
}
