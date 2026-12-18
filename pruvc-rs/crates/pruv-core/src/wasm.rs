//! WASMOUT: the wasm32 output mode of the Rust-source backend (`--wasm-glue PATH.mjs`).
//!
//! The generated Rust source gets a `pruv_wasm` module (compiled only for `target_arch = "wasm32"`) with one
//! `extern "C"` wrapper per public entry, plus allocator and panic-message exports; the JS glue module calls them.
//! Entries are read from the generated headers (`pub fn NAME(..) -> R {` at column 0), so a wrapper always matches
//! the exact Rust signature the backend emitted. Entries whose types have no wasm mapping are listed in the glue
//! as skipped.
//!
//! Boundary types: `i64` (JS BigInt or safe-integer Number in, BigInt out), `f64`, `bool`, `str` (UTF-8), `[u8]`,
//! `[u16]` (a JS string crosses as its UTF-16 code units, one copy, no transcoding), `[i64]`, `[f64]`, borrowed
//! or owned (`take`), and the same as results. Every buffer the glue allocates or receives is freed in the same
//! call; a failed call (a violated `requires`, out of memory) throws an Error with the Pruv panic message and the
//! glue replaces the instance, so nothing from it stays allocated.

use crate::ast::Program;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Elem {
    U8,
    U16,
    I64,
    F64,
}

impl Elem {
    fn parse(s: &str) -> Option<Elem> {
        match s {
            "u8" => Some(Elem::U8),
            "u16" => Some(Elem::U16),
            "i64" => Some(Elem::I64),
            "f64" => Some(Elem::F64),
            _ => None,
        }
    }
    fn rust(self) -> &'static str {
        match self {
            Elem::U8 => "u8",
            Elem::U16 => "u16",
            Elem::I64 => "i64",
            Elem::F64 => "f64",
        }
    }
    fn size(self) -> usize {
        match self {
            Elem::U8 => 1,
            Elem::U16 => 2,
            Elem::I64 | Elem::F64 => 8,
        }
    }
    fn js_array(self) -> &'static str {
        match self {
            Elem::U8 => "Uint8Array",
            Elem::U16 => "Uint16Array",
            Elem::I64 => "BigInt64Array",
            Elem::F64 => "Float64Array",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    I64,
    F64,
    Bool,
    /// `&str` (borrowed) or `String` (owned)
    Str {
        owned: bool,
    },
    /// `&[T]` (borrowed) or `Vec<T>` (owned)
    Arr {
        elem: Elem,
        owned: bool,
    },
}

/// One Rust type of a generated header, lifetimes removed.
fn parse_ty(t: &str) -> Option<Ty> {
    let t = t.trim().replace("&'static ", "&").replace("&'a ", "&");
    let t = t.as_str();
    match t {
        "i64" => return Some(Ty::I64),
        "f64" => return Some(Ty::F64),
        "bool" => return Some(Ty::Bool),
        "&str" => return Some(Ty::Str { owned: false }),
        "::std::string::String" | "String" => return Some(Ty::Str { owned: true }),
        _ => {}
    }
    if let Some(e) = t.strip_prefix("&[").and_then(|r| r.strip_suffix(']')) {
        return Elem::parse(e).map(|elem| Ty::Arr { elem, owned: false });
    }
    let v = t
        .strip_prefix("::std::vec::Vec<")
        .or_else(|| t.strip_prefix("Vec<"));
    if let Some(e) = v.and_then(|r| r.strip_suffix('>')) {
        return Elem::parse(e).map(|elem| Ty::Arr { elem, owned: true });
    }
    None
}

