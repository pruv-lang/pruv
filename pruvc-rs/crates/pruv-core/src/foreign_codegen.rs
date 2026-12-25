//! G6 (docs/G6_SPEC.md section 12; counterpart of pruvc/foreign_codegen.py): Rust-source boundary helpers for the
//! standard catalog and for `trusted rust fn` declarations, the three check modes, and the `<out>.foreign.json` manifest.
//!
//! ForeignGen is owned by a codegen Gen (only created for a program that uses G6). Helpers are private Rust functions
//! named `pruv_g6_<op>__<enc>[__<enc>]` (catalog instance; <enc> = gtype::encode of each concrete, un-lowered type
//! argument), `pruv_g6_map_updated__<enc>__<enc>` (contract scan) and `NAME` (the helper of `trusted rust fn NAME`),
//! and are emitted once each, in first-use order, in front of the Pruv functions.
//!
//! The trusted-helper body needs the contract generator (`Gen::c`), so it lives in codegen.rs; this module only owns the
//! item table, text skeletons, manifest and short literal lowering for process arguments copied by proc_args_push.

use crate::ast::{Expr, Program};
use crate::codegen::{fmt_underscore, ALLOW_G6};
use crate::emit_common::{rstr, rty_g, show, try_conv_g, try_cty_g};
use crate::gtype::{encode, format_type, mk_option, GType};
use crate::modules::safe_type_cow;
use std::collections::{BTreeMap, BTreeSet, HashSet};

// ProcessArgs copies the argument during this call, so its temporary need
// not outlive the statement. Preserve the byte order on big-endian targets.
pub(crate) fn short_process_arg(expr: &Expr, cost: bool) -> Option<String> {
    let Expr::StrLit(lit) = expr else { return None };
    let len = lit.value.len();
    if cost || !(1..=8).contains(&len) || std::str::from_utf8(&lit.value).is_err() {
        return None;
    }
    let mut bytes = [0u8; 8];
    bytes[..len].copy_from_slice(&lit.value);
    let word = u64::from_le_bytes(bytes);
    Some(format!(
        "::std::str::from_utf8(&{word}u64.to_le_bytes()[..{len}]).unwrap()"
    ))
}

type R<T> = Result<T, String>;

/// op families that do I/O: their helpers are not inlined
const IO_OP_PREFIXES: [&str; 4] = ["file_", "proc_", "ev_", "net_"];

/// calls that reach pruv_ud (the only reader of PRUV_CTX), DERIVED from the runtime prelude text of codegen.rs
/// (Python foreign_codegen._derive_ud_calls, same set and order):
///   (1) every `fn pruv_X(` of the contract prelude constants whose function text calls pruv_ud( (a function runs from
///       its `fn ` line to the next line starting with `fn `);
///   (2) pruv_c<n> for every n in BIT_RUST (the templated helpers all call pruv_ud);
///   (3) fixed roots: pruv_ud, the budget charge, the contract tick, and the contract accessors of the proc/net/loop
///       runtimes, kept listed because they live in the large PROC/NET/ASYNC preludes.
/// (2) also covers pruv_cband, pruv_cbor, pruv_cbxor, pruv_cwrapping_shl, pruv_cushr,
/// pruv_cwrapping_add and pruv_cwrapping_mul.
const UD_ROOTS: [&str; 8] = [
    "pruv_ud(",
    "pruv_g6_charge(",
    "pruv_g9_tick(",
    "pruv_cproc_buf(",
    "pruv_cproc_eof(",
    "pruv_cproc_byte(",
    "pruv_cnet_byte(",
    "pruv_cev_slot(",
];