/// Splits `a: T, b: U<V, W>` at the top-level commas.
pub(crate) fn split_params(ps: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in ps.char_indices() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(ps[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    if !ps[start..].trim().is_empty() {
        out.push(ps[start..].trim());
    }
    out
}

/// A public entry as the backend emitted it: name, parameters (name, Rust type text), result type text ("" = unit).
pub(crate) struct Header {
    pub(crate) name: String,
    pub(crate) params: Vec<(String, String)>,
    pub(crate) ret: String,
}

pub(crate) fn parse_header(line: &str) -> Option<Header> {
    let rest = line.strip_prefix("pub fn ")?;
    let name_end = rest.find(['(', '<'])?;
    let name = rest[..name_end].to_string();
    let open = rest.find('(')?;
    // the parameter list ends at the matching parenthesis
    let mut depth = 0i32;
    let mut close = None;
    for (i, c) in rest[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let tail = rest[close + 1..].trim();
    let tail = tail.strip_suffix('{')?.trim();
    let ret = match tail.strip_prefix("->") {
        Some(r) => r.trim().to_string(),
        None if tail.is_empty() => String::new(),
        None => return None,
    };
    let mut params = Vec::new();
    for p in split_params(&rest[open + 1..close]) {
        let (n, t) = p.split_once(':')?;
        let n = n.trim().trim_start_matches("mut ").trim();
        params.push((n.to_string(), t.trim().to_string()));
    }
    Some(Header { name, params, ret })
}

/// Names the glue itself exports, plus `then` (a module namespace with a `then` export is treated as a thenable by
/// `await import(...)`, which would call the entry before init); an entry with one of them cannot be exported.
const GLUE_NAMES: &[&str] = &["init", "initSync", "memoryBytes", "then"];

/// An export name the glue can write (`export { pruv_NAME as NAME }` accepts reserved words; parameters are `a<i>`).
fn js_ident_ok(n: &str) -> bool {
    !n.is_empty()
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && !n.starts_with(|c: char| c.is_ascii_digit())
}

const RUST_PRELUDE: &str = r##"
#[cfg(target_arch = "wasm32")]
#[allow(dead_code, non_snake_case, unused_unsafe, clippy::all)]
pub mod pruv_wasm {
    //! WASMOUT: extern "C" wrappers for the JS glue (generated by pruvc --wasm-glue). The exports trust their caller:
    //! pointers come from pruv_alloc with the same size and alignment, and str bytes are UTF-8 (TextEncoder output).
    use ::core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static RET_LEN: AtomicUsize = AtomicUsize::new(0);
    static RET_CAP: AtomicUsize = AtomicUsize::new(0);
    static PANIC: ::std::sync::Mutex<::std::string::String> = ::std::sync::Mutex::new(::std::string::String::new());

    /// Records the panic message (a violated requires, an allocation failure) so the glue can throw it after the trap.
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_init() {
        ::std::panic::set_hook(::std::boxed::Box::new(|info| {
            let p = info.payload();
            let msg = match (p.downcast_ref::<&str>(), p.downcast_ref::<::std::string::String>()) {
                (Some(s), _) => (*s).to_string(),
                (None, Some(s)) => s.clone(),
                (None, None) => info.to_string(),
            };
            if let Ok(mut m) = PANIC.lock() {
                *m = msg;
            }
        }));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_panic_ptr() -> *const u8 {
        PANIC.lock().map_or(::core::ptr::null(), |m| m.as_ptr())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_panic_len() -> usize {
        PANIC.lock().map_or(0, |m| m.len())
    }
    /// size 0 returns a dangling pointer aligned to `align` (never freed).
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_alloc(size: usize, align: usize) -> *mut u8 {
        if size == 0 {
            return align as *mut u8;
        }
        let layout = match ::std::alloc::Layout::from_size_align(size, align) {
            Ok(l) => l,
            Err(_) => panic!("pruv wasm: invalid allocation of {} bytes", size),
        };
        let p = unsafe { ::std::alloc::alloc(layout) };
        if p.is_null() {
            ::std::alloc::handle_alloc_error(layout);
        }
        p
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn pruv_free(p: *mut u8, size: usize, align: usize) {
        if size != 0 {
            unsafe { ::std::alloc::dealloc(p, ::std::alloc::Layout::from_size_align_unchecked(size, align)) }
        }
    }
    /// Length and capacity (elements) of the last vector or string result.
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_ret_len() -> usize {
        RET_LEN.load(Relaxed)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pruv_ret_cap() -> usize {
        RET_CAP.load(Relaxed)
    }
    #[inline]
    fn out_vec<T: Clone, V: Into<::std::vec::Vec<T>>>(v: V) -> *mut T {
        let mut v = ::core::mem::ManuallyDrop::new(v.into());
        RET_LEN.store(v.len(), Relaxed);
        RET_CAP.store(v.capacity(), Relaxed);
        v.as_mut_ptr()
    }
    #[inline]
    fn out_str<S: Into<::std::string::String>>(s: S) -> *mut u8 {
        out_vec(s.into().into_bytes())
    }
"##;

/// The Rust module appended to the generated source and the JS glue text. `wasm_file` is the file name the glue
/// loads by default (next to the glue module); `source` is the input file name for the header comment.
pub fn wasm_glue(
    rs_text: &str,
    prog: &Program,
    source: &str,
    wasm_file: &str,
) -> Result<(String, String), String> {
    // Host entries: explicit mode marks them; a legacy program's public functions are all at the root.
    let entry_names: std::collections::HashSet<&str> = match &prog.explicit {
        Some(x) => prog
            .functions
            .iter()
            .zip(&x.fns)
            .filter(|(_, m)| m.is_pub && m.host_entry)
            .map(|(f, _)| f.name.as_str())
            .collect(),
        None => prog
            .functions
            .iter()
            .filter(|f| !f.pred && !f.lemma && !f.trusted())
            .map(|f| f.name.as_str())
            .collect(),
    };
    let mut rs = String::from(RUST_PRELUDE);
    let mut js_fns = String::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut exported: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in rs_text.lines() {
        let Some(h) = parse_header(line) else {
            continue;
        };
        if !entry_names.contains(h.name.as_str()) || !seen.insert(h.name.clone()) {
            continue;
        }
        // the lexer renames the contextual identifier `ref`; the glue exports it under its Pruv name
        let pname = if h.name == crate::lexer::REF_IDENT {
            "ref".to_string()
        } else {
            h.name.clone()
        };
        if GLUE_NAMES.contains(&pname.as_str()) || !js_ident_ok(&pname) {
            return Err(format!(
                "--wasm-glue: entry name '{pname}' cannot be exported by the JS glue"
            ));
        }
        let mut params = Vec::new();
        let mut bad = None;
        for (n, t) in &h.params {
            match parse_ty(t) {
                Some(ty) => params.push((n.clone(), ty)),
                None => {
                    bad = Some(format!("parameter {n}: {t}"));
                    break;
                }
            }
        }
        let ret = if h.ret.is_empty() {
            None
        } else {
            match parse_ty(&h.ret) {
                Some(t) => Some(t),
                None => {
                    bad.get_or_insert(format!("result {}", h.ret));
                    None
                }
            }
        };
        if let Some(b) = bad {
            skipped.push(format!("{} ({b})", h.name));
            continue;
        }
        rs.push_str(&rust_wrapper(&pname, &h.name, &params, ret));
        js_fns.push_str(&js_wrapper(&pname, &params, ret));
        exported.push(pname);
    }
    // an explicit host entry without a `pub fn` header (e.g. raw_entries "crate" emits `pub(crate) fn`) cannot be
    // wrapped: refuse instead of leaving it out of the glue
    if prog.explicit.is_some() {
        let mut missing: Vec<&str> = entry_names
            .iter()
            .copied()
            .filter(|n| !seen.contains(*n))
            .collect();
        if !missing.is_empty() {
            missing.sort_unstable();
            return Err(format!(
                "--wasm-glue: host entries without a public Rust function: {}",
                missing.join(", ")
            ));
        }
    }
    rs.push_str("}\n");
    let js = js_module(source, wasm_file, &exported, &skipped, &js_fns);
    Ok((rs, js))
}

fn rust_wrapper(name: &str, rust_name: &str, params: &[(String, Ty)], ret: Option<Ty>) -> String {
    let mut sig = Vec::new();
    let mut pre = Vec::new();
    let mut args = Vec::new();
    for (i, (_, ty)) in params.iter().enumerate() {
        let a = format!("a{i}");
        match ty {
            Ty::I64 => sig.push(format!("{a}: i64")),
            Ty::F64 => sig.push(format!("{a}: f64")),
            Ty::Bool => {
                sig.push(format!("{a}: u32"));
                pre.push(format!("let {a} = {a} != 0;"));
            }
            Ty::Str { owned: false } => {
                sig.push(format!("{a}: *const u8, {a}_n: usize"));
                pre.push(format!(
                    "let {a} = unsafe {{ ::core::str::from_utf8_unchecked(::core::slice::from_raw_parts({a}, {a}_n)) }};"
                ));
            }
            Ty::Str { owned: true } => {
                sig.push(format!("{a}: *mut u8, {a}_n: usize, {a}_c: usize"));
                pre.push(format!(
                    "let {a} = unsafe {{ ::std::string::String::from_utf8_unchecked(::std::vec::Vec::from_raw_parts({a}, {a}_n, {a}_c)) }};"
                ));
            }
            Ty::Arr { elem, owned: false } => {
                let e = elem.rust();
                sig.push(format!("{a}: *const {e}, {a}_n: usize"));
                pre.push(format!(
                    "let {a} = unsafe {{ ::core::slice::from_raw_parts({a}, {a}_n) }};"
                ));
            }
            Ty::Arr { elem, owned: true } => {
                let e = elem.rust();
                sig.push(format!("{a}: *mut {e}, {a}_n: usize, {a}_c: usize"));
                pre.push(format!(
                    "let {a} = unsafe {{ ::std::vec::Vec::from_raw_parts({a}, {a}_n, {a}_c) }};"
                ));
            }
        }
        args.push(a);
    }
    let (rty, wrap) = match ret {
        None => (String::new(), "r".to_string()),
        Some(Ty::I64) => (" -> i64".into(), "r".into()),
        Some(Ty::F64) => (" -> f64".into(), "r".into()),
        Some(Ty::Bool) => (" -> u32".into(), "r as u32".into()),
        Some(Ty::Str { .. }) => (" -> *mut u8".into(), "out_str(r)".into()),
        Some(Ty::Arr { elem, .. }) => (format!(" -> *mut {}", elem.rust()), "out_vec(r)".into()),
    };
    let mut s = String::new();
    s.push_str("    #[unsafe(no_mangle)]\n");
    s.push_str(&format!(
        "    pub unsafe extern \"C\" fn pruv_w_{name}({}){rty} {{\n",
        sig.join(", ")
    ));
    for p in &pre {
        s.push_str(&format!("        {p}\n"));
    }
    s.push_str(&format!(
        "        let r = super::{rust_name}({});\n",
        args.join(", ")
    ));
    s.push_str(&format!("        {wrap}\n    }}\n"));
    s
}

fn js_wrapper(name: &str, params: &[(String, Ty)], ret: Option<Ty>) -> String {
    let mut s = String::new();
    let ps: Vec<String> = (0..params.len()).map(|i| format!("a{i}")).collect();
    let doc: Vec<String> = params
        .iter()
        .map(|(n, t)| format!("{n}: {}", js_doc(*t)))
        .collect();
    s.push_str(&format!(
        "/** {name}({}){} */\nfunction pruv_{name}({}) {{\n",
        doc.join(", "),
        ret.map_or(String::new(), |t| format!(" -> {}", js_doc(t))),
        ps.join(", ")
    ));
    // phase 1: check and convert every argument (no allocation yet, so a bad argument leaks nothing)
    for (i, (n, ty)) in params.iter().enumerate() {
        let a = format!("a{i}");
        let n = js_str(n);
        let line = match ty {
            Ty::I64 => format!("  {a} = toI64({a}, {n});"),
            Ty::F64 => format!("  {a} = toF64({a}, {n});"),
            Ty::Bool => format!("  {a} = toBool({a}, {n});"),
            Ty::Str { .. } => format!("  toStr({a}, {n});"),
            Ty::Arr { elem: Elem::U8, .. } => format!("  {a} = toU8({a}, {n});"),
            Ty::Arr {
                elem: Elem::U16, ..
            } => format!("  {a} = toU16({a}, {n});"),
            Ty::Arr {
                elem: Elem::I64, ..
            } => format!("  {a} = toI64s({a}, {n});"),
            Ty::Arr {
                elem: Elem::F64, ..
            } => format!("  {a} = toF64s({a}, {n});"),
        };
        s.push_str(&line);
        s.push('\n');
    }
    s.push_str("  const w = exportsOrThrow();\n  try {\n");
    // phase 2: copy the arguments into wasm memory; borrowed buffers are freed after the call, owned ones by Rust
    let mut call = Vec::new();
    let mut frees = Vec::new();
    for (i, (_, ty)) in params.iter().enumerate() {
        let a = format!("a{i}");
        match ty {
            Ty::I64 | Ty::F64 => call.push(a),
            Ty::Bool => call.push(format!("{a} ? 1 : 0")),
            Ty::Str { owned } => {
                s.push_str(&format!("    const [{a}p, {a}n, {a}c] = putStr(w, {a});\n"));
                if *owned {
                    call.push(format!("{a}p, {a}n, {a}c"));
                } else {
                    call.push(format!("{a}p, {a}n"));
                    frees.push(format!("w.pruv_free({a}p, {a}c, 1);"));
                }
            }
            Ty::Arr { elem, owned } => {
                let size = elem.size();
                let put = if *elem == Elem::U16 {
                    "putU16"
                } else {
                    "putArr"
                };
                let extra = if *elem == Elem::U16 {
                    String::new()
                } else {
                    format!(", {}, {size}", elem.js_array())
                };
                s.push_str(&format!("    const {a}p = {put}(w, {a}{extra});\n"));
                if *owned {
                    call.push(format!("{a}p, {a}.length, {a}.length"));
                } else {
                    call.push(format!("{a}p, {a}.length"));
                    frees.push(format!("w.pruv_free({a}p, {a}.length * {size}, {size});"));
                }
            }
        }
    }
    s.push_str(&format!(
        "    const r = w.pruv_w_{name}({});\n",
        call.join(", ")
    ));
    for f in &frees {
        s.push_str(&format!("    {f}\n"));
    }
    let out = match ret {
        None => "    return undefined;".to_string(),
        Some(Ty::I64) | Some(Ty::F64) => "    return r;".to_string(),
        Some(Ty::Bool) => "    return r !== 0;".to_string(),
        Some(Ty::Str { .. }) => "    return takeStr(w, r);".to_string(),
        Some(Ty::Arr { elem, .. }) => format!(
            "    return takeArr(w, r, {}, {});",
            elem.js_array(),
            elem.size()
        ),
    };
    s.push_str(&out);
    s.push_str("\n  } catch (e) {\n    throw failed(w, e);\n  }\n}\n\n");
    s
}

fn js_doc(t: Ty) -> &'static str {
    match t {
        Ty::I64 => "bigint",
        Ty::F64 => "number",
        Ty::Bool => "boolean",
        Ty::Str { .. } => "string",
        Ty::Arr { elem: Elem::U8, .. } => "Uint8Array",
        Ty::Arr {
            elem: Elem::U16, ..
        } => "Uint16Array|string",
        Ty::Arr {
            elem: Elem::I64, ..
        } => "BigInt64Array",
        Ty::Arr {
            elem: Elem::F64, ..
        } => "Float64Array",
    }
}

/// Text for a `//` comment: line terminators and other controls are written as escapes.
fn comment_safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || c == '\u{2028}' || c == '\u{2029}' {
                c.escape_unicode().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// Percent-encodes everything but RFC 3986 unreserved characters (UTF-8 bytes).
fn url_segment(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn js_str(s: &str) -> String {
    let mut o = String::from("'");
    for c in s.chars() {
        match c {
            '\'' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            c if c.is_ascii_graphic() || c == ' ' => o.push(c),
            c => o.push_str(&format!("\\u{{{:x}}}", c as u32)),
        }
    }
    o.push('\'');
    o
}

const JS_RUNTIME: &str = r##"let mod = null;
let W = null;
let restarting = null;
let generation = 0;
const enc = new TextEncoder();
const dec = new TextDecoder('utf-8', { ignoreBOM: true });
// Node's Buffer copies a string's UTF-16 units as they are (lone surrogates kept) about 40x faster than a charCodeAt loop.
const NodeBuffer = typeof globalThis.Buffer === 'function' && typeof globalThis.Buffer.from === 'function' ? globalThis.Buffer : null;

function start(m, instance) {
  generation++;
  mod = m;
  W = instance.exports;
  W.pruv_init();
}

/** Loads the module. source: a URL or path string (fetched), a Response, bytes, or a WebAssembly.Module;
 *  default: the .wasm file next to this module. */
export async function init(source = new URL(WASM_FILE, import.meta.url)) {
  if (typeof source === 'string' || source instanceof URL) source = fetch(source);
  if (source && typeof source.then === 'function') source = await source;
  if (typeof Response !== 'undefined' && source instanceof Response) {
    if (!source.ok) throw new Error(`pruv wasm: fetch failed with ${source.status}`);
    source = await source.arrayBuffer();
  }
  const m = source instanceof WebAssembly.Module ? source : await WebAssembly.compile(source);
  start(m, await WebAssembly.instantiate(m, {}));
}

/** Synchronous init from bytes or a WebAssembly.Module (browsers may refuse large synchronous compiles on the main thread). */
export function initSync(source) {
  const m = source instanceof WebAssembly.Module ? source : new WebAssembly.Module(source);
  start(m, new WebAssembly.Instance(m, {}));
}

/** Current size of the wasm linear memory in bytes. */
export function memoryBytes() {
  return exportsOrThrow().memory.buffer.byteLength;
}

function exportsOrThrow() {
  if (W === null) {
    throw new Error(restarting ? 'pruv wasm: the instance is restarting after a failed call; await init() or retry later'
      : 'pruv wasm: call init() first');
  }
  return W;
}

/** A call failed inside wasm (a violated requires, out of memory): read the panic message, then replace the
 *  instance so the failed call's allocations and state are dropped. */
function failed(w, e) {
  let msg = '';
  try {
    const n = w.pruv_panic_len();
    if (n > 0) msg = dec.decode(new Uint8Array(w.memory.buffer, w.pruv_panic_ptr() >>> 0, n >>> 0));
  } catch {}
  if (W === w) {
    W = null;
    const m = mod;
    try {
      start(m, new WebAssembly.Instance(m, {}));
    } catch {
      // a newer init() / initSync() that finishes first wins; this restart then leaves it in place
      const g = generation;
      const r = WebAssembly.instantiate(m, {}).then(
        i => { if (generation === g) start(m, i); },
        () => {},
      ).finally(() => { if (restarting === r) restarting = null; });
      restarting = r;
    }
  }
  return new Error(msg || `pruv wasm: ${e && e.message ? e.message : e}`, { cause: e });
}

function toI64(x, n) {
  if (typeof x === 'number') {
    if (!Number.isSafeInteger(x)) throw new RangeError(`${n}: expected a safe integer or a bigint`);
    return BigInt(x);
  }
  if (typeof x !== 'bigint') throw new TypeError(`${n}: expected a bigint or an integer number`);
  if (BigInt.asIntN(64, x) !== x) throw new RangeError(`${n}: out of the i64 range`);
  return x;
}
function toF64(x, n) {
  if (typeof x !== 'number') throw new TypeError(`${n}: expected a number`);
  return x;
}
function toBool(x, n) {
  if (typeof x !== 'boolean') throw new TypeError(`${n}: expected a boolean`);
  return x;
}
function toStr(x, n) {
  if (typeof x !== 'string') throw new TypeError(`${n}: expected a string`);
}
/** Typed arrays and buffers are checked by their built-in tag (so ones from another realm pass) and re-viewed with
 *  the length read once: the copy, the call and the free all use it, even if a growable buffer changes meanwhile.
 *  A view on a detached buffer throws here, before anything is allocated. */
const tagOf = Object.prototype.toString;
function view(x, T, tags) {
  const t = tagOf.call(x);
  if (!tags.includes(t)) return null;
  if (t === '[object ArrayBuffer]' || t === '[object SharedArrayBuffer]') return new T(x, 0, Math.floor(x.byteLength / T.BYTES_PER_ELEMENT));
  return new T(x.buffer, x.byteOffset, x.length);
}
function toU8(x, n) {
  const v = view(x, Uint8Array, ['[object Uint8Array]', '[object Uint8ClampedArray]', '[object ArrayBuffer]', '[object SharedArrayBuffer]']);
  if (v === null) throw new TypeError(`${n}: expected a Uint8Array`);
  return v;
}
function toU16(x, n) {
  if (typeof x === 'string') return x;
  const v = view(x, Uint16Array, ['[object Uint16Array]']);
  if (v === null) throw new TypeError(`${n}: expected a string or a Uint16Array`);
  return v;
}
function toI64s(x, n) {
  const v = view(x, BigInt64Array, ['[object BigInt64Array]']);
  if (v !== null) return v;
  if (Array.isArray(x)) return BigInt64Array.from(x, (v, i) => toI64(v, `${n}[${i}]`));
  throw new TypeError(`${n}: expected a BigInt64Array or an array of integers`);
}
function toF64s(x, n) {
  const v = view(x, Float64Array, ['[object Float64Array]']);
  if (v !== null) return v;
  if (Array.isArray(x)) return Float64Array.from(x, (v, i) => toF64(v, `${n}[${i}]`));
  throw new TypeError(`${n}: expected a Float64Array or an array of numbers`);
}

/** UTF-8 straight into wasm memory (lone surrogates become U+FFFD, as TextEncoder does). [ptr, bytes, capacity] */
function putStr(w, s) {
  const cap = s.length * 3;
  const p = w.pruv_alloc(cap, 1) >>> 0;
  const n = cap === 0 ? 0 : enc.encodeInto(s, new Uint8Array(w.memory.buffer, p, cap)).written;
  return [p, n, cap];
}
/** A string crosses as its UTF-16 code units (lone surrogates as they are). */
function putU16(w, x) {
  const n = x.length;
  const p = w.pruv_alloc(n * 2, 2) >>> 0;
  if (typeof x === 'string') {
    if (NodeBuffer !== null && n >= 64) {
      NodeBuffer.from(w.memory.buffer, p, n * 2).write(x, 0, 'utf16le');
    } else {
      const v = new Uint16Array(w.memory.buffer, p, n);
      for (let i = 0; i < n; i++) v[i] = x.charCodeAt(i);
    }
  } else {
    new Uint16Array(w.memory.buffer, p, n).set(x);
  }
  return p;
}
function putArr(w, x, T, size) {
  const p = w.pruv_alloc(x.length * size, size) >>> 0;
  new T(w.memory.buffer, p, x.length).set(x);
  return p;
}
function takeArr(w, p, T, size) {
  p >>>= 0;
  const n = w.pruv_ret_len() >>> 0;
  const c = w.pruv_ret_cap() >>> 0;
  const out = new T(w.memory.buffer, p, n).slice();
  w.pruv_free(p, c * size, size);
  return out;
}
function takeStr(w, p) {
  p >>>= 0;
  const n = w.pruv_ret_len() >>> 0;
  const c = w.pruv_ret_cap() >>> 0;
  const out = n === 0 ? '' : dec.decode(new Uint8Array(w.memory.buffer, p, n));
  w.pruv_free(p, c, 1);
  return out;
}

"##;

fn js_module(
    source: &str,
    wasm_file: &str,
    exported: &[String],
    skipped: &[String],
    fns: &str,
) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "// Generated by pruvc --wasm-glue from {}. Do not edit.\n",
        comment_safe(source)
    ));
    s.push_str(&format!(
        "// Exports: {}\n",
        if exported.is_empty() {
            "(none)".to_string()
        } else {
            exported.join(", ")
        }
    ));
    for k in skipped {
        s.push_str(&format!("// Not exported (no wasm mapping): {k}\n"));
    }
    // a relative URL: the file name as one percent-encoded path segment (`#`, `?`, `%` are not URL syntax here)
    s.push_str(&format!(
        "const WASM_FILE = {};\n",
        js_str(&url_segment(wasm_file))
    ));
    s.push_str(JS_RUNTIME);
    s.push_str(fns);
    // export by name through a local binding, so an entry may be named like a JS reserved word (`class`)
    let list: Vec<String> = exported
        .iter()
        .map(|n| format!("pruv_{n} as {n}"))
        .collect();
    s.push_str(&format!("export {{ {} }};\n", list.join(", ")));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        let h = parse_header("pub fn split_bounds(s: &[u16], max: i64) -> ::std::vec::Vec<i64> {")
            .unwrap();
        assert_eq!(h.name, "split_bounds");
        assert_eq!(
            h.params,
            vec![("s".into(), "&[u16]".into()), ("max".into(), "i64".into())]
        );
        assert_eq!(
            parse_ty(&h.ret),
            Some(Ty::Arr {
                elem: Elem::I64,
                owned: true
            })
        );
        let h = parse_header("pub fn f<'a>(s: &'a str) -> &'a str {").unwrap();
        assert_eq!(parse_ty(&h.params[0].1), Some(Ty::Str { owned: false }));
        assert_eq!(parse_ty(&h.ret), Some(Ty::Str { owned: false }));
        let h = parse_header("pub fn g(mut v: ::std::vec::Vec<u8>) {").unwrap();
        assert_eq!(h.params[0].0, "v");
        assert_eq!(h.ret, "");
        assert_eq!(parse_ty("::std::option::Option<i64>"), None);
        assert_eq!(parse_ty("&[bool]"), None);
        assert!(parse_header("pub(crate) fn h() {").is_none());
    }

    #[test]
    fn names_in_text() {
        assert_eq!(url_segment("a#b c.wasm"), "a%23b%20c.wasm");
        assert_eq!(url_segment("é.wasm"), "%C3%A9.wasm");
        assert_eq!(comment_safe("a\nb\u{2028}c"), "a\\u{a}b\\u{2028}c");
    }
}