fn ud_calls() -> &'static Vec<String> {
    static CELL: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    CELL.get_or_init(|| {
        let mut out: Vec<String> = UD_ROOTS.iter().map(|s| s.to_string()).collect();
        let texts: [&str; 5] = [
            crate::codegen::CONTRACT_PRELUDE,
            crate::codegen::CONTRACT_PRELUDE_U8,
            crate::codegen::CONTRACT_PRELUDE_BOOL,
            crate::codegen::CONTRACT_PRELUDE_STR,
            crate::codegen::CONTRACT_LOAD_HELPER,
        ];
        for text in texts.iter() {
            let mut chunks: Vec<Vec<&str>> = Vec::new();
            for line in text.split('\n') {
                if line.starts_with("fn ") {
                    chunks.push(vec![line]);
                } else if let Some(last) = chunks.last_mut() {
                    last.push(line);
                }
            }
            for chunk in chunks {
                // `fn (pruv_\w+)\s*\(`
                let rest = match chunk[0].strip_prefix("fn ") {
                    Some(r) => r,
                    None => continue,
                };
                if !rest.starts_with("pruv_") {
                    continue;
                }
                let name_len = rest
                    .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                    .unwrap_or(rest.len());
                let name = &rest[..name_len];
                if !rest[name_len..].trim_start().starts_with('(') {
                    continue;
                }
                // the signature's own name is not a call: drop the first `fn NAME` + whitespace + `(` match
                let first = &rest[name_len..];
                let after_paren = &first.trim_start()[1..];
                let mut body = String::from(after_paren);
                for l in &chunk[1..] {
                    body.push('\n');
                    body.push_str(l);
                }
                let c = format!("{}(", name);
                if body.contains("pruv_ud(") && !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        for (n, _) in crate::codegen::BIT_RUST.iter() {
            let c = format!("pruv_c{}(", n);
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    })
}

fn budget_line(n: u64) -> String {
    format!("let mut pruv_budget: i64 = {};", fmt_underscore(n))
}

fn idx_err() -> String {
    "list index out of range".to_string()
}

pub struct ForeignGen {
    /// requires | all | off
    pub mode: String,
    /// requires checks are emitted (every mode but off)
    pub req: bool,
    /// ensures checks are emitted (mode all)
    pub ens: bool,
    /// R-6d-2: catalog range obligations (`len + k <= 2^40` growth, char scalar) are proved at every call
    /// site; set only by the Rust source path of a verified build without trust_callers / raw_entries (never by shims)
    pub proved: bool,
    budget: u64,
    /// helper name -> text (insertion order = first use)
    items: Vec<(String, String)>,
    /// manifest: executable catalog instances in first-use order: (op, type_args)
    catalog: Vec<(String, Vec<String>)>,
    /// catalog entries listed by an in-place use (record_inline_catalog) and not yet by a helper: the first helper of
    /// the same op and types takes that entry over instead of listing it again
    inline_only: Vec<(String, Vec<String>)>,
    /// trusted fn names called from an emitted function
    pub called: HashSet<String>,
    op: String,
    /// G4b-2: package of the function being emitted (None = the program package); set by Gen::func
    pub cur_pkg: Option<String>,
    /// G4b-2: package name ("" = program package) -> every catalog instance used by generated code
    pkg_catalog: BTreeMap<String, BTreeSet<(String, Vec<String>)>>,
    /// R-6g9-18: borrowing structs; a Vec helper over one names the element's lifetime `'a`.
    pub borrowing: HashSet<String>,
}

impl crate::codegen::TrustData {
    /// Includes helpers called across package boundaries. ForeignGen::called
    /// tracks trusted functions only, not standard catalog operations.
    pub fn uses_proc_run(&self) -> bool {
        self.catalog
            .values()
            .flatten()
            .any(|(op, _)| op == "proc_run")
    }
}

impl ForeignGen {
    pub fn new(mode: &str, budget: u64) -> ForeignGen {
        ForeignGen {
            mode: mode.to_string(),
            req: mode != "off",
            ens: mode == "all",
            proved: false,
            budget,
            items: Vec::new(),
            catalog: Vec::new(),
            inline_only: Vec::new(),
            called: HashSet::new(),
            op: String::new(),
            cur_pkg: None,
            pkg_catalog: BTreeMap::new(),
            borrowing: HashSet::new(),
        }
    }

    /// G4b-2: per-package catalog entries, keyed by package name ("" = program package), sorted and deduplicated.
    pub fn pkg_catalog(&self) -> &BTreeMap<String, BTreeSet<(String, Vec<String>)>> {
        &self.pkg_catalog
    }

    fn record_pkg_catalog(&mut self, op: &str, targs: Vec<String>) {
        let key = self.cur_pkg.clone().unwrap_or_default();
        self.pkg_catalog
            .entry(key)
            .or_default()
            .insert((op.to_string(), targs));
    }

    // ------------------------------------------------------------------ results
    pub fn helper_texts(&self) -> Vec<String> {
        self.items.iter().map(|(_, t)| t.clone()).collect()
    }

    /// G6: (helper name, text) of every emitted helper, in first-use order
    pub fn items(&self) -> &[(String, String)] {
        &self.items
    }

    pub fn has_item(&self, name: &str) -> bool {
        self.items.iter().any(|(n, _)| n == name)
    }

    pub fn set_op(&mut self, op: &str) {
        self.op = op.to_string();
    }

    pub fn add_item(&mut self, name: &str, text: String) {
        self.items.push((name.to_string(), text));
    }

    pub fn manifest(&self, prog: &Program, externs: &[(String, String)]) -> String {
        let mut trusted: Vec<J> = Vec::new();
        for (fi, f) in prog.functions.iter().enumerate() {
            let info = match f.foreign.as_ref().filter(|_| f.trusted()) {
                Some(i) => i,
                None => continue,
            };
            // G4: explicit mode lists the source-qualified identity (crate::m::f), never the encoded stem
            let disp: &str = match &prog.explicit {
                Some(x) => &x.fns[fi].disp,
                None => &f.name,
            };
            trusted.push(J::O(vec![
                ("name".to_string(), J::s(disp)),
                ("path".to_string(), J::s(&info.path)),
                (
                    "line".to_string(),
                    J::I(crate::diagnostic::plain_line(f.line)),
                ),
                ("col".to_string(), J::I(f.col)),
                (
                    "effects".to_string(),
                    J::A(f.effects.iter().map(|e| J::s(e)).collect()),
                ),
                (
                    "requires".to_string(),
                    J::A(f.requires.iter().map(|r| J::Str(show(r))).collect()),
                ),
                (
                    "ensures".to_string(),
                    J::A(f.ensures.iter().map(|x| J::Str(show(x))).collect()),
                ),
                ("reachable".to_string(), J::B(self.called.contains(&f.name))),
            ]));
        }
        let catalog: Vec<J> = self
            .catalog
            .iter()
            .map(|(op, targs)| {
                J::O(vec![
                    ("op".to_string(), J::s(op)),
                    (
                        "type_args".to_string(),
                        J::A(targs.iter().map(|t| J::s(t)).collect()),
                    ),
                ])
            })
            .collect();
        let ext: Vec<J> = externs
            .iter()
            .map(|(n, p)| {
                J::O(vec![
                    ("name".to_string(), J::s(n)),
                    ("path".to_string(), J::s(p)),
                ])
            })
            .collect();
        let doc = J::O(vec![
            ("schema".to_string(), J::s("pruv-foreign-v1")),
            ("backend".to_string(), J::s("rust")),
            ("check_mode".to_string(), J::s(&self.mode)),
            ("rustc_checked".to_string(), J::B(false)),
            ("trusted".to_string(), J::A(trusted)),
            ("catalog".to_string(), J::A(catalog)),
            ("externs".to_string(), J::A(ext)),
        ]);
        let mut out = String::new();
        dump_json(&doc, 0, &mut out);
        out.push('\n');
        out
    }

    // ------------------------------------------------------------------ helper skeleton
    /// text of `fn name(params) -> ret { guard; budget; body }`; body: lines (already without indentation)
    fn fn_text(&self, name: &str, params: &str, ret: Option<&str>, body: &[String]) -> String {
        let mut l: Vec<String> = Vec::new();
        l.push(ALLOW_G6.to_string());
        // pure data accessors are inlined into the caller; I/O families keep a real call
        if !IO_OP_PREFIXES.iter().any(|p| self.op.starts_with(p)) {
            l.push("#[inline(always)]".to_string());
        }
        let arrow = match ret {
            None => String::new(),
            Some(r) => format!(" -> {}", r),
        };
        l.push(format!("fn {}({}){} {{", name, params, arrow));
        // the ctx guard (two thread-local writes) only serves pruv_ud, so emit it only when pruv_ud is reachable
        if self.req
            && (self.ens
                || body
                    .iter()
                    .any(|x| ud_calls().iter().any(|c| x.contains(c.as_str()))))
        {
            l.push(format!("    let pruv_g = pruv_ctx({});", rstr(&self.op)));
        }
        if self.ens {
            l.push(format!("    {}", budget_line(self.budget)));
        }
        for x in body {
            l.push(format!("    {}", x));
        }
        l.push("}".to_string());
        format!("{}\n", l.join("\n"))
    }

    /// the helper of a trusted fn: the guard and the budget are shared by requires and ensures of one call
    /// `disp`: the name the boundary guard reports (G4: the source identity; the helper itself keeps its stem `name`)
    pub fn fn_trusted(
        &self,
        name: &str,
        params: &str,
        ret: Option<&str>,
        body: &[String],
        disp: &str,
        checks: bool,
    ) -> String {
        let mut l: Vec<String> = Vec::new();
        l.push(ALLOW_G6.to_string());
        // inlined into its caller: one host call is one call, not a shim call plus the host call
        l.push("#[inline(always)]".to_string());
        let arrow = match ret {
            None => String::new(),
            Some(r) => format!(" -> {}", r),
        };
        l.push(format!("fn {}({}){} {{", name, params, arrow));
        // the ctx guard (two thread-local writes) and the budget only serve contract checks
        if self.req && checks {
            l.push(format!("    let pruv_g = pruv_ctx({});", rstr(disp)));
            l.push(format!("    {}", budget_line(self.budget)));
        }
        for x in body {
            l.push(format!("    {}", x));
        }
        l.push("}".to_string());
        format!("{}\n", l.join("\n"))
    }

    fn req_line(&self, cond: &str, text: &str) -> Vec<String> {
        if self.req {
            vec![format!(
                "if !({}) {{ pruv_g6_req({}, {}); }}",
                cond,
                rstr(&self.op),
                rstr(text)
            )]
        } else {
            Vec::new()
        }
    }

    /// A catalog precondition that is a proof fact (growth bound, char scalar); not emitted when `proved`
    fn proved_line(&self, cond: &str, text: &str) -> Vec<String> {
        if self.proved {
            Vec::new()
        } else {
            self.req_line(cond, text)
        }
    }

    fn ens_line(&self, cond: &str, text: &str) -> Vec<String> {
        if self.ens {
            vec![format!(
                "if !({}) {{ pruv_g6_ens({}, {}); }}",
                cond,
                rstr(&self.op),
                rstr(text)
            )]
        } else {
            Vec::new()
        }
    }

    /// snapshot of a consumed input (mode all): charge its elements, then an independent clone
    fn snap(&self, ty: &str, src: &str) -> Vec<String> {
        if !self.ens {
            return Vec::new();
        }
        vec![
            format!("pruv_g6_charge(&mut pruv_budget, {}.len());", src),
            format!("let pruv_snap: {} = {}.clone();", ty, src),
        ]
    }

    // ------------------------------------------------------------------ catalog
    pub fn record_inline_catalog(&mut self, op: &str, src: &[GType]) {
        let targs: Vec<_> = src.iter().map(format_type).collect();
        self.record_pkg_catalog(op, targs.clone());
        let entry = (op.to_string(), targs);
        if !self.catalog.contains(&entry) {
            self.inline_only.push(entry.clone());
            self.catalog.push(entry);
        }
    }

    pub fn catalog_helper(
        &mut self,
        op: &str,
        low: &[GType],
        src: &[GType],
        owned_payload: bool,
        deque: bool,
    ) -> R<String> {
        let src: &[GType] = if src.is_empty() && !low.is_empty() {
            low
        } else {
            src
        };
        let mut name = if deque {
            format!("pruv_g6_deque_{op}")
        } else {
            format!("pruv_g6_{op}")
        };
        for t in src {
            name.push_str("__");
            if t.to_key() == "string" {
                name.push_str("string");
            } else if t.to_key() == "array_u16" {
                // R-6e-5a: a [u16] map key
                name.push_str("u16s");
            } else if t.owner.is_none()
                && t.name == "option"
                && t.args.len() == 1
                && t.args[0].to_key() == "string"
            {
                // An Option<String> map value (`o` + the String spelling; encode has no String)
                name.push_str("ostring");
            } else {
                name.push_str(&encode(&safe_type_cow(t))?);
            }
        }
        self.record_pkg_catalog(op, src.iter().map(format_type).collect());
        if !self.has_item(&name) {
            self.op = op.to_string();
            if crate::foreign::exec_shape(op).is_some() && !self.has_item("pruv_proc_exec") {
                self.add_item(
                    "pruv_proc_exec",
                    include_str!("proc_exec.rs")
                        .replace("//@capture", CAPTURE)
                        .replace("//@pipe", WINDOWS_PIPE),
                );
            }
            let mut text = self.catalog_text(op, &name, low, owned_payload, deque)?;
            // R-6g9-18: `Vec<B<'a>>` of a borrowing struct B: the helper is generic over the borrowed lifetime.
            if !deque
                && matches!(op, "vec_new" | "vec_push" | "vec_get")
                && low.len() == 1
                && low[0].args.is_empty()
                && self.borrowing.contains(&low[0].name)
            {
                text = with_lifetime(&text, &name, &rty_g(&low[0], false));
            }
            self.items.push((name.clone(), text));
            // one entry per helper (a Vec and a VecDeque helper of one type list it twice), but an in-place use of the
            // same op and types (record_inline_catalog) may have listed it already
            let entry = (op.to_string(), src.iter().map(format_type).collect());
            if let Some(i) = self.inline_only.iter().position(|e| *e == entry) {
                self.inline_only.swap_remove(i);
            } else {
                self.catalog.push(entry);
            }
        }
        Ok(name)
    }

    fn async_text(&self, op: &str, name: &str) -> R<String> {
        let (args,ret,req,expr,ens)=match op {
            "ev_new"=>("cap: i64","pruv_Loop","cap >= 1 && cap <= 4096","pruv_ev_new(cap)","pruv_ev_wf(&pruv_r) && pruv_ev_count(&pruv_r)==0"),
            "ev_close"=>("l: pruv_Loop","::std::result::Result<i64, i64>","","pruv_ev_close(l)","match pruv_r {Ok(n)=>n>=0,Err(e)=>(1..=8).contains(&e)}"),
            "ev_add_socket"=>("l: pruv_Loop, s: pruv_Socket","pruv_Loop","l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && s.error == 0","pruv_ev_socket(l, s)",""),
            "ev_add_listener"=>("l: pruv_Loop, x: pruv_Listener","pruv_Loop","l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && x.error == 0","pruv_ev_listener(l, x)",""),
            "ev_add_process"=>("l: pruv_Loop, p: pruv_Process","pruv_Loop","l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && p.error == 0","pruv_ev_process(l, p)",""),
            "ev_add_timer"=>("l: pruv_Loop, ms: i64","pruv_Loop","l.error == 0 && pruv_ev_count(&l) < l.slots.len() as i64 && ms >= 0 && ms <= 86400000","pruv_ev_timer(l, ms)",""),
            "ev_wait"=>("l: pruv_Loop, timeout_ms: i64","pruv_Loop","l.error == 0 && timeout_ms >= -1 && timeout_ms <= 86400000","pruv_ev_wait(l, timeout_ms)",""),
            "ev_wait_until"=>("l: pruv_Loop, deadline_ms: i64","pruv_Loop","l.error == 0 && deadline_ms <= l.now.saturating_add(86400000)","pruv_ev_wait_until(l, deadline_ms)",""),
            "ev_refresh"=>("mut l: pruv_Loop","pruv_Loop","","{ l.now = pruv_ev_clock().max(l.now); l }",""),
            "ev_read"=>("l: pruv_Loop, slot: i64, max: i64","pruv_Loop","pruv_ev_valid(&l, slot, 1) && max > 0 && max <= (1i64 << 40)","pruv_ev_read(l, slot, 1, max, false)",""),
            "ev_read_into"=>("l: pruv_Loop, slot: i64, dst: &mut [u8], n: &mut i64","pruv_Loop","pruv_ev_valid(&l, slot, 1)","pruv_ev_read_into(l, slot, 1, dst, n, false)","pruv_ev_wf(&pruv_r) && 0 <= *n && *n <= dst.len() as i64"),
            "ev_proc_read"=>("l: pruv_Loop, slot: i64, stream: i64, max: i64","pruv_Loop","pruv_ev_valid(&l, slot, 3) && max > 0 && max <= (1i64 << 40) && (stream == 1 || stream == 2)","pruv_ev_read(l, slot, stream, max, true)",""),
            "ev_proc_read_into"=>("l: pruv_Loop, slot: i64, stream: i64, dst: &mut [u8], n: &mut i64","pruv_Loop","pruv_ev_valid(&l, slot, 3) && (stream == 1 || stream == 2)","pruv_ev_read_into(l, slot, stream, dst, n, true)","pruv_ev_wf(&pruv_r) && 0 <= *n && *n <= dst.len() as i64"),
            "ev_write"=>("l: pruv_Loop, slot: i64, data: &[u8]","pruv_Loop","pruv_ev_valid(&l, slot, 1) && l.public[slot as usize].open","pruv_ev_write(l, slot, data, 0)",""),
            "ev_shutdown_write"=>("l: pruv_Loop, slot: i64","pruv_Loop","pruv_ev_valid(&l, slot, 1) && l.public[slot as usize].open","pruv_ev_write(l, slot, &[], 1)",""),
            "ev_proc_write"=>("l: pruv_Loop, slot: i64, data: &[u8]","pruv_Loop","pruv_ev_valid(&l, slot, 3) && l.public[slot as usize].open","pruv_ev_write(l, slot, data, 2)",""),
            "ev_proc_close_stdin"=>("l: pruv_Loop, slot: i64","pruv_Loop","pruv_ev_valid(&l, slot, 3) && l.public[slot as usize].open","pruv_ev_write(l, slot, &[], 3)",""),
            "ev_accept"=>("l: pruv_Loop, slot: i64","pruv_Loop","pruv_ev_valid(&l, slot, 2) && pruv_ev_count(&l) < l.slots.len() as i64","pruv_ev_accept(l, slot)",""),
            "ev_proc_wait"=>("l: pruv_Loop, slot: i64","pruv_Loop","pruv_ev_valid(&l, slot, 3)","pruv_ev_remove(l, slot, true)",""),
            "ev_proc_wait_for"=>("l: pruv_Loop, slot: i64, timeout_ms: i64","pruv_Loop","pruv_ev_valid(&l, slot, 3) && timeout_ms >= 0 && timeout_ms <= 86400000","pruv_ev_wait_for(l, slot, timeout_ms)",""),
            "ev_proc_write_for"=>("l: pruv_Loop, slot: i64, data: &[u8], timeout_ms: i64","pruv_Loop","pruv_ev_valid(&l, slot, 3) && l.public[slot as usize].open && timeout_ms >= 0 && timeout_ms <= 86400000","pruv_ev_write_for(l, slot, data, timeout_ms)",""),
            "ev_remove"=>("l: pruv_Loop, slot: i64","pruv_Loop","pruv_ev_valid(&l, slot, 0) && l.public[slot as usize].kind != 0","pruv_ev_remove(l, slot, false)",""),
            "ev_ok"=>("l: &pruv_Loop","bool","","l.error == 0",""),
            "ev_error"=>("l: &pruv_Loop","i64","","l.error",""),
            "ev_cap"=>("l: &pruv_Loop","i64","","l.public.len() as i64",""),
            "ev_count"=>("l: &pruv_Loop","i64","","l.public.iter().filter(|p|p.kind!=0).count() as i64",""),
            "ev_last"=>("l: &pruv_Loop","i64","","l.last",""),
            "ev_event_slot"=>("l: &pruv_Loop","i64","","l.event_slot",""),
            "ev_event_kind"=>("l: &pruv_Loop","i64","","l.event_kind",""),
            "ev_size"=>("l: &pruv_Loop","i64","","l.buf.len() as i64",""),
            "ev_exit"=>("l: &pruv_Loop","i64","","l.exit",""),
            "ev_now_ms"=>("l: &pruv_Loop","i64","","l.now",""),
            "ev_bytes"=>("l: &pruv_Loop","::std::vec::Vec<u8>","","l.buf.clone()",""),
            "ev_kind"=>("l: &pruv_Loop, slot: i64","i64","slot >= 0 && slot < l.public.len() as i64","l.public[pruv_cev_slot(l, slot as i128)].kind",""),
            "ev_eof"=>("l: &pruv_Loop, slot: i64","bool","slot >= 0 && slot < l.public.len() as i64","l.public[pruv_cev_slot(l, slot as i128)].eof",""),
            "ev_write_open"=>("l: &pruv_Loop, slot: i64","bool","slot >= 0 && slot < l.public.len() as i64","l.public[pruv_cev_slot(l, slot as i128)].open",""),
            "ev_byte"=>("l: &pruv_Loop, i: i64","i64","i >= 0 && i < l.buf.len() as i64","if i >= 0 && i < l.buf.len() as i64 { l.buf[i as usize] as i64 } else { pruv_ud(\"loop byte out of range\") }",""),
            _=>return Err(format!("unknown async operation {}",op)),
        };
        let mut body = if req.is_empty() {
            Vec::new()
        } else {
            self.req_line(req, req)
        };
        if self.ens && ret == "pruv_Loop" && op != "ev_new" {
            body.push(
                "pruv_g6_charge(&mut pruv_budget, l.public.len() + l.buf.len());".to_string(),
            );
            body.push("let pruv_snap = pruv_ev_snapshot(&l);".to_string());
        }
        body.push(format!("let pruv_r: {} = {};", ret, expr));
        if ret == "pruv_Loop" || !ens.is_empty() {
            body.extend(self.ens_line(
                if ens.is_empty() {
                    "pruv_ev_wf(&pruv_r)"
                } else {
                    ens
                },
                if ens.is_empty() {
                    "well-formed loop"
                } else {
                    ens
                },
            ));
        }
        body.push("pruv_r".to_string());
        if self.ens && ret == "pruv_Loop" && op != "ev_new" {
            let slot = if args.contains("slot:") { "slot" } else { "-1" };
            body.pop();
            body.extend(self.ens_line(
                &format!("pruv_ev_post(\"{}\", &pruv_snap, &pruv_r, {})", op, slot),
                "public state frame",
            ));
            body.push("pruv_r".to_string());
        }
        Ok(self.fn_text(name, args, Some(ret), &body))
    }
    fn catalog_text(
        &self,
        op: &str,
        name: &str,
        low: &[GType],
        owned_payload: bool,
        deque: bool,
    ) -> R<String> {
        if op.starts_with("file_") {
            return Ok(self.file_text(op, name));
        }
        if op.starts_with("proc_") {
            return self.proc_text(op, name);
        }
        if op.starts_with("ev_") {
            return self.async_text(op, name);
        }
        if op.starts_with("net_") {
            return self.net_text(op, name);
        }
        const STRING: &str = "::std::string::String";
        let g = |i: usize| low.get(i).ok_or_else(idx_err);
        let vector = if deque { "vecdeque" } else { "vec" };
        match op {
            // R-6e-32b: preserve length and front-to-back order across the move.
            "vec_from_deque" => {
                let elem = g(0)?;
                let d = rty_g(&GType::new("vecdeque", vec![elem.clone()]), false);
                let v = rty_g(&GType::new("vec", vec![elem.clone()]), false);
                let mut body = Vec::new();
                if self.ens {
                    body.push("let pruv_len = d.len();".to_string());
                    if !owned_payload {
                        body.extend(self.snap(&d, "d"));
                    }
                }
                body.push("let pruv_r = ::std::vec::Vec::from(d);".to_string());
                body.extend(self.ens_line("pruv_r.len() == pruv_len", "len(result) == len(d)"));
                if self.ens && !owned_payload {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_len);".to_string());
                    body.extend(self.ens_line(
                        "pruv_r.iter().eq(pruv_snap.iter())",
                        "result elements equal d in order",
                    ));
                }
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, &format!("d: {d}"), Some(&v), &body))
            }
            "vec_new" => {
                let v = rty_g(&GType::new(vector, vec![g(0)?.clone()]), false);
                let init = if deque {
                    format!("<{v}>::new()")
                } else {
                    format!("::std::vec::Vec::<{}>::new()", rty_g(g(0)?, false))
                };
                let mut body = vec![format!("let pruv_r: {v} = {init};")];
                body.extend(self.ens_line("pruv_r.len() == 0", "len(result) == 0"));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "", Some(v.as_str()), &body))
            }
            "vec_push" => {
                let t = rty_g(g(0)?, false);
                let v = rty_g(&GType::new(vector, vec![g(0)?.clone()]), false);
                let mut body = self.proved_line("(v.len() as u64) < (1u64 << 40)", "len(v) < 2^40");
                body.extend(self.snap(&v, "v"));
                body.push(
                    if deque {
                        "v.push_back(x);"
                    } else {
                        "v.push(x);"
                    }
                    .to_string(),
                );
                body.extend(self.ens_line(
                    "v.len() == pruv_snap.len() + 1",
                    "len(result) == len(v) + 1",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                if !owned_payload && !deque {
                    body.extend(self.ens_line(
                        "v[..pruv_snap.len()] == pruv_snap[..]",
                        "result[..len(v)] == v",
                    ));
                }
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    // one visited element (G6_SPEC 12.3)
                }
                // R-6e-22b: a pushed row moved into the vector is not compared afterwards (it is no longer `x`)
                if self.ens
                    && (owned_payload
                        || deque
                        || g(0)?.is_owned_text()
                        || g(0)?.is_text_option()
                        || crate::check::nested_row(g(0)?))
                {
                    body.extend(self.ens_line(
                        "v.get(pruv_snap.len()).is_some()",
                        "result contains the pushed value",
                    ));
                } else {
                    body.extend(self.ens_line("v[pruv_snap.len()] == x", "result[len(v)] == x"));
                }
                body.push("v".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut v: {}, x: {}", v, t),
                    Some(v.as_str()),
                    &body,
                ))
            }
            "vec_get" => {
                let t = rty_g(g(0)?, false);
                let v = rty_g(&GType::new(vector, vec![g(0)?.clone()]), false);
                let mut body = self.req_line(
                    "i >= 0 && (i as u64) < (v.len() as u64)",
                    "0 <= i && i < len(v)",
                );
                body.push(
                    "let pruv_k: usize = if i >= 0 && (i as u64) < (v.len() as u64) { i as usize } else { pruv_g6_repr(\"index\") };"
                        .to_string(),
                );
                body.push(format!("let pruv_r: {} = v[pruv_k];", t));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    // one visited element (G6_SPEC 12.3)
                }
                if owned_payload {
                    // R-6z1-6: an f64 payload (NaN != NaN) is checked for presence only.
                    body.extend(self.ens_line("v.get(pruv_k).is_some()", "result == v[i]"));
                } else {
                    body.extend(
                        self.ens_line("v.get(pruv_k).copied() == Some(pruv_r)", "result == v[i]"),
                    );
                }
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, &format!("v: &{}, i: i64", v), Some(t.as_str()), &body))
            }
            "map_new" => {
                let k = rty_g(g(0)?, false);
                let t = rty_g(g(1)?, false);
                let m = rty_g(&GType::new("hashmap", low.to_vec()), false);
                let mut body = if low.len() == 3 {
                    vec![format!(
                        "let pruv_r: {m} = ::std::default::Default::default();"
                    )]
                } else {
                    vec![format!(
                        "let pruv_r: {} = ::std::collections::HashMap::<{}, {}>::new();",
                        m, k, t
                    )]
                };
                body.extend(self.ens_line("pruv_r.len() == 0", "len(result) == 0"));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "", Some(m.as_str()), &body))
            }
            "map_get" => {
                let k = rty_g(g(0)?, false);
                let m = rty_g(&GType::new("hashmap", low.to_vec()), false);
                let opt = rty_g(&mk_option(g(1)?.clone()), false);
                let (key, key_type) = match g(0)?.to_key().as_str() {
                    "string" | "boxed_str" => ("k", "&str"),
                    "array_u16" => ("k", "&[u16]"), // R-6e-5a: hand `m.get(&k[..])`
                    _ => ("&k", k.as_str()),
                };
                let mut body = vec![format!("let pruv_r: {} = m.get({key}).copied();", opt)];
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    // one visited element (G6_SPEC 12.3)
                }
                body.extend(self.ens_line(
                    &if owned_payload {
                        format!("m.contains_key({key}) == pruv_r.is_some()")
                    } else {
                        format!("m.contains_key({key}) == pruv_r.is_some() && m.get({key}).copied() == pruv_r")
                    },
                    "result == map_lookup(m, k)",
                ));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("m: &{}, k: {}", m, key_type),
                    Some(opt.as_str()),
                    &body,
                ))
            }
            "map_insert" => {
                let k = rty_g(g(0)?, false);
                let t = rty_g(g(1)?, false);
                let m = rty_g(&GType::new("hashmap", low.to_vec()), false);
                if matches!(
                    g(0)?.to_key().as_str(),
                    "string" | "boxed_str" | "array_u16"
                ) {
                    // R-6e-5a: an owned [u16] key moves in like a String key; checks borrow it as a slice
                    let view = match g(0)?.name.as_str() {
                        "string" => "as_str",
                        "boxed_str" => "as_ref",
                        _ => "as_slice",
                    };
                    let mut body = self.proved_line(
                        &format!("(m.len() as u64) < (1u64 << 40) || m.contains_key(k.{view}())"),
                        "k in m || len(m) < 2^40",
                    );
                    if self.ens {
                        body.extend(self.snap(&m, "m"));
                        body.extend(
                            [
                                "let mut pruv_snap = pruv_snap;",
                                "let pruv_len = pruv_snap.len();",
                            ]
                            .map(str::to_string),
                        );
                        body.push(format!(
                            "let pruv_present = pruv_snap.remove(k.{view}()).is_some();"
                        ));
                        if !owned_payload {
                            body.push("let pruv_expected = v;".into());
                        }
                        body.extend([
                            "let pruv_slot = match m.entry(k) {",
                            "    ::std::collections::hash_map::Entry::Occupied(e) => { let slot = e.into_mut(); *slot = v; slot }",
                            "    ::std::collections::hash_map::Entry::Vacant(e) => e.insert(v),",
                            "};",
                            "pruv_g6_charge(&mut pruv_budget, 1);",
                        ].map(str::to_string));
                        if !owned_payload {
                            body.extend(
                                self.ens_line("*pruv_slot == pruv_expected", "result[k] == v"),
                            );
                        }
                        body.extend(self.ens_line(
                            "m.len() == pruv_len + (if pruv_present { 0 } else { 1 })",
                            "len(result) == len(m) + (k absent ? 1 : 0)",
                        ));
                        body.push("for (key, value) in pruv_snap.iter() {".into());
                        body.push("    pruv_g6_charge(&mut pruv_budget, 1);".into());
                        let condition = if owned_payload {
                            format!("m.contains_key(key.{view}())")
                        } else {
                            format!("m.get(key.{view}()) == Some(value)")
                        };
                        body.extend(
                            self.ens_line(&condition, "entries other than k are unchanged")
                                .into_iter()
                                .map(|line| format!("    {line}")),
                        );
                        body.push("}".into());
                    } else {
                        body.push("let _ = m.insert(k, v);".into());
                    }
                    body.push("m".into());
                    return Ok(self.fn_text(
                        name,
                        &format!("mut m: {}, k: {}, v: {}", m, k, t),
                        Some(m.as_str()),
                        &body,
                    ));
                }
                let mut body = self.proved_line(
                    "m.contains_key(&k) || (m.len() as u64) < (1u64 << 40)",
                    "k in m || len(m) < 2^40",
                );
                body.extend(self.snap(&m, "m"));
                body.push("let _ = m.insert(k, v);".to_string());
                body.extend(self.ens_line(
                    "m.len() == pruv_snap.len() + (if pruv_snap.contains_key(&k) { 0 } else { 1 })",
                    "len(result) == len(m) + (k absent ? 1 : 0)",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    // one visited element (G6_SPEC 12.3)
                }
                if self.ens && owned_payload {
                    body.extend(
                        self.ens_line("m.contains_key(&k)", "result contains the inserted key"),
                    );
                } else {
                    body.extend(self.ens_line("m.get(&k) == Some(&v)", "result[k] == v"));
                }
                if self.ens {
                    let bindings = if owned_payload {
                        "_"
                    } else {
                        "(pruv_sk, pruv_sv)"
                    };
                    body.push(format!("for {bindings} in pruv_snap.iter() {{"));
                    body.push("    pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    if !owned_payload {
                        body.push(format!(
                            "    if *pruv_sk != k && m.get(pruv_sk) != Some(pruv_sv) {{ pruv_g6_ens({}, \"entries other than k are unchanged\"); }}",
                            rstr(op)
                        ));
                    }
                    body.push("}".to_string());
                }
                body.push("m".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut m: {}, k: {}, v: {}", m, k, t),
                    Some(m.as_str()),
                    &body,
                ))
            }
            "string_new" => {
                let mut body = vec![format!(
                    "let pruv_r: {} = ::std::string::String::new();",
                    STRING
                )];
                body.extend(self.ens_line("pruv_r.len() == 0", "len(result) == 0"));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "", Some(STRING), &body))
            }
            "string_from" => {
                let mut body =
                    self.proved_line("(text.len() as u64) <= (1u64 << 40)", "len(text) <= 2^40");
                body.push(format!("let pruv_r: {} = text.to_string();", STRING));
                body.extend(
                    self.ens_line("pruv_r.len() == text.len()", "len(result) == len(text)"),
                );
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, text.len());".to_string());
                }
                body.extend(self.ens_line(
                    "pruv_r.as_bytes() == text.as_bytes()",
                    "bytes of result equal bytes of text",
                ));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "text: &str", Some(STRING), &body))
            }
            "string_push_str" => {
                let mut body = self.proved_line(
                    "(s.len() as u64) + (text.len() as u64) <= (1u64 << 40)",
                    "len(s) + len(text) <= 2^40",
                );
                body.extend(self.snap(STRING, "s"));
                body.push("s.push_str(text);".to_string());
                body.extend(self.ens_line(
                    "s.len() == pruv_snap.len() + text.len()",
                    "len(result) == len(s) + len(text)",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[..pruv_snap.len()] == pruv_snap.as_bytes()[..]",
                    "result[..len(s)] == s",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, text.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[pruv_snap.len()..] == text.as_bytes()[..]",
                    "result[len(s)..] == text",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, text: &str", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_push_char" => {
                // R-6g8-2: `s.push(c)` as hand Rust writes it
                let mut body = self.proved_line(
                    "c >= 0 && c <= 0x10FFFF && !(c >= 0xD800 && c <= 0xDFFF)",
                    "c is a Unicode scalar value",
                );
                body.extend(
                    self.proved_line("(s.len() as u64) + 4 <= (1u64 << 40)", "len(s) + 4 <= 2^40"),
                );
                body.extend(self.snap(STRING, "s"));
                if self.req {
                    body.push(
                        "let pruv_c: char = unsafe { ::std::char::from_u32_unchecked(c as u32) };"
                            .to_string(),
                    );
                } else {
                    body.push(
                        "let pruv_c: char = match u32::try_from(c).ok().and_then(::std::char::from_u32) \
                         { ::std::option::Option::Some(pruv_x) => pruv_x, ::std::option::Option::None => \
                         pruv_g6_repr(\"char\") };"
                            .to_string(),
                    );
                }
                body.push("s.push(pruv_c);".to_string());
                body.extend(self.ens_line(
                    "s.len() == pruv_snap.len() + pruv_c.len_utf8()",
                    "len(result) == len(s) + width(c)",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[..pruv_snap.len()] == pruv_snap.as_bytes()[..]",
                    "result[..len(s)] == s",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, c: i64", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_push_int" | "string_push_int_pad" | "string_push_uint" => {
                // R-6e-28: `write!(s, "{}", x)` / `write!(s, "{:0w$}", x)` as hand Rust writes it
                let pad = op == "string_push_int_pad";
                let mut body = Vec::new();
                if pad {
                    body.extend(self.req_line("x >= 0", "0 <= x"));
                }
                body.extend(self.proved_line(
                    "(s.len() as u64) + 20 <= (1u64 << 40)",
                    "len(s) + 20 <= 2^40",
                ));
                body.extend(self.snap(STRING, "s"));
                if pad {
                    body.push(
                        "{ use ::std::fmt::Write as _; let _ = ::std::write!(s, \"{:0pruv_w$}\", x, pruv_w = w as usize); }"
                            .to_string(),
                    );
                } else {
                    body.push(
                        "{ use ::std::fmt::Write as _; let _ = ::std::write!(s, \"{}\", x); }"
                            .to_string(),
                    );
                }
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[..pruv_snap.len()] == pruv_snap.as_bytes()[..]",
                    "result[..len(s)] == s",
                ));
                let text = if pad {
                    "::std::format!(\"{:0pruv_w$}\", x, pruv_w = w as usize)"
                } else {
                    "x.to_string()"
                };
                body.extend(self.ens_line(
                    &format!("s.as_bytes()[pruv_snap.len()..] == {text}.as_bytes()[..]"),
                    "result[len(s)..] is the decimal text of x",
                ));
                body.push("s".to_string());
                let xty = if op == "string_push_uint" {
                    "usize"
                } else {
                    "i64"
                };
                let params = if pad {
                    format!("mut s: {}, x: i64, w: i64", STRING)
                } else {
                    format!("mut s: {}, x: {xty}", STRING)
                };
                Ok(self.fn_text(name, &params, Some(STRING), &body))
            }
            "str_char_span" => {
                let mut body = self.proved_line("0 <= start && start <= end", "0 <= start <= end");
                // Clamp before narrowing, including on 32-bit hosts. nth consumes its hit.
                body.push("let mut it = s.char_indices();".into());
                body.push(
                    "let lo = it.nth(start.min(s.len() as i64) as usize).map_or(s.len(), |x| x.0);"
                        .into(),
                );
                body.push("let hi = if start == end { lo } else { it.nth((end - start - 1).min(s.len() as i64) as usize).map_or(s.len(), |x| x.0) };".into());
                body.extend(self.ens_line(
                    "lo <= hi && hi <= s.len() && s.is_char_boundary(lo) && s.is_char_boundary(hi)",
                    "ordered UTF-8 boundaries within s",
                ));
                body.push("(lo as i64, hi as i64)".into());
                Ok(self.fn_text(
                    name,
                    "s: &str, start: i64, end: i64",
                    Some("(i64, i64)"),
                    &body,
                ))
            }
            "str_rfind_byte" => {
                let mut body = self.proved_line(
                    "0 <= lo && lo <= hi && hi <= s.len() as i64 && 0 <= byte && byte <= 255",
                    "0 <= lo <= hi <= len(s) and 0 <= byte <= 255",
                );
                body.push("let bytes = &s.as_bytes()[lo as usize..hi as usize];".into());
                body.push("let at = bytes.iter().rposition(|&c| c == byte as u8).map_or(hi, |i| lo + i as i64);".into());
                body.extend(self.ens_line(
                    "lo <= at && at <= hi && (at == hi || s.as_bytes()[at as usize] == byte as u8)",
                    "in-range match or hi",
                ));
                body.push("at".into());
                Ok(self.fn_text(
                    name,
                    "s: &str, byte: i64, lo: i64, hi: i64",
                    Some("i64"),
                    &body,
                ))
            }
            "str_parse_i64" => {
                // R-6e-28: `t.parse::<i64>().ok()` as hand Rust writes it
                Ok(self.fn_text(
                    name,
                    "t: &str",
                    Some("::std::option::Option<i64>"),
                    &["t.parse::<i64>().ok()".to_string()],
                ))
            }
            "str_parse_f64" => {
                // `t.parse::<f64>().ok()` as hand Rust writes it
                Ok(self.fn_text(
                    name,
                    "t: &str",
                    Some("::std::option::Option<f64>"),
                    &["t.parse::<f64>().ok()".to_string()],
                ))
            }
            "string_push_f64" => {
                // `write!(s, "{}", x)`, Rust Display (shortest round trip, no exponent)
                let mut body = self.proved_line(
                    "(s.len() as u64) + 400 <= (1u64 << 40)",
                    "len(s) + 400 <= 2^40",
                );
                body.extend(self.snap(STRING, "s"));
                body.push(
                    "{ use ::std::fmt::Write as _; let _ = ::std::write!(s, \"{}\", x); }"
                        .to_string(),
                );
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[..pruv_snap.len()] == pruv_snap.as_bytes()[..]",
                    "result[..len(s)] == s",
                ));
                body.extend(self.ens_line(
                    "s.len() >= pruv_snap.len() + 1 && s.len() <= pruv_snap.len() + 400",
                    "len(s) + 1 <= len(result) <= len(s) + 400",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, x: f64", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_with_capacity" => {
                let mut body = self.req_line("n >= 0 && n <= (1i64 << 40)", "0 <= n && n <= 2^40");
                // unchecked build: a bad n is a representation fault, never a wild cast
                body.push(format!(
                    "let pruv_r: {} = ::std::string::String::with_capacity(if n >= 0 && n <= (1i64 << 40) {{ n as usize }} else {{ pruv_g6_repr(\"capacity\") }});",
                    STRING
                ));
                body.extend(self.ens_line("pruv_r.len() == 0", "len(result) == 0"));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "n: i64", Some(STRING), &body))
            }
            "string_reserve" => {
                let mut body = self.req_line("n >= 0 && n <= (1i64 << 40)", "0 <= n && n <= 2^40");
                body.extend(self.snap(STRING, "s"));
                body.push(
                    "s.reserve(if n >= 0 && n <= (1i64 << 40) { n as usize } else { pruv_g6_repr(\"capacity\") });".to_string(),
                );
                if self.ens {
                    // The byte comparison reads len(result) bytes
                    body.push("pruv_g6_charge(&mut pruv_budget, s.len());".to_string());
                }
                body.extend(self.ens_line("s.len() == pruv_snap.len()", "len(result) == len(s)"));
                body.extend(self.ens_line(
                    "s.as_bytes() == pruv_snap.as_bytes()",
                    "bytes of result equal bytes of s",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, n: i64", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_truncate" => {
                // R-6g8-2d: `s.truncate(m)` as hand Rust writes it
                let mut body = self.req_line(
                    "m >= 0 && (m as u64) <= (s.len() as u64) && s.is_char_boundary(m as usize)",
                    "0 <= m && m <= len(s) && is_char_boundary(s, m)",
                );
                body.extend(self.snap(STRING, "s"));
                body.push("if m >= 0 { s.truncate(m as usize); }".to_string());
                if self.ens {
                    // The prefix comparison reads len(result) bytes
                    body.push("pruv_g6_charge(&mut pruv_budget, s.len());".to_string());
                }
                body.extend(self.ens_line("(s.len() as i64) == m", "len(result) == m"));
                body.extend(self.ens_line(
                    "s.as_bytes() == &pruv_snap.as_bytes()[..s.len()]",
                    "bytes of result are a prefix of s",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, m: i64", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_prepend_char" => {
                // `s.insert(0, c)` as hand Rust writes it
                let mut body = self.proved_line(
                    "c >= 0 && c <= 0x10FFFF && !(c >= 0xD800 && c <= 0xDFFF)",
                    "c is a Unicode scalar value",
                );
                body.extend(
                    self.proved_line("(s.len() as u64) + 4 <= (1u64 << 40)", "len(s) + 4 <= 2^40"),
                );
                body.extend(self.snap(STRING, "s"));
                if self.req {
                    body.push(
                        "let pruv_c: char = unsafe { ::std::char::from_u32_unchecked(c as u32) };"
                            .to_string(),
                    );
                } else {
                    body.push(
                        "let pruv_c: char = match u32::try_from(c).ok().and_then(::std::char::from_u32) \
                         { ::std::option::Option::Some(pruv_x) => pruv_x, ::std::option::Option::None => \
                         pruv_g6_repr(\"char\") };"
                            .to_string(),
                    );
                }
                body.push("s.insert(0, pruv_c);".to_string());
                body.extend(self.ens_line(
                    "s.len() == pruv_snap.len() + pruv_c.len_utf8()",
                    "len(result) == len(s) + width(c)",
                ));
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, pruv_snap.len());".to_string());
                }
                body.extend(self.ens_line(
                    "s.as_bytes()[pruv_c.len_utf8()..] == pruv_snap.as_bytes()[..]",
                    "result[width(c)..] == s",
                ));
                body.push("s".to_string());
                Ok(self.fn_text(
                    name,
                    &format!("mut s: {}, c: i64", STRING),
                    Some(STRING),
                    &body,
                ))
            }
            "string_byte" => {
                let mut body = self.req_line(
                    "i >= 0 && (i as u64) < (s.len() as u64)",
                    "0 <= i && i < len(s)",
                );
                body.push(
                    "let pruv_k: usize = if i >= 0 && (i as u64) < (s.len() as u64) { i as usize } else { pruv_g6_repr(\"index\") };"
                        .to_string(),
                );
                body.push("let pruv_r: i64 = s.as_bytes()[pruv_k] as i64;".to_string());
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, 1);".to_string());
                    // one visited element (G6_SPEC 12.3)
                }
                body.extend(self.ens_line(
                    "s.as_bytes().get(pruv_k).map(|pruv_b| *pruv_b as i64) == Some(pruv_r)",
                    "result == s[i]",
                ));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, "s: &str, i: i64", Some("i64"), &body))
            }
            "string_into_str" => {
                // Both String and str are a Rust String, so the handover is the value itself
                Ok(self.fn_text(
                    name,
                    &format!("s: {}", STRING),
                    Some(STRING),
                    &["s".to_string()],
                ))
            }
            "str_into_string" => {
                // R-6e-23b: the handover is the value itself; checked code checks the requires
                // `len(v) <= 2^40` as LLVM does
                let mut body =
                    self.proved_line("(s.len() as u64) <= (1u64 << 40)", "len(v) <= 2^40");
                body.push("s".to_string());
                Ok(self.fn_text(name, &format!("s: {}", STRING), Some(STRING), &body))
            }
            "string_to_str" => {
                let mut body: Vec<String> = Vec::new();
                if self.ens {
                    body.push("pruv_g6_charge(&mut pruv_budget, s.len());".to_string());
                }
                body.push(format!("let pruv_r: {} = s.clone();", STRING));
                body.extend(self.ens_line(
                    "pruv_r.as_bytes() == s.as_bytes()",
                    "bytes of result equal bytes of s",
                ));
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, &format!("s: &{}", STRING), Some(STRING), &body))
            }
            other => Err(format!("codegen: unknown catalog operation {}", other)),
        }
    }

    /// G10: I/O failures stay in the owned handle.
    fn file_text(&self, op: &str, name: &str) -> String {
        if matches!(op, "file_ok" | "file_readable" | "file_writable") {
            return self.fn_text(
                name,
                "f: &pruv_File",
                Some("bool"),
                &[format!("f.{}", &op[5..])],
            );
        }
        if op == "file_size" {
            let mut body = vec!["let pruv_r = f.buf.len() as i64;".to_string()];
            body.extend(self.ens_line("pruv_r >= 0", "result >= 0"));
            body.push("pruv_r".to_string());
            return self.fn_text(name, "f: &pruv_File", Some("i64"), &body);
        }
        if op == "file_byte" {
            let cond = "i >= 0 && (i as u64) < (f.buf.len() as u64)";
            let mut body = self.req_line(cond, "0 <= i && i < file_size(f)");
            body.push(format!(
                "let pruv_k = if {} {{ i as usize }} else {{ pruv_g6_repr(\"index\") }};",
                cond
            ));
            body.push("let pruv_r = f.buf[pruv_k] as i64;".to_string());
            body.extend(self.ens_line(
                "0 <= pruv_r && pruv_r <= 255",
                "0 <= result && result <= 255",
            ));
            body.push("pruv_r".to_string());
            return self.fn_text(name, "f: &pruv_File, i: i64", Some("i64"), &body);
        }
        let read;
        let params;
        let mut body;
        if matches!(op, "file_open_read" | "file_create") {
            read = op == "file_open_read";
            body = vec![
                format!("let file = ::std::fs::File::{}(path).ok();", if read { "open" } else { "create" }),
                "let ok = file.is_some();".to_string(),
                format!("let f = pruv_File {{ file, ok, readable: {}, writable: {}, buf: ::std::vec::Vec::new() }};",
                    if read { "ok" } else { "false" }, if read { "false" } else { "ok" }),
            ];
            params = "path: &str".to_string();
        } else if op == "file_close" {
            body = vec![
                "let pruv_ok = f.ok;".to_string(),
                "let pruv_r = f.ok && match f.file.as_mut() {".to_string(),
                "    Some(file) => ::std::io::Write::flush(file).is_ok(), None => false"
                    .to_string(),
                "};".to_string(),
            ];
            body.extend(self.ens_line("!pruv_r || pruv_ok", "result ==> file_ok(f)"));
            body.push("pruv_r".to_string());
            return self.fn_text(name, "mut f: pruv_File", Some("bool"), &body);
        } else {
            read = op == "file_read_all";
            let field = if read { "readable" } else { "writable" };
            body = self.req_line(&format!("f.{}", field), &format!("file_{}(f)", field));
            let mut ps = "mut f: pruv_File".to_string();
            let action;
            if read {
                body.push("f.buf.clear();".to_string());
                action = "::std::io::Read::read_to_end(file, &mut f.buf).is_ok()".to_string();
            } else {
                ps.push_str(if op == "file_write_str" {
                    ", text: &str"
                } else {
                    ", data: &[u8]"
                });
                let data = if op == "file_write_str" {
                    "text.as_bytes()"
                } else {
                    "data"
                };
                action = format!("::std::io::Write::write_all(file, {}).is_ok()", data);
            }
            params = ps;
            body.extend([
                format!(
                    "let pruv_ok = f.ok && f.{} && match f.file.as_mut() {{",
                    field
                ),
                format!("    Some(file) => {}, None => false", action),
                "};".to_string(),
                "if !pruv_ok { f.ok = false; f.file = None; f.buf.clear(); }".to_string(),
                format!(
                    "f.readable = {}; f.writable = {};",
                    if read { "f.ok" } else { "false" },
                    if read { "false" } else { "f.ok" }
                ),
            ]);
        }
        if read {
            body.extend(self.ens_line(
                "!f.writable && f.readable == f.ok",
                "!file_writable(result) && file_readable(result) == file_ok(result)",
            ));
            if op == "file_read_all" {
                body.extend(self.ens_line(
                    "if f.ok { (f.buf.len() as i64) >= 0 } else { f.buf.is_empty() }",
                    "file_ok(result) ? file_size(result) >= 0 : file_size(result) == 0",
                ));
            } else {
                body.extend(self.ens_line("f.buf.is_empty()", "file_size(result) == 0"));
            }
        } else {
            body.extend(self.ens_line("!f.readable && f.writable == f.ok && f.buf.is_empty()",
                "!file_readable(result) && file_writable(result) == file_ok(result) && file_size(result) == 0"));
        }
        body.push("f".to_string());
        self.fn_text(name, &params, Some("pruv_File"), &body)
    }

    /// G10 proc: thin helpers over the Process runtime (codegen.rs PROC_PRELUDE). Failure stays in the owned handle;
    /// runtime requires follow --foreign-checks, the ensures (mode all) re-check the public state of the result.
    fn proc_text(&self, op: &str, name: &str) -> R<String> {
        const P: &str = "pruv_Process";
        const A: &str = "pruv_ProcessArgs";
        const RES: &str = "::std::result::Result<i64, i64>";
        const VEC: &str = "::std::vec::Vec<u8>";
        let with = |mut body: Vec<String>, last: &str| -> Vec<String> {
            body.push(last.to_string());
            body
        };
        match op {
            "proc_resize" => Ok(self.fn_text(name, "p: &pruv_Process, cols: i64, rows: i64", Some("bool"),
                &["pruv_proc_resize(p, cols, rows)".into()])),
            "proc_launch_unattached" => Ok(self.fn_text(name, "program: &str, args: &pruv_ProcessArgs, cwd: &str", Some("bool"),
                &["pruv_proc_launch_unattached(program, args, cwd)".into()])),
            "proc_pid" => {
                let mut body = vec!["let pruv_r = pruv_proc_pid(p);".into()];
                body.extend(self.ens_line("(0..=4294967295).contains(&pruv_r)", "pid fits u32"));
                Ok(self.fn_text(name, "p: &pruv_Process", Some("i64"), &with(body, "pruv_r")))
            }
            "proc_alive" => Ok(self.fn_text(name, "pid: i64", Some("bool"), &["pruv_tree::alive(pid)".into()])),
            "proc_group_gone" => Ok(self.fn_text(name, "pid: i64", Some("bool"), &["pruv_tree::gone(pid)".into()])),
            "proc_signal_raw" => {
                let mut body = vec!["let pruv_r = pruv_tree::raw(pid, group, sig);".into()];
                body.extend(self.ens_line("(0..=3).contains(&pruv_r)", "valid process outcome"));
                Ok(self.fn_text(name, "pid: i64, group: bool, sig: i64", Some("i64"), &with(body, "pruv_r")))
            }
            "proc_signal" => Ok(self.fn_text(name, "pid: i64, group: bool, force: bool",
                Some("::std::option::Option<bool>"), &["pruv_tree::signal(pid, group, force)".into()])),
            "proc_pause" => Ok(self.fn_text(name, "ms: i64", None,
                &["::std::thread::sleep(::std::time::Duration::from_millis(ms.clamp(0, 50) as u64))".into()])),
            "proc_start_id" | "proc_start_marker" => {
                let method = if op == "proc_start_marker" { "marker" } else { "start" };
                let mut body = vec![format!("let pruv_r = pruv_tree::{method}(pid);")];
                body.extend(self.ens_line("matches!(&pruv_r, Ok(s) if s.len() as u64 <= 1u64 << 40) || matches!(pruv_r, Err(1))",
                    "valid start ID or unavailable"));
                Ok(self.fn_text(name, "pid: i64", Some("::std::result::Result<::std::string::String, i64>"), &with(body, "pruv_r")))
            }
            "proc_exec" | "proc_exec_tail" => {
                let wrapper = if op == "proc_exec" {
                    self.fn_text(name, "program: &str, args: &[&[u8]], cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs, inherit: bool, stdin: &[&[u8]], sep: i64, out: &mut ::std::vec::Vec<u8>, out_cap: i64, err: &mut ::std::vec::Vec<u8>, err_cap: i64, tail: bool, ms: i64, grace: i64, kill: i64, flag: &::pruv_fs::Cancel",Some("ExecStatus"),&["pruv_proc_exec(program,args,cwd,names,values,inherit,stdin,sep,out,out_cap,err,err_cap,tail,ms,grace,kill,flag,false,None)".into()])
                } else {
                    self.fn_text(name, "program: &str, args: &[&[u8]], raw_args: bool, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs, inherit: bool, out: &mut ::std::vec::Vec<u8>, out_cap: i64, out_tail: i64, err: &mut ::std::vec::Vec<u8>, err_cap: i64, ms: i64, grace: i64, kill: i64, flag: &::pruv_fs::Cancel",Some("ExecStatus"),&["pruv_proc_exec(program,args,cwd,names,values,inherit,&[],-1,out,out_cap,err,err_cap,true,ms,grace,kill,flag,raw_args,Some(out_tail))".into()])
                };
                Ok(wrapper)
            }
            "proc_run" => {
                let mut body = vec!["let mut pruv_r = pruv_proc_run(program, args, cwd, names, values, timeout_ms, cap, keep_stdin_open, no_console);".into(),
                    "pruv_proc_output::finish(cap, &mut pruv_r);".into()];
                body.extend(self.ens_line("matches!(&pruv_r, Ok(s) if s.len() as u64 <= 1u64 << 40) || matches!(pruv_r, Err(1..=3 | 5..=9))",
                    "valid stdout or process failure"));
                let wrapper = self.fn_text(&format!("{name}<'a>"),
                    "program: &str, args: impl ::std::iter::Iterator<Item=&'a str> + ::std::clone::Clone, cwd: &str, names: &pruv_ProcessArgs, values: &pruv_ProcessArgs, timeout_ms: i64, cap: i64, keep_stdin_open: bool, no_console: bool",
                    Some("::std::result::Result<::std::string::String, i64>"), &with(body, "pruv_r"));
                let hook = std::env::var("PRUV_PROC_TEST_HOOK").unwrap_or_default();
                let runtime = proc_runtime(&hook, "task");
                Ok(format!("{runtime}\n{wrapper}"))
            }
            "proc_args_new" => {
                let mut body = vec![format!("let pruv_r: {} = pruv_proc_args_new();", A)];
                body.extend(self.ens_line("pruv_r.args.len() == 0", "proc_args_len(result) == 0"));
                Ok(self.fn_text(name, "", Some(A), &with(body, "pruv_r")))
            }
            "proc_args_push" => {
                let mut body = self.req_line("(a.args.len() as u64) < (1u64 << 40)", "proc_args_len(a) < 2^40");
                if self.ens {
                    body.push("let pruv_n: usize = a.args.len();".to_string());
                }
                body.push(format!("let pruv_r: {} = pruv_proc_args_push(a, arg);", A));
                body.extend(self.ens_line("pruv_r.args.len() == pruv_n + 1", "proc_args_len(result) == proc_args_len(a) + 1"));
                Ok(self.fn_text(name, &format!("a: {}, arg: &str", A), Some(A), &with(body, "pruv_r")))
            }
            "proc_args_len" => {
                let mut body = vec!["let pruv_r: i64 = a.args.len() as i64;".to_string()];
                body.extend(self.ens_line("pruv_r >= 0 && (pruv_r as u64) <= (1u64 << 40)", "0 <= result && result <= 2^40"));
                Ok(self.fn_text(name, &format!("a: &{}", A), Some("i64"), &with(body, "pruv_r")))
            }
            "proc_spawn" | "proc_spawn_quiet" | "proc_spawn_detached" | "proc_spawn_direct" => {
                let mut body = vec![format!("let pruv_r: {} = pruv_{}(program, args, cwd);", P, op)];
                if matches!(op, "proc_spawn_detached" | "proc_spawn_direct") {
                    body.extend(self.ens_line(
                        "!pruv_r.stdin_open && (0..=2).contains(&pruv_r.error) && pruv_proc_wf(&pruv_r)",
                        "closed stdin and success or spawn error",
                    ));
                } else {
                    body.extend(self.ens_line(
                        "if pruv_r.error == 0 { pruv_r.stdin_open } else { (pruv_r.error == 1 || pruv_r.error == 2) && pruv_proc_wf(&pruv_r) }",
                        "ok(result) && open(result) || !ok(result) && !open(result) && (err(result) == 1 || err(result) == 2)",
                    ));
                }
                body.extend(self.ens_line(
                    "pruv_r.stdout_buf.is_empty() && pruv_r.stderr_buf.is_empty() && !pruv_r.stdout_eof && !pruv_r.stderr_eof",
                    "both public buffers empty and both EOFs false",
                ));
                Ok(self.fn_text(name, &format!("program: &str, args: &{}, cwd: &str", A), Some(P), &with(body, "pruv_r")))
            }
            "proc_spawn_direct_env" | "proc_spawn_stream" | "proc_spawn_pty" | "proc_spawn_env" | "proc_spawn_env_quiet" => {
                let (dims, args) = if op == "proc_spawn_pty" { (", cols: i64, rows: i64", ", cols, rows") } else { ("", "") };
                let mut body = vec![format!("let pruv_r: {P} = pruv_{op}(program, args, cwd, env_names, env_values{args});")];
                let open = if op == "proc_spawn_direct_env" { "!pruv_r.stdin_open" } else { "pruv_r.stdin_open" };
                body.extend(self.ens_line(
                    &format!("pruv_proc_wf(&pruv_r) && if pruv_r.error == 0 {{ {open} }} else {{ pruv_r.error == 1 || pruv_r.error == 2 }}"),
                    "valid initial stdin state or spawn error",
                ));
                body.extend(self.ens_line(
                    "pruv_r.stdout_buf.is_empty() && pruv_r.stderr_buf.is_empty() && !pruv_r.stdout_eof && !pruv_r.stderr_eof",
                    "both public buffers empty and both EOFs false",
                ));
                Ok(self.fn_text(name, &format!("program: &str, args: &{}, cwd: &str, env_names: &{}, env_values: &{}{dims}", A, A, A), Some(P), &with(body, "pruv_r")))
            }
            "proc_write_str" | "proc_write_bytes" => {
                let text = op == "proc_write_str";
                let mut body = self.req_line("p.error == 0 && p.stdin_open", "proc_ok(p) && proc_stdin_open(p)");
                body.push(format!(
                    "let pruv_r: {} = pruv_proc_write(p, {});",
                    P,
                    if text { "text.as_bytes()" } else { "data" }
                ));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 || pruv_r.error == 4) && pruv_proc_wf(&pruv_r)",
                    "ok(result) || err(result) == 4",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("p: {}, {}", P, if text { "text: &str" } else { "data: &[u8]" }),
                    Some(P),
                    &with(body, "pruv_r"),
                ))
            }
            "proc_close_stdin" => {
                let mut body = self.req_line("p.error == 0 && p.stdin_open", "proc_ok(p) && proc_stdin_open(p)");
                body.push(format!("let pruv_r: {} = pruv_proc_close(p);", P));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 && !pruv_r.stdin_open) || (pruv_r.error == 4 && pruv_proc_wf(&pruv_r))",
                    "ok(result) && !open(result) || err(result) == 4",
                ));
                Ok(self.fn_text(name, &format!("p: {}", P), Some(P), &with(body, "pruv_r")))
            }
            "proc_read" => {
                let mut body = self.req_line("p.error == 0", "proc_ok(p)");
                body.extend(self.req_line("stream == 1 || stream == 2", "stream == 1 || stream == 2"));
                body.extend(self.req_line("0 < max && max <= (1i64 << 40)", "0 < max && max <= 2^40"));
                body.push(format!("let pruv_r: {} = pruv_proc_read(p, stream, max);", P));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 || pruv_r.error == 3) && pruv_proc_wf(&pruv_r)",
                    "ok(result) || err(result) == 3",
                ));
                body.extend(self.ens_line(
                    "pruv_r.error != 0 || { let pruv_s: usize = if stream == 1 { pruv_r.stdout_buf.len() } else { pruv_r.stderr_buf.len() }; let pruv_e: bool = if stream == 1 { pruv_r.stdout_eof } else { pruv_r.stderr_eof }; (pruv_s as i64) <= max && pruv_e == (pruv_s == 0) }",
                    "size(result, stream) <= max && eof(result, stream) == (size(result, stream) == 0)",
                ));
                Ok(self.fn_text(name, &format!("p: {}, stream: i64, max: i64", P), Some(P), &with(body, "pruv_r")))
            }
            "proc_read_all" => {
                let mut body = self.req_line("p.error == 0 && !p.stdin_open", "proc_ok(p) && !proc_stdin_open(p)");
                body.push(format!("let pruv_r: {} = pruv_proc_read_all(p);", P));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 && !pruv_r.stdin_open && pruv_r.stdout_eof && pruv_r.stderr_eof) || (pruv_r.error == 3 && pruv_proc_wf(&pruv_r))",
                    "ok(result) && both EOFs true || err(result) == 3",
                ));
                Ok(self.fn_text(name, &format!("p: {}", P), Some(P), &with(body, "pruv_r")))
            }
            "proc_bytes" => {
                let mut body = self.req_line("stream == 1 || stream == 2", "stream == 1 || stream == 2");
                body.push(format!("let pruv_r: {} = pruv_proc_buf(p, stream).clone();", VEC));
                body.extend(self.ens_line("pruv_r[..] == pruv_proc_buf(p, stream)[..]", "result is the public buffer of the stream"));
                Ok(self.fn_text(name, &format!("p: &{}, stream: i64", P), Some(VEC), &with(body, "pruv_r")))
            }
            "proc_wait" | "proc_kill" => {
                let mut body = vec![format!(
                    "let pruv_r: {} = pruv_proc_finish(p, {});",
                    RES,
                    if op == "proc_kill" { "true" } else { "false" }
                )];
                body.extend(self.ens_line(
                    "match pruv_r { Ok(_) => true, Err(pruv_e) => pruv_e >= 1 && pruv_e <= 6 }",
                    "Err carries an error code 1..6",
                ));
                Ok(self.fn_text(name, &format!("p: {}", P), Some(RES), &with(body, "pruv_r")))
            }
            "proc_ok" => Ok(self.fn_text(name, &format!("p: &{}", P), Some("bool"), &["p.error == 0".to_string()])),
            "proc_stdin_open" => Ok(self.fn_text(name, &format!("p: &{}", P), Some("bool"), &["p.stdin_open".to_string()])),
            "proc_error" => {
                let mut body = vec!["let pruv_r: i64 = p.error;".to_string()];
                body.extend(self.ens_line("0 <= pruv_r && pruv_r <= 6", "0 <= result && result <= 6"));
                Ok(self.fn_text(name, &format!("p: &{}", P), Some("i64"), &with(body, "pruv_r")))
            }
            "proc_eof" => {
                let mut body = self.req_line("stream == 1 || stream == 2", "stream == 1 || stream == 2");
                body.push(
                    "let pruv_r: bool = if stream == 1 { p.stdout_eof } else if stream == 2 { p.stderr_eof } else { pruv_g6_repr(\"stream\") };"
                        .to_string(),
                );
                body.push("pruv_r".to_string());
                Ok(self.fn_text(name, &format!("p: &{}, stream: i64", P), Some("bool"), &body))
            }
            "proc_size" => {
                let mut body = self.req_line("stream == 1 || stream == 2", "stream == 1 || stream == 2");
                body.push("let pruv_r: i64 = pruv_proc_buf(p, stream).len() as i64;".to_string());
                body.extend(self.ens_line("0 <= pruv_r && (pruv_r as u64) <= (1u64 << 40)", "0 <= result && result <= 2^40"));
                Ok(self.fn_text(name, &format!("p: &{}, stream: i64", P), Some("i64"), &with(body, "pruv_r")))
            }
            "proc_byte" => {
                let cond = "(stream == 1 || stream == 2) && i >= 0 && (i as u64) < (pruv_proc_buf(p, stream).len() as u64)";
                let mut body = self.req_line(cond, "valid stream and 0 <= i && i < proc_size(p, stream)");
                body.push("let pruv_b: &::std::vec::Vec<u8> = pruv_proc_buf(p, stream);".to_string());
                body.push(
                    "let pruv_k: usize = if i >= 0 && (i as u64) < (pruv_b.len() as u64) { i as usize } else { pruv_g6_repr(\"index\") };"
                        .to_string(),
                );
                body.push("let pruv_r: i64 = pruv_b[pruv_k] as i64;".to_string());
                body.extend(self.ens_line("0 <= pruv_r && pruv_r <= 255", "0 <= result && result <= 255"));
                Ok(self.fn_text(name, &format!("p: &{}, stream: i64, i: i64", P), Some("i64"), &with(body, "pruv_r")))
            }
            other => Err(format!("codegen: unknown catalog operation {}", other)),
        }
    }

    /// G10 net: thin helpers over the Socket / Listener runtime (codegen.rs NET_PRELUDE). Failure stays in the owned
    /// handle; runtime requires follow --foreign-checks, the ensures (mode all) re-check the public state of the result.
    fn net_text(&self, op: &str, name: &str) -> R<String> {
        const S: &str = "pruv_Socket";
        const L: &str = "pruv_Listener";
        const RES: &str = "::std::result::Result<i64, i64>";
        const VEC: &str = "::std::vec::Vec<u8>";
        let with = |mut body: Vec<String>, last: &str| -> Vec<String> {
            body.push(last.to_string());
            body
        };
        // mode all: the entry state the preservation ensures compare against
        let snap: Vec<String> = if self.ens {
            vec![
                "pruv_g6_charge(&mut pruv_budget, s.buf.len());".to_string(),
                "let pruv_sb: ::std::vec::Vec<u8> = s.buf.clone();".to_string(),
                "let pruv_se: bool = s.eof;".to_string(),
                "let pruv_sw: bool = s.write_open;".to_string(),
            ]
        } else {
            Vec::new()
        };
        let keep = "pruv_r.eof == pruv_se && pruv_r.buf == pruv_sb";
        // the reads replace the buffer: only the flags are compared, no buffer copy is charged
        let snap_flags: Vec<String> = snap.iter().skip(2).cloned().collect();
        match op {
            "net_listen" => {
                let mut body =
                    self.req_line("port >= 0 && port <= 65535", "0 <= port && port <= 65535");
                body.push(format!("let pruv_r: {} = pruv_net_listen(host, port);", L));
                body.extend(self.ens_line(
                    "pruv_net_lwf(&pruv_r)",
                    "lok(result) && 1 <= port(result) && port(result) <= 65535 || !lok(result) && port(result) == 0",
                ));
                Ok(self.fn_text(
                    name,
                    "host: &str, port: i64",
                    Some(L),
                    &with(body, "pruv_r"),
                ))
            }
            "net_accept" => {
                let mut body = self.req_line("l.error == 0", "lok(l)");
                body.push(format!("let pruv_r: {} = pruv_net_accept(l);", S));
                body.extend(self.ens_line(
                    "(if pruv_r.error == 0 { pruv_r.write_open } else { pruv_r.error == 5 }) && pruv_net_wf(&pruv_r) && pruv_r.buf.is_empty() && !pruv_r.eof",
                    "ok(result) && open(result) || err(result) == 5, empty buffer, EOF false",
                ));
                Ok(self.fn_text(name, &format!("l: &{}", L), Some(S), &with(body, "pruv_r")))
            }
            "net_listener_close" => {
                let mut body = vec![format!("let pruv_r: {} = pruv_net_lclose(l);", RES)];
                body.extend(self.ens_line(
                    "match pruv_r { Ok(pruv_v) => pruv_v == 0, Err(pruv_e) => pruv_e >= 1 && pruv_e <= 2 }",
                    "Ok(0) or Err carries a listener error code 1..2",
                ));
                Ok(self.fn_text(name, &format!("l: {}", L), Some(RES), &with(body, "pruv_r")))
            }
            "net_connect" => {
                let mut body =
                    self.req_line("port >= 1 && port <= 65535", "1 <= port && port <= 65535");
                body.push(format!("let pruv_r: {} = pruv_net_connect(host, port);", S));
                body.extend(self.ens_line(
                    "(if pruv_r.error == 0 { pruv_r.write_open } else { pruv_r.error == 1 || pruv_r.error == 2 }) && pruv_net_wf(&pruv_r) && pruv_r.buf.is_empty() && !pruv_r.eof",
                    "ok(result) && open(result) || err(result) == 1 || err(result) == 2, empty buffer, EOF false",
                ));
                Ok(self.fn_text(
                    name,
                    "host: &str, port: i64",
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
            "net_write_str" | "net_write_bytes" => {
                let text = op == "net_write_str";
                let mut body = self.req_line("s.error == 0 && s.write_open", "ok(s) && open(s)");
                body.extend(snap.iter().cloned());
                body.push(format!(
                    "let pruv_r: {} = pruv_net_write(s, {});",
                    S,
                    if text { "text.as_bytes()" } else { "data" }
                ));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 || pruv_r.error == 4 || pruv_r.error == 6) && pruv_net_wf(&pruv_r)",
                    "ok(result) || err(result) == 4 || err(result) == 6",
                ));
                body.extend(self.ens_line(
                    &format!(
                        "pruv_r.error != 0 || (pruv_r.write_open == pruv_sw && {})",
                        keep
                    ),
                    "write-open, buffer and EOF preserved",
                ));
                Ok(self.fn_text(
                    name,
                    &format!(
                        "s: {}, {}",
                        S,
                        if text { "text: &str" } else { "data: &[u8]" }
                    ),
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
            "net_shutdown_write" => {
                let mut body = self.req_line("s.error == 0 && s.write_open", "ok(s) && open(s)");
                body.extend(snap.iter().cloned());
                body.push(format!("let pruv_r: {} = pruv_net_shutdown(s);", S));
                body.extend(self.ens_line(
                    "!pruv_r.write_open && (pruv_r.error == 0 || (pruv_r.error == 4 && pruv_net_wf(&pruv_r)))",
                    "!open(result) && (ok(result) || err(result) == 4)",
                ));
                body.extend(self.ens_line(
                    &format!("pruv_r.error != 0 || ({})", keep),
                    "buffer and EOF preserved",
                ));
                Ok(self.fn_text(name, &format!("s: {}", S), Some(S), &with(body, "pruv_r")))
            }
            "net_set_timeout" => {
                let mut body = self.req_line("s.error == 0", "ok(s)");
                body.extend(
                    self.req_line("ms >= 0 && ms <= 86400000", "0 <= ms && ms <= 86400000"),
                );
                body.extend(snap.iter().cloned());
                body.push(format!("let pruv_r: {} = pruv_net_set_timeout(s, ms);", S));
                body.extend(self.ens_line(
                    "pruv_r.error == 0 || (pruv_r.error == 4 && pruv_net_wf(&pruv_r))",
                    "ok(result) || err(result) == 4",
                ));
                body.extend(self.ens_line(
                    &format!(
                        "pruv_r.error != 0 || (pruv_r.write_open == pruv_sw && {})",
                        keep
                    ),
                    "write-open, buffer and EOF preserved",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("s: {}, ms: i64", S),
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
            "net_read" => {
                let mut body = self.req_line("s.error == 0", "ok(s)");
                body.extend(
                    self.req_line("0 < max && max <= (1i64 << 40)", "0 < max && max <= 2^40"),
                );
                body.extend(snap_flags.iter().cloned());
                body.push(format!("let pruv_r: {} = pruv_net_read(s, max);", S));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 || pruv_r.error == 3 || pruv_r.error == 6) && pruv_net_wf(&pruv_r)",
                    "ok(result) || err(result) == 3 || err(result) == 6",
                ));
                body.extend(self.ens_line(
                    "pruv_r.error != 0 || ((pruv_r.buf.len() as u64) <= (max as u64) && pruv_r.eof == pruv_r.buf.is_empty() && pruv_r.write_open == pruv_sw && (!pruv_se || pruv_r.buf.is_empty()))",
                    "size(result) <= max && eof(result) == (size(result) == 0), write-open preserved",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("s: {}, max: i64", S),
                    Some(S),
                    &with(body, "pruv_r"),
                ))
            }
            "net_read_all" => {
                let mut body = self.req_line("s.error == 0", "ok(s)");
                body.extend(snap_flags.iter().cloned());
                body.push(format!("let pruv_r: {} = pruv_net_read_all(s);", S));
                body.extend(self.ens_line(
                    "(pruv_r.error == 0 && pruv_r.eof && pruv_r.write_open == pruv_sw) || ((pruv_r.error == 3 || pruv_r.error == 6) && pruv_net_wf(&pruv_r))",
                    "ok(result) && eof(result) || err(result) == 3 || err(result) == 6",
                ));
                Ok(self.fn_text(name, &format!("s: {}", S), Some(S), &with(body, "pruv_r")))
            }
            "net_bytes" => {
                let mut body = vec![format!("let pruv_r: {} = s.buf.clone();", VEC)];
                body.extend(
                    self.ens_line("pruv_r[..] == s.buf[..]", "result is the public buffer"),
                );
                Ok(self.fn_text(
                    name,
                    &format!("s: &{}", S),
                    Some(VEC),
                    &with(body, "pruv_r"),
                ))
            }
            "net_close" => {
                let mut body = vec![format!("let pruv_r: {} = pruv_net_close(s);", RES)];
                body.extend(self.ens_line(
                    "match pruv_r { Ok(pruv_v) => pruv_v == 0, Err(pruv_e) => pruv_e >= 1 && pruv_e <= 6 }",
                    "Ok(0) or Err carries an error code 1..6",
                ));
                Ok(self.fn_text(name, &format!("s: {}", S), Some(RES), &with(body, "pruv_r")))
            }
            "net_ok" => Ok(self.fn_text(
                name,
                &format!("s: &{}", S),
                Some("bool"),
                &["s.error == 0".to_string()],
            )),
            "net_write_open" => Ok(self.fn_text(
                name,
                &format!("s: &{}", S),
                Some("bool"),
                &["s.write_open".to_string()],
            )),
            "net_eof" => Ok(self.fn_text(
                name,
                &format!("s: &{}", S),
                Some("bool"),
                &["s.eof".to_string()],
            )),
            "net_error" => {
                let mut body = vec!["let pruv_r: i64 = s.error;".to_string()];
                body.extend(
                    self.ens_line("0 <= pruv_r && pruv_r <= 6", "0 <= result && result <= 6"),
                );
                Ok(self.fn_text(
                    name,
                    &format!("s: &{}", S),
                    Some("i64"),
                    &with(body, "pruv_r"),
                ))
            }
            "net_size" => {
                let mut body = vec!["let pruv_r: i64 = s.buf.len() as i64;".to_string()];
                body.extend(self.ens_line(
                    "0 <= pruv_r && (pruv_r as u64) <= (1u64 << 40)",
                    "0 <= result && result <= 2^40",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("s: &{}", S),
                    Some("i64"),
                    &with(body, "pruv_r"),
                ))
            }
            "net_byte" => {
                let cond = "i >= 0 && (i as u64) < (s.buf.len() as u64)";
                let mut body = self.req_line(cond, "0 <= i && i < net_size(s)");
                body.push(format!("let pruv_k: usize = if {} {{ i as usize }} else {{ pruv_g6_repr(\"index\") }};", cond));
                body.push("let pruv_r: i64 = s.buf[pruv_k] as i64;".to_string());
                body.extend(self.ens_line(
                    "0 <= pruv_r && pruv_r <= 255",
                    "0 <= result && result <= 255",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("s: &{}, i: i64", S),
                    Some("i64"),
                    &with(body, "pruv_r"),
                ))
            }
            "net_listener_ok" => Ok(self.fn_text(
                name,
                &format!("l: &{}", L),
                Some("bool"),
                &["l.error == 0".to_string()],
            )),
            "net_listener_error" => {
                let mut body = vec!["let pruv_r: i64 = l.error;".to_string()];
                body.extend(
                    self.ens_line("0 <= pruv_r && pruv_r <= 2", "0 <= result && result <= 2"),
                );
                Ok(self.fn_text(
                    name,
                    &format!("l: &{}", L),
                    Some("i64"),
                    &with(body, "pruv_r"),
                ))
            }
            "net_listener_port" => {
                let mut body = vec!["let pruv_r: i64 = l.port;".to_string()];
                body.extend(self.ens_line(
                    "(l.error == 0 && pruv_r >= 1 && pruv_r <= 65535) || (l.error != 0 && pruv_r == 0)",
                    "ok implies 1 <= result && result <= 65535; failed implies result == 0",
                ));
                Ok(self.fn_text(
                    name,
                    &format!("l: &{}", L),
                    Some("i64"),
                    &with(body, "pruv_r"),
                ))
            }
            other => Err(format!("codegen: unknown catalog operation {}", other)),
        }
    }

    // ------------------------------------------------------------------ contract-only scan (requires)
    pub fn map_updated_helper(&mut self, kt: &GType, vt: &GType, src: &[GType]) -> R<String> {
        let mut name = String::from("pruv_g6_map_updated");
        for t in src {
            name.push_str("__");
            name.push_str(&encode(&safe_type_cow(t))?); // G4: nominal identities use their [0-9A-Za-z_] encoding
        }
        // G4b-2: every request counts for the package (the global catalog below only keeps the first use)
        self.record_pkg_catalog("map_updated", src.iter().map(format_type).collect());
        if self.has_item(&name) {
            return Ok(name);
        }
        self.op = "map_updated".to_string();
        let m = rty_g(
            &GType::new(
                "hashmap",
                [kt.clone(), vt.clone()]
                    .into_iter()
                    .chain(src.iter().skip(2).cloned())
                    .collect(),
            ),
            false,
        );
        let k = rty_g(kt, false);
        let keyconv = if *kt == GType::i64() {
            "i64::try_from(pruv_kk).ok()"
        } else {
            "Some(pruv_kk)"
        };
        let l: Vec<String> = vec![
            ALLOW_G6.to_string(),
            "#[inline(always)]".to_string(),
            format!(
                "fn {}(pruv_after: &{}, pruv_before: &{}, pruv_kk: {}, pruv_vv: {}, pruv_budget: &mut i64) -> bool {{",
                name,
                m,
                m,
                try_cty_g(kt)?,
                try_cty_g(vt)?
            ),
            format!("    let pruv_nk: {} = match {} {{ Some(pruv_x) => pruv_x, None => return false }};", k, keyconv),
            "    let pruv_was: bool = pruv_before.contains_key(&pruv_nk);".to_string(),
            "    if pruv_after.len() != pruv_before.len() + (if pruv_was { 0 } else { 1 }) { return false; }".to_string(),
            format!(
                "    match pruv_after.get(&pruv_nk) {{ Some(pruv_a) => {{ if !({} == pruv_vv) {{ return false; }} }} None => {{ return false; }} }}",
                try_conv_g(vt, "(*pruv_a)")?
            ),
            "    for (pruv_bk, pruv_bv) in pruv_before.iter() {".to_string(),
            "        *pruv_budget -= 1; if *pruv_budget < 0 { pruv_ud(\"contract iteration budget exceeded\"); }".to_string(),
            "        if *pruv_bk != pruv_nk {".to_string(),
            format!(
                "            match pruv_after.get(pruv_bk) {{ Some(pruv_av) => {{ if !({} == {}) {{ return false; }} }} None => {{ return false; }} }}",
                try_conv_g(vt, "(*pruv_av)")?,
                try_conv_g(vt, "(*pruv_bv)")?
            ),
            "        }".to_string(),
            "    }".to_string(),
            "    true".to_string(),
            "}".to_string(),
        ];
        self.items
            .push((name.clone(), format!("{}\n", l.join("\n"))));
        self.catalog.push((
            "map_updated".to_string(),
            src.iter().map(format_type).collect(),
        ));
        Ok(name)
    }
}

// ---------------------------------------------------------------------- manifest JSON
// Python json.dumps(doc, sort_keys=True, indent=2, ensure_ascii=False)

pub enum J {
    Str(String),
    I(i64),
    B(bool),
    A(Vec<J>),
    O(Vec<(String, J)>),
}

impl J {
    pub fn s(x: &str) -> J {
        J::Str(x.to_string())
    }
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn dump_json(j: &J, level: usize, out: &mut String) {
    match j {
        J::Str(s) => json_str(out, s),
        J::I(n) => out.push_str(&n.to_string()),
        J::B(b) => out.push_str(if *b { "true" } else { "false" }),
        J::A(xs) => {
            if xs.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (i, x) in xs.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&"  ".repeat(level + 1));
                dump_json(x, level + 1, out);
            }
            out.push('\n');
            out.push_str(&"  ".repeat(level));
            out.push(']');
        }
        J::O(es) => {
            if es.is_empty() {
                out.push_str("{}");
                return;
            }
            let mut sorted: Vec<&(String, J)> = es.iter().collect();
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            out.push_str("{\n");
            for (i, (k, v)) in sorted.into_iter().map(|e| (&e.0, &e.1)).enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&"  ".repeat(level + 1));
                json_str(out, k);
                out.push_str(": ");
                dump_json(v, level + 1, out);
            }
            out.push('\n');
            out.push_str(&"  ".repeat(level));
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_process_arg_fallbacks() {
        // The frontend rejects invalid UTF-8 and metered catalog calls before emission.
        let literal = |value: &[u8]| {
            Expr::StrLit(crate::ast::StrLit {
                line: 1,
                col: 1,
                value: value.to_vec(),
                ty: None,
                empty: false,
            })
        };
        assert_eq!(short_process_arg(&literal(b"abc"), true), None);
        assert_eq!(short_process_arg(&literal(&[0xff]), false), None);
        assert!(short_process_arg(&literal(b"abc"), false).is_some());
    }

    #[test]
    fn proc_run_is_a_catalog_call() {
        let mut data = crate::codegen::TrustData::default();
        let mut fg = ForeignGen::new("requires", 0);
        fg.record_pkg_catalog("proc_spawn", vec![]);
        data.catalog = fg.pkg_catalog().clone();
        assert!(!data.uses_proc_run());
        fg.cur_pkg = Some("other".into());
        fg.record_pkg_catalog("proc_run", vec![]);
        data.catalog = fg.pkg_catalog().clone();
        assert!(fg.called.is_empty());
        assert!(data.uses_proc_run());
    }

    #[test]
    fn json_layout() {
        let doc = J::O(vec![
            ("b".to_string(), J::A(vec![])),
            (
                "a".to_string(),
                J::A(vec![J::s("x\"é"), J::B(true), J::I(3)]),
            ),
        ]);
        let mut out = String::new();
        dump_json(&doc, 0, &mut out);
        assert_eq!(
            out,
            "{\n  \"a\": [\n    \"x\\\"é\",\n    true,\n    3\n  ],\n  \"b\": []\n}"
        );
    }
}

/// R-6g9-18: `fn name(..)` -> `fn name<'a>(..)` and every whole-word `ty` -> `ty<'a>`.
fn with_lifetime(text: &str, name: &str, ty: &str) -> String {
    let text = text.replacen(&format!("fn {name}("), &format!("fn {name}<'a>("), 1);
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text.as_str();
    while let Some(i) = rest.find(ty) {
        let before = rest[..i].chars().next_back();
        let after = rest[i + ty.len()..].chars().next();
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        out.push_str(&rest[..i + ty.len()]);
        if !word(before) && !word(after) {
            out.push_str("<'a>");
        }
        rest = &rest[i + ty.len()..];
    }
    out.push_str(rest);
    out
}

const WINDOWS_PIPE: &str = r#"
        const IO_INCOMPLETE: i32 = 996;
        const IO_PENDING: i32 = 997;

        #[repr(C)]
        #[derive(Default)]
        struct Overlapped {
            internal: usize,
            high: usize,
            offset: [u32; 2],
            event: RawHandle,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateEventW(attr: RawHandle, manual: i32, initial: i32, name: *const u16) -> RawHandle;
            fn ReadFile(h: RawHandle, buf: *mut u8, n: u32, done: *mut u32, op: *mut Overlapped) -> i32;
            fn WriteFile(h: RawHandle, buf: *const u8, n: u32, done: *mut u32, op: *mut Overlapped) -> i32;
            fn CancelIoEx(h: RawHandle, op: *mut Overlapped) -> i32;
            fn GetOverlappedResult(h: RawHandle, op: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
        }

        fn pipe_closed(code: Option<i32>) -> bool {
            matches!(code, Some(109 | 232 | 233))
        }

        struct Pipe<'a> {
            handle: OwnedHandle,
            event: OwnedHandle,
            op: &'a UnsafeCell<Overlapped>,
            active: bool,
            write: bool,
        }

        impl<'a> Pipe<'a> {
            fn new(handle: OwnedHandle, write: bool, op: &'a UnsafeCell<Overlapped>) -> Result<Self, i64> {
                let raw = unsafe { CreateEventW(null_mut(), 1, 0, null()) };
                if raw.is_null() {
                    return Err(if write { 4 } else { 3 });
                }
                Ok(Self {
                    handle,
                    event: unsafe { OwnedHandle::from_raw_handle(raw) },
                    op,
                    active: false,
                    write,
                })
            }

            fn operation(event: RawHandle) -> Overlapped {
                Overlapped {
                    internal: 0,
                    high: 0,
                    offset: [0; 2],
                    event,
                }
            }

            fn error(&self) -> i64 {
                if self.write {
                    4
                } else {
                    3
                }
            }

            unsafe fn post(&mut self, buf: *mut u8, len: usize) -> Result<bool, i64> {
                debug_assert!(!self.active && (1..=CHUNK).contains(&len));
                let op = self.op.get();
                let handle = self.handle.as_raw_handle();
                let ok = unsafe {
                    op.write(Self::operation(self.event.as_raw_handle()));
                    if self.write {
                        WriteFile(handle, buf.cast_const(), len as u32, null_mut(), op)
                    } else {
                        ReadFile(handle, buf, len as u32, null_mut(), op)
                    }
                };
                if ok == 0 {
                    let code = io::Error::last_os_error().raw_os_error();
                    if code != Some(IO_PENDING) {
                        return if pipe_closed(code) {
                            Ok(false)
                        } else {
                            Err(self.error())
                        };
                    }
                }
                self.active = true;
                Ok(true)
            }

            fn complete(&mut self) -> Result<Option<usize>, i64> {
                let mut n = 0;
                let ok = unsafe {
                    GetOverlappedResult(self.handle.as_raw_handle(), self.op.get(), &mut n, 0)
                };
                if ok != 0 {
                    self.active = false;
                    return Ok(Some(n as usize));
                }
                let code = io::Error::last_os_error().raw_os_error();
                self.active = matches!(code, Some(IO_INCOMPLETE | IO_PENDING));
                if pipe_closed(code) {
                    Ok(None)
                } else {
                    Err(self.error())
                }
            }
        }

        impl Drop for Pipe<'_> {
            fn drop(&mut self) {
                if self.active {
                    let h = self.handle.as_raw_handle();
                    let op = self.op.get();
                    let mut n = 0;
                    unsafe {
                        CancelIoEx(h, op);
                        GetOverlappedResult(h, op, &mut n, 1);
                    }
                }
            }
        }

"#;

// Capture dispatch is local to each emitted worker. The UTF-8 decoder consumes
// borrowed chunks. The binary sink can lend spare capacity directly to read.
const CAPTURE: &str = r#"
    #[cfg(target_os = "macos")]
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Event { ident: u64, filter: i16, flags: u16, fflags: u32, data: i64, udata: u64, ext: [u64; 2] }
    #[cfg(target_os = "macos")]
    #[repr(C)]
    struct Timespec { sec: i64, nsec: i64 }
    #[cfg(target_os = "macos")]
    unsafe extern "C" {
        fn kqueue() -> i32;
        fn kevent64(q: i32, changes: *const Event, n: i32, events: *mut Event, count: i32,
                    flags: u32, timeout: *const Timespec) -> i32;
    }

    #[cfg(target_os = "macos")]
    fn exit_queue() -> Result<::std::os::fd::OwnedFd, i64> {
        use ::std::os::fd::{FromRawFd, OwnedFd};
        unsafe extern "C" { fn fcntl(fd: i32, op: i32, ...) -> i32; }
        let fd = unsafe { kqueue() };
        if fd < 0 { return Err(5); }
        let queue = unsafe { OwnedFd::from_raw_fd(fd) };
        if unsafe { fcntl(fd, 2, 1) } < 0 { return Err(5); }
        Ok(queue)
    }
    #[cfg(target_os = "macos")]
    fn exit_event(pid: u32) -> Event {
        Event { ident: pid as u64, filter: -5, flags: 0x11, fflags: 0x80000000, ..Default::default() }
    }
    #[cfg(target_os = "macos")]
    fn already_exited(error: &io::Error) -> bool { error.raw_os_error() == Some(3) }
    #[cfg(all(unix, not(target_os = "macos")))]
    fn pidfd(pid: u32) -> Option<::std::os::fd::OwnedFd> {
        #[cfg(all(target_os = "linux", any(target_arch="x86_64",target_arch="x86",target_arch="aarch64",target_arch="arm",target_arch="riscv64")))]
        {
            use ::std::os::{fd::{FromRawFd, OwnedFd}, raw::c_long};
            unsafe extern "C" { fn syscall(number: c_long, ...) -> c_long; }
            let fd = unsafe { syscall(434, pid, 0u32) } as i32; // pidfd_open
            if fd >= 0 { return Some(unsafe { OwnedFd::from_raw_fd(fd) }); }
        }
        None
    }
    fn remaining(deadline: Instant) -> Result<Duration, i64> {
        deadline.checked_duration_since(Instant::now()).ok_or(7)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[allow(dead_code)]
    fn notify_exit(pid: u32, mut tx: ::std::os::unix::net::UnixStream) {
        use ::std::io::Write;
        unsafe extern "C" { fn waitid(kind: i32, id: u32, info: *mut u64, flags: i32) -> i32; }
        let mut info = [0u64; 32];
        loop {
            if unsafe { waitid(1, pid, info.as_mut_ptr(), 4 | 0x01000000) } == 0 {
                let _ = tx.write_all(&[1]);
                break;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted { break; }
        }
    }

    #[cfg(windows)]
    fn wait_handles(handles: &[::std::os::windows::io::RawHandle], deadline: Instant, error: i64) -> Result<usize, i64> {
        use ::std::os::windows::io::RawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn WaitForMultipleObjects(n: u32, handles: *const RawHandle, all: i32, ms: u32) -> u32;
        }
        loop {
            let ms = remaining(deadline)?.as_nanos().div_ceil(1_000_000).min((u32::MAX - 1) as u128);
            let n = handles.len() as u32;
            let result = unsafe { WaitForMultipleObjects(n, handles.as_ptr(), 0, ms as u32) };
            if result < n { return remaining(deadline).map(|_| result as usize); }
            if result != 258 { return Err(error); } // WAIT_TIMEOUT, possibly a capped slice
        }
    }

    trait CaptureSink {
        fn accept(&mut self, i: usize, bytes: &[u8]) -> Result<(), i64>;
        #[cfg(unix)]
        fn direct(&mut self) -> Option<(&mut Vec<u8>, &mut usize, &mut i64)> { None }
    }
    impl<F: FnMut(usize, &[u8]) -> Result<(), i64>> CaptureSink for F {
        fn accept(&mut self, i: usize, bytes: &[u8]) -> Result<(), i64> { self(i, bytes) }
    }
    #[cfg(unix)]
    #[inline(never)]
    fn capture_chunk<const N: usize>(fd: i32, i: usize, sink: &mut impl CaptureSink) -> Result<usize, i64> {
        use ::std::mem::MaybeUninit;
        fn read_into(fd: i32, buf: &mut [MaybeUninit<u8>]) -> Result<usize, i64> {
            unsafe extern "C" { fn read(fd: i32, buf: *mut ::std::ffi::c_void, count: usize) -> isize; }
            let n = unsafe { read(fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n >= 0 { return Ok(n as usize); }
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted { return Ok(usize::MAX); }
            Err(3)
        }
        let mut limit = N;
        if i == 0 {
            if let Some((out, left, total)) = sink.direct() {
                if *left > 0 {
                    if out.capacity() == out.len() { out.reserve((*left).min(N)); }
                    let size = (out.capacity() - out.len()).min(*left).min(65536);
                    let n = read_into(fd, &mut out.spare_capacity_mut()[..size])?;
                    if n != usize::MAX {
                        // read initialized exactly the returned prefix.
                        unsafe { out.set_len(out.len() + n); }
                        *left -= n;
                        *total += n as i64;
                    }
                    return Ok(n);
                }
                limit = 1;
            }
        }
        let mut buf = [MaybeUninit::<u8>::uninit(); N];
        let n = read_into(fd, &mut buf[..limit])?;
        if n != usize::MAX {
            sink.accept(i, unsafe { ::std::slice::from_raw_parts(buf.as_ptr().cast(), n) })?;
        }
        Ok(n)
    }
"#;

// Emit only for proc_run. The Rust backend and the LLVM shim share the same worker.
fn proc_runtime(hook: &str, path: &str) -> String {
    use crate::codegen::async_filter;
    let src = if path == "loop" {
        &PROC_RUN[PROC_RUN.find("//@path task fn pruv_proc_run").unwrap()..]
    } else {
        PROC_RUN
    };
    async_filter(&async_filter(src, hook, "//@hook"), path, "//@path")
        .replace("//@capture", CAPTURE)
        .replace("//@pipe", WINDOWS_PIPE)
}

pub(crate) fn loop_capture() -> String {
    proc_runtime(
        &std::env::var("PRUV_PROC_TEST_HOOK").unwrap_or_default(),
        "loop",
    )
}

const PROC_RUN: &str = r#"
// External-string entries share at most one vacant allocation across workers.
// Match the allocation and capacity of the last eligible command result.
// Its address is only an identity check, never dereferenced or sent to JS.
#[allow(dead_code)]
pub(crate) mod pruv_proc_output {
    use ::std::{cell::Cell, string::String, sync::Mutex, time::{Duration, Instant}, vec::Vec};

    const REUSE_AFTER: usize = 128 * 1024;
    // Bound total idle storage independently of the command's requested cap.
    const MAX_RETAINED: usize = 2 * 1024 * 1024;
    const TTL: Duration = Duration::from_secs(5);
    static SPARE: Mutex<Option<(Instant, Vec<u8>)>> = Mutex::new(None);
    //@hook reuse pub(crate) fn spare() -> ::std::sync::MutexGuard<'static, Option<(Instant, Vec<u8>)>> { SPARE.lock().unwrap() }
    // A zero address cannot match a live String. During capture, distinguish
    // an ordinary result from a checked-out spare until finish records it.
    ::std::thread_local! { static OUTPUT: Cell<Option<(usize, usize)>> = const { Cell::new(None) }; }

    #[cfg(windows)]
    const FROM_SPARE: (usize, usize) = (0, MAX_RETAINED);

    // Hosts opt in on the JS thread before handing out the first
    // recyclable result. Unmanaged hosts retain lazy expiry on access.
    use ::std::sync::atomic::{AtomicU8, Ordering};
    const LAZY: u8 = 0;
    const ARMED: u8 = 1;
    const CLOSED: u8 = 2;
    static WATCH: AtomicU8 = AtomicU8::new(LAZY);

    // Only the owner schedules a wakeup. Drop on setup failure, host
    // shutdown or an empty timer tick, before closing the host handle.
    #[must_use]
    pub(crate) struct Alarm(());
    impl Alarm {
        pub(crate) fn claim() -> Option<Self> {
            if WATCH.swap(ARMED, Ordering::AcqRel) == ARMED { None } else { Some(Self(())) }
        }
        pub(crate) fn delay() -> Duration { TTL }
        pub(crate) fn remaining(&self) -> Option<Duration> {
            expire(&mut SPARE.lock().unwrap_or_else(|p| p.into_inner()))
        }
    }
    impl Drop for Alarm {
        fn drop(&mut self) {
            let mut slot = SPARE.lock().unwrap_or_else(|p| p.into_inner());
            // A concurrent finalizer either returned before this clear or
            // observes CLOSED under the same mutex and releases its bytes.
            slot.take();
            WATCH.store(CLOSED, Ordering::Release);
        }
    }

    fn expire(slot: &mut Option<(Instant, Vec<u8>)>) -> Option<Duration> {
        let age = slot.as_ref()?.0.elapsed();
        if age < TTL { return Some(TTL - age); }
        slot.take();
        None
    }

    pub(crate) struct Scope(Option<(usize, usize)>);
    impl Drop for Scope {
        fn drop(&mut self) {
            OUTPUT.set(self.0);
            if let Ok(mut slot) = SPARE.try_lock() { expire(&mut slot); }
        }
    }

    pub(crate) fn enter() -> Scope {
        if let Ok(mut slot) = SPARE.try_lock() { expire(&mut slot); }
        Scope(OUTPUT.replace(Some((0, 0))))
    }

    // Keep the encoding check and copy off the small and large result paths.
    #[cfg(windows)]
    #[inline(never)]
    fn compact(text: &mut String) {
        let len = text.len();
        let bytes = text.as_bytes();
        // The host keeps long ASCII prefixes and Latin-1 in byte form.
        // Count UTF-16 units while checking the same bytes. Every lead
        // contributes one unit and a four-byte scalar needs one more.
        let (prefix, rest) = bytes.split_at((len / 5 * 4 + 1).min(len));
        let mut widest = 0u8;
        let mut units = 0usize;
        for part in [prefix, rest] {
            let (blocks, tail) = part.as_chunks::<64>();
            for block in blocks {
                // At most 128 units per block. Keep the reduction byte-wide.
                let mut count = 0u8;
                let mut high = 0u8;
                for &b in block {
                    high = high.max(b);
                    count += u8::from(b & 0xc0 != 0x80) + u8::from(b >= 0xf0);
                }
                widest = widest.max(high);
                units += usize::from(count);
            }
            for &b in tail {
                widest = widest.max(b);
                units += usize::from(b & 0xc0 != 0x80) + usize::from(b >= 0xf0);
            }
            if widest < 0x80 { break; }
        }
        let target = if widest < 0xc4 { len } else { len.max(units * 2) };
        if OUTPUT.get() == Some(FROM_SPARE) {
            let mut result = String::with_capacity(target);
            result.push_str(text);
            recycle(::std::mem::replace(text, result).into_bytes());
        } else {
            text.shrink_to(target);
        }
    }

    pub(super) fn finish(cap: i64, result: &mut Result<String, i64>) {
        if OUTPUT.get().is_some() {
            #[cfg(windows)]
            if let Ok(text) = result {
                if text.capacity() == MAX_RETAINED && text.len() <= MAX_RETAINED / 4 {
                    compact(text);
                }
            }
            OUTPUT.set(Some(match result {
                Ok(text) if text.capacity() as u64 == cap as u64 => (text.as_ptr().addr(), text.capacity()),
                _ => (0, 0),
            }));
        }
    }

    fn recycle(mut bytes: Vec<u8>) {
        if bytes.capacity() > MAX_RETAINED { return; }
        bytes.clear();
        if let Ok(mut slot) = SPARE.try_lock() {
            if WATCH.load(Ordering::Acquire) == CLOSED { return; }
            let now = Instant::now();
            if let Some((at, old)) = slot.as_mut() {
                if old.capacity() == bytes.capacity() && now.duration_since(*at) < TTL {
                    *at = now;
                    return;
                }
            }
            *slot = Some((now, bytes));
        }
    }

    impl Scope {
        pub(crate) fn recycler(&self, text: &String) -> Option<fn(Vec<u8>)> { Self::current(text) }
        pub(crate) fn current(text: &String) -> Option<fn(Vec<u8>)> {
            if text.len() > REUSE_AFTER && text.capacity() <= MAX_RETAINED
                && OUTPUT.get() == Some((text.as_ptr().addr(), text.capacity())) {
                Some(recycle)
            } else { None }
        }
    }

    pub(super) fn grow(text: &mut String, additional: usize, remaining: u64) {
        let limit = text.len() as u64 + remaining;
        let needed = text.len() + additional;
        let eligible = needed > REUSE_AFTER && limit <= MAX_RETAINED as u64 && OUTPUT.get().is_some();
        // On Windows the heap can retain the old 256 and 512 KiB buffers
        // after relocation. Go straight to the ceiling at the first reuse
        // probe, without charging small outputs for a full allocation.
        let large = eligible && limit == MAX_RETAINED as u64
            && (cfg!(windows) || needed > MAX_RETAINED / 4);
        // Probe once on crossing the reuse threshold, then only before a full allocation.
        let spare = if eligible && (text.capacity() <= REUSE_AFTER || large) {
            SPARE.try_lock().ok().and_then(|mut slot| {
                expire(&mut slot);
                slot.take_if(|(_, bytes)| bytes.capacity() == limit as usize)
            })
        } else { None };
        if let Some((_, bytes)) = spare {
            #[cfg(windows)]
            if bytes.capacity() == MAX_RETAINED { OUTPUT.set(Some(FROM_SPARE)); }
            // Recycled vectors have length zero, even after UTF-16 output.
            let mut next = String::from_utf8(bytes).unwrap();
            next.push_str(text);
            *text = next;
        } else if large {
            text.reserve_exact(limit as usize - text.len());
        } else {
            // Round short, irregular pipe reads to a common growth boundary.
            // Keep a single small read exact and never round past the decoded cap.
            let target = if text.is_empty() {
                additional
            } else {
                needed.next_power_of_two().max(64)
            };
            text.reserve_exact((target as u64).min(limit) as usize - text.len());
        }
    }
}

//@path task fn pruv_proc_run<'a>(program: &str, args: impl ::std::iter::Iterator<Item=&'a str> + ::std::clone::Clone, cwd: &str,
//@path loop async fn pruv_ready_pruv_proc_run<'a>(pruv_wait: &super::pruv_node::reactor::Wait, program: &str, args: impl ::std::iter::Iterator<Item=&'a str> + ::std::clone::Clone, cwd: &str,
    names: &pruv_ProcessArgs, values: &pruv_ProcessArgs, timeout_ms: i64, cap: i64, keep_stdin_open: bool, no_console: bool)
    -> ::std::result::Result<::std::string::String, i64> {
    use ::std::{result::Result::{self, Ok, Err}, option::Option::{Some, None}, string::String};
    use ::std::{io, process::{Child, Stdio}, time::{Duration, Instant}};

    //@capture
    #[cfg(unix)]
    fn read_chunk<const N: usize>(fd: i32, i: usize,
        //@path loop large: &mut bool,
        accept: &mut impl FnMut(usize, &[u8]) -> Result<(), i64>) -> Result<bool, i64> {
        let n = capture_chunk::<N>(fd, i, accept)?;
        //@path loop *large |= n == N;
        Ok(n == 0)
    }

    //@path loop #[cfg(unix)]
    //@path loop fn read_pipe(fd: i32, i: usize, large: &mut [bool; 2], accept: &mut impl FnMut(usize, &[u8]) -> Result<(), i64>) -> Result<bool, i64> {
    //@path loop     if large[i] { read_chunk::<65536>(fd, i, &mut large[i], accept) }
    //@path loop     else { read_chunk::<4096>(fd, i, &mut large[i], accept) }
    //@path loop }
    //@path loop // A stalled JS thread can miss a completed command. Exit and EOF on
    //@path loop // every remaining pipe form an immutable snapshot, even across yields.
    //@path loop // An open descendant pipe preserves only a prefix whose leader exit
    //@path loop // was already observed in time. Never promote a late exit to a prefix.
    //@path loop fn check_wake(deadline: Instant, exited: bool, exit_ready: bool, sealed: bool) -> Result<(), i64> {
    //@path loop     if (exited || exit_ready) && sealed { Ok(()) } else { remaining(deadline).map(|_| ()) }
    //@path loop }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[repr(C)]
    struct PollFd { fd: i32, events: i16, revents: i16 }

    #[cfg(all(unix, not(target_os = "macos")))]
    //@path task fn ready(fds: &mut [PollFd], deadline: Instant, error: i64) -> Result<(), i64> {
    //@path loop async fn ready(pruv_wait: &super::pruv_node::reactor::Wait, fds: &mut [PollFd], deadline: Instant, error: i64) -> Result<(), i64> {
        #[cfg(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos"))]
        type Nfds = ::std::os::raw::c_ulong;
        #[cfg(not(any(target_os="linux",target_os="android",target_os="solaris",target_os="illumos")))]
        type Nfds = u32;
        unsafe extern "C" { fn poll(fds: *mut PollFd, n: Nfds, timeout: i32) -> i32; }
        loop {
            //@path task let ms = remaining(deadline)?.as_nanos().div_ceil(1_000_000).min(i32::MAX as u128);
            //@path loop let ms = 0;
            let n = unsafe { poll(fds.as_mut_ptr(), fds.len() as Nfds, ms as i32) };
            // A rounded-up millisecond can deliver an event past the deadline.
            //@path task if n > 0 { return remaining(deadline).map(|_| ()); }
            //@path loop if n > 0 { return Ok(()); }
            //@path loop if n == 0 { remaining(deadline)?; pruv_wait.wait([fds[0].fd, fds[1].fd, fds[2].fd], Some(deadline)).await?; }
            if n < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted { return Err(error); }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    //@path task fn drain(exit_fd: i32, child: &mut Child, deadline: Instant, exited: &mut bool, mut accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
    //@path loop async fn drain(pruv_wait: &super::pruv_node::reactor::Wait, exit_fd: i32, child: &mut Child, deadline: Instant, exited: &mut bool, mut accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
        -> Result<(), i64> {
        //@path task use ::std::os::fd::AsRawFd;
        let out = child.stdout.take().unwrap();
        let err = child.stderr.take().unwrap();
        //@path task let mut fds = [out.as_raw_fd(), err.as_raw_fd(), exit_fd].map(|fd| PollFd { fd, events: 1, revents: 0 });
        //@path loop let mut fds = [pruv_wait.retain(0, out), pruv_wait.retain(1, err), exit_fd].map(|fd| PollFd { fd, events: 1, revents: 0 });
        // Observe exit without reaping. A timeout may only return a prefix
        // if we saw the exit before the deadline and a pipe is still open.
        //@path task remaining(deadline)?;
        *exited = exit_fd < 0;
        // Like execFile, descendants that inherited stdin see EOF once the
        // direct child is gone: drop our write end at the observed exit.
        if *exited { drop(child.stdin.take()); }
        //@path loop let mut large = [false; 2];
        while fds.iter().any(|p| p.fd >= 0) {
            //@path task ready(&mut fds, deadline, 3)?;
            //@path loop ready(pruv_wait, &mut fds, deadline, 3).await?;
            //@path loop check_wake(deadline, *exited, fds[2].revents & 1 != 0,
            //@path loop     fds[..2].iter().all(|p| p.fd < 0 || p.revents & 0x10 != 0))?;
            if fds[2].revents != 0 {
                if fds[2].revents & 1 == 0 { return Err(5); }
                *exited = true;
                drop(child.stdin.take());
                fds[2].fd = -1;
            }
            // One reader per pipe. HUP can accompany the last bytes, so only a
            // zero-length read retires the descriptor. Service both on each wake.
            for (i, p) in fds[..2].iter_mut().enumerate() {
                if p.revents == 0 { continue; }
                if p.revents & (1 | 0x10) == 0 { return Err(3); }
                //@path task if read_chunk::<16384>(p.fd, i, &mut accept)? { p.fd = -1; }
                //@path loop if read_pipe(p.fd, i, &mut large, &mut accept)? { p.fd = -1; }
            }
            //@path loop if fds.iter().any(|p| p.fd >= 0) {
            //@path loop     pruv_wait.wait(fds.each_ref().map(|p| p.fd), Some(deadline)).await?;
            //@path loop }
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    //@path task fn capture(child: &mut Child, deadline: Instant, exited: &mut bool, mut accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
    //@path loop async fn capture(pruv_wait: &super::pruv_node::reactor::Wait, exit_watch: &mut Option<i32>, child: &mut Child, deadline: Instant, exited: &mut bool, mut accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
        -> Result<(), i64> {
        use ::std::os::fd::{AsRawFd, OwnedFd};
        let queue = exit_queue()?;
        let q = queue.as_raw_fd();
        //@path loop pruv_wait.retain(0, queue);
        let mut pipes = [
            Some(OwnedFd::from(child.stdout.take().unwrap())),
            Some(OwnedFd::from(child.stderr.take().unwrap())),
        ];
        // EVFILT_READ stays level-triggered until close. Register NOTE_EXIT
        // last so even a leader that has already exited leaves both reads armed.
        let read = |i: usize| Event { ident: pipes[i].as_ref().unwrap().as_raw_fd() as u64,
            filter: -1, flags: 1, udata: i as u64, ..Default::default() };
        let changes = [read(0), read(1),
            exit_event(child.id())];
        let mut events = [Event::default(); 3];
        let mut count = 3;
        //@path loop let mut large = [false; 2];
        while !*exited || pipes.iter().any(Option::is_some) {
            //@path task let left = remaining(deadline)?.min(Duration::from_millis(i32::MAX as u64));
            //@path loop let left = Duration::ZERO;
            let timeout = Timespec { sec: left.as_secs() as i64, nsec: left.subsec_nanos() as i64 };
            let n = unsafe { kevent64(q, changes.as_ptr(), count, events.as_mut_ptr(), 3, 0, &timeout) };
            //@path loop if n > 0 && events[..n as usize].iter().any(|e| e.filter == -5) {
            //@path loop     *exit_watch = None;
            //@path loop } else if n >= 0 && count == 3 {
            //@path loop     *exit_watch = Some(q);
            //@path loop }
            //@path loop if n == 0 { remaining(deadline)?; count = 0; pruv_wait.wait([q, -1, -1], Some(deadline)).await?; continue; }
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted { continue; }
                if count == 3 && already_exited(&e) {
                    // ESRCH from registration itself. Re-arm just the pipes.
                    remaining(deadline)?;
                    *exited = true;
                    drop(child.stdin.take());
                    count = 2;
                    continue;
                }
                return Err(5);
            }
            count = 0;
            //@path task remaining(deadline)?;
            //@path loop let batch = &events[..n as usize];
            //@path loop check_wake(deadline, *exited, batch.iter().any(|e| e.filter == -5),
            //@path loop     pipes.iter().enumerate().all(|(i, pipe)| pipe.is_none() || batch.iter().any(|e|
            //@path loop         e.filter == -1 && e.udata == i as u64 && e.flags & 0x8000 != 0)))?;
            let mut ready = [false; 2];
            for event in &events[..n as usize] {
                let error = event.flags & 0x4000 != 0; // EV_ERROR
                if event.filter == -5 {
                    // ESRCH during registration counts as observed exit.
                    if error && event.data != 3 { return Err(5); }
                    *exited = true;
                    drop(child.stdin.take());
                } else {
                    if error { return Err(3); }
                    ready[event.udata as usize] = true;
                }
            }
            // Observe exit before servicing either pipe. EV_EOF can accompany
            // data. Only a zero-byte read retires the filter by closing the fd.
            for (i, pipe) in pipes.iter_mut().enumerate() {
                //@path task if ready[i] && read_chunk::<16384>(pipe.as_ref().unwrap().as_raw_fd(), i, &mut accept)? {
                //@path loop if ready[i] && read_pipe(pipe.as_ref().unwrap().as_raw_fd(), i, &mut large, &mut accept)? {
                    *pipe = None;
                }
            }
            //@path loop if !*exited || pipes.iter().any(Option::is_some) {
            //@path loop     pruv_wait.wait([q, -1, -1], Some(deadline)).await?;
            //@path loop }
        }
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    //@path task fn capture(child: &mut Child, deadline: Instant, exited: &mut bool, accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
    //@path loop async fn capture(pruv_wait: &super::pruv_node::reactor::Wait, exit_watch: &mut Option<i32>, child: &mut Child, deadline: Instant, exited: &mut bool, accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
        -> Result<(), i64> {
        if let Some(watch) = pidfd(child.id()) {
            use ::std::os::fd::AsRawFd;
            let fd = watch.as_raw_fd();
            //@path loop *exit_watch = Some(pruv_wait.retain(2, watch));
            //@path task return drain(fd, child, deadline, exited, accept);
            //@path loop return drain(pruv_wait, fd, child, deadline, exited, accept).await;
        }
        //@path task waitid_fallback(child, deadline, exited, accept)
        //@path loop Err(5)
    }

    //@path loop /*
    // Without pidfd, notify poll through a local socket. WNOWAIT keeps
    // the process group reserved until the caller has finished cleanup.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn waitid_fallback(child: &mut Child, deadline: Instant, exited: &mut bool,
                       accept: impl FnMut(usize, &[u8]) -> Result<(), i64>) -> Result<(), i64> {
        use ::std::{io::Read, os::{fd::AsRawFd, unix::net::UnixStream}};
        let pid = child.id();
        let (mut rx, tx) = UnixStream::pair().map_err(|_| 5i64)?;
        ::std::thread::scope(|scope| {
            ::std::thread::Builder::new().spawn_scoped(scope, move || {
                notify_exit(pid, tx);
            }).map_err(|_| 5i64)?;
            let result = drain(rx.as_raw_fd(), child, deadline, exited, accept);
            if !*exited {
                // Wake a blocked waiter before joining on error.
                let _ = child.kill();
            } else if rx.read_exact(&mut [0]).is_err() {
                *exited = false;
                return Err(5);
            }
            result
        })
    }

    #[cfg(windows)]
    fn capture(child: &mut Child, deadline: Instant, exited: &mut bool, mut accept: impl FnMut(usize, &[u8]) -> Result<(), i64>)
        -> Result<(), i64> {
        use ::std::{cell::UnsafeCell, os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
                    ptr::{null, null_mut}};
        const CHUNK: usize = 16384;
        //@pipe
        // Stable storage outlives both pending I/O guards, including on errors.
        let ops = [(); 2].map(|_| UnsafeCell::new(Overlapped::default()));
        let buffers = [(); 2].map(|_| UnsafeCell::new([0u8; CHUNK]));
        let mut pipes = [Some(Pipe::new(child.stdout.take().unwrap().into(), false, &ops[0])?),
                         Some(Pipe::new(child.stderr.take().unwrap().into(), false, &ops[1])?)];
        while pipes.iter().any(Option::is_some) {
            remaining(deadline)?;
            let mut events = [null_mut(); 3];
            if !*exited && child.try_wait().map_err(|_| 5i64)?.is_some() {
                remaining(deadline)?;
                *exited = true;
                // Descendants holding the inherited stdin see EOF now.
                drop(child.stdin.take());
            }
            events[0] = child.as_raw_handle();
            let mut count = if *exited { 0 } else { 1 };
            let mut progress = false;
            for (i, slot) in pipes.iter_mut().enumerate() {
                let Some(p) = slot else { continue };
                let buf = buffers[i].get();
                let result = if !p.active && !unsafe { p.post(buf.cast(), CHUNK)? } {
                    None
                } else {
                    match p.complete() {
                        Err(_) if p.active => {
                            events[count] = p.event.as_raw_handle();
                            count += 1;
                            continue;
                        }
                        value => value?,
                    }
                };
                progress = true;
                match result {
                    None => { *slot = None; accept.accept(i, &[])?; }
                    Some(0) => {} // A zero-byte write does not flush a UTF-8 suffix.
                    Some(n) => accept.accept(i, unsafe { &(&*buf)[..n] })?,
                }
            }
            if !progress && pipes.iter().any(Option::is_some) { wait_handles(&events[..count], deadline, 3)?; }
        }
        if !*exited { wait_handles(&[child.as_raw_handle()], deadline, 5)?; }
        Ok(())
    }

    //@path loop */
    // Node's UTF-8 StringDecoder defers a structurally incomplete suffix,
    // even for e.g. C0 or ED A0. Flush it on EOF, never on pipe destruction.
    #[derive(Clone, Copy)]
    struct Stream { left: u64, tail: [u8; 4], used: usize }
    impl Stream {
        fn width(b: u8) -> usize {
            match b { 0xc0..=0xdf => 2, 0xe0..=0xef => 3, 0xf0..=0xf7 => 4, _ => 1 }
        }

        // Uniform-width runs can be validated in independent lanes. Stop
        // early on mixed text and leave invalid sequences to utf8_chunks.
        fn uniform(data: &[u8]) -> bool {
            //@hook bulk if data.is_ascii() { crate::bulk_hit(1); }
            match data[0] {
                0xc2..=0xdf if data.len() % 2 == 0 => data.as_chunks::<2>().0.iter().all(|&[a,b]| {
                    (0xc2..=0xdf).contains(&a) && b & 0xc0 == 0x80
                }),
                0xe0..=0xef if data.len() % 3 == 0 => data.as_chunks::<3>().0.iter().all(|&[a,b,c]| {
                    let prefix = u16::from_be_bytes([a,b]);
                    (0xe0a0..=0xefbf).contains(&prefix) && !(0xeda0..=0xedbf).contains(&prefix)
                        && b & 0xc0 == 0x80 && c & 0xc0 == 0x80
                }),
                0xf0..=0xf4 if data.len() % 4 == 0 => data.as_chunks::<4>().0.iter().all(|&bytes| {
                    let word = u32::from_be_bytes(bytes);
                    (0xf090_0000..=0xf48f_ffff).contains(&word) && word & 0x00c0_c0c0 == 0x0080_8080
                }),
                _ => false,
            }
        }

        // Check each non-ASCII scalar with the same lane predicates as a run.
        fn mixed(mut bytes: &[u8]) -> bool {
            while let Some(&b) = bytes.first() {
                if b < 128 { bytes = &bytes[1..]; continue; }
                let n = Self::width(b);
                if bytes.len() < n || !Self::uniform(&bytes[..n]) { return false; }
                bytes = &bytes[n..];
            }
            true
        }

        fn feed(&mut self, mut bytes: &[u8], stdout: &mut String, keep: bool) -> Result<(), i64> {
            let mut emit = |data: &[u8]| -> Result<(), i64> {
                let mut append = |valid: &str, replace: bool| -> Result<(), i64> {
                    let n = valid.len() + if replace { 3 } else { 0 };
                    let remaining = self.left;
                    self.left = remaining.checked_sub(n as u64).ok_or(8i64)?;
                    if keep {
                        // Reserve both parts before appending a replacement.
                        if n > stdout.capacity() - stdout.len() {
                            pruv_proc_output::grow(stdout, n, remaining);
                        }
                        stdout.push_str(valid);
                        if replace { stdout.push('�'); }
                    }
                    Ok(())
                };
                // Leave long mixed reads to the standard validator, which skips ASCII words.
                if (data.len() >= 128 && Self::uniform(data)) || (data.len() < 128 && !data.is_ascii() && Self::mixed(data)) {
                    //@hook bulk assert!(::std::str::from_utf8(data).is_ok());
                    //@hook bulk crate::bulk_hit(Self::width(data[0]));
                    // SAFETY: all complete lanes have 10xxxxxx continuations,
                    // shortest forms, no surrogates and code points <= U+10FFFF.
                    return append(unsafe { ::std::str::from_utf8_unchecked(data) }, false);
                }
                if let Ok(valid) = ::std::str::from_utf8(data) {
                    return append(valid, false);
                }
                for chunk in data.utf8_chunks() {
                    append(chunk.valid(), !chunk.invalid().is_empty())?;
                }
                Ok(())
            };
            if self.used != 0 {
                let width = Self::width(self.tail[0]);
                if !bytes.is_empty() {
                    while self.used < width {
                        let Some((&b, rest)) = bytes.split_first() else { return Ok(()); };
                        if b & 0xc0 != 0x80 { break; }
                        self.tail[self.used] = b;
                        self.used += 1;
                        bytes = rest;
                    }
                }
                emit(&self.tail[..self.used])?;
                self.used = 0;
            }
            for n in 1..=bytes.len().min(3) {
                let start = bytes.len() - n;
                let b = bytes[start];
                if b & 0xc0 == 0x80 { continue; }
                if Self::width(b) > n {
                    self.tail[..n].copy_from_slice(&bytes[start..]);
                    self.used = n;
                    bytes = &bytes[..start];
                }
                break;
            }
            emit(bytes)
        }
    }

    //@hook bulk crate::check_stream(|reads| {
    //@hook bulk     let mut stream = Stream { left: u64::MAX, tail: [0; 4], used: 0 };
    //@hook bulk     let mut text = String::new();
    //@hook bulk     for bytes in reads { stream.feed(bytes, &mut text, true).unwrap(); }
    //@hook bulk     stream.feed(&[], &mut text, true).unwrap();
    //@hook bulk     text
    //@hook bulk });
    if !(1..=1i64 << 40).contains(&timeout_ms) || !(0..=1i64 << 40).contains(&cap) { return Err(1); }
    let mut cmd = pruv_proc_command(program, args, cwd, &names.args, &values.args)?;
    cmd.stdin(if keep_stdin_open { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped());
    let (mut child, tree) = pruv_tree::spawn_console(&mut cmd, no_console).map_err(|_| 2i64)?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    let mut stdout = String::new();
    let mut streams = [Stream { left: cap as u64, tail: [0; 4], used: 0 }; 2];
    let mut exited = false;
    //@hook bulk #[cfg(target_os = "macos")]
    //@hook bulk if timeout_ms == 1 << 40 { child.wait().unwrap(); }
    //@path task let outcome = capture(&mut child, deadline, &mut exited, |i, bytes| {
    //@path loop let mut exit_watch = None;
    //@path loop let outcome = capture(pruv_wait, &mut exit_watch, &mut child, deadline, &mut exited, |i, bytes| {
        streams[i].feed(bytes, &mut stdout, i == 0)
    //@path task });
    //@path loop }).await;
    if let Err(code) = outcome {
        if tree.kill(&mut child).is_err() {
            if child.kill().is_ok() { let _ = child.wait(); }
            else { let _ = child.try_wait(); }
            return Err(6);
        }
        #[cfg(unix)]
        if child.kill().is_err() && !matches!(child.try_wait(), Ok(Some(_))) { return Err(6); }
        if code != 7 || !exited {
            //@path loop if let Some(watch) = exit_watch.filter(|_| !exited) {
            //@path loop     let mut fds = [-1; 3];
            //@path loop     fds[if cfg!(target_os="macos") { 0 } else { 2 }] = watch;
            //@path loop     if matches!(child.try_wait(), Ok(None)) { let _ = pruv_wait.wait(fds, None).await; }
            //@path loop }
            child.wait().map_err(|_| 5i64)?;
            return Err(code);
        }
    }
    if child.wait().map_err(|_| 5i64)?.success() { Ok(stdout) } else { Err(9) }
}
"#;
