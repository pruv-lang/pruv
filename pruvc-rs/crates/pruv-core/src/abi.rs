//! IR text for the external word form (pruv_abi_*): a port of llvmgen.py's Words class and abi_of (lines 1124-1288).
//! docs/M2_G1_SPEC.md §5 W(T).

use crate::ast::*;
use crate::llvmgen::{
    fieldless_enum, g_arg, g_error, host_option_payload, is_agg, is_gopt, is_new_app, lty, mangle,
    st, wide_option, words, Mod, OPT, R,
};
use crate::typeinfo::{is_array_name, is_user_type, TypeTable};
use std::collections::HashMap;

/// GAPFIX-17 audit: an enum with a native union layout (record, text or f64 payloads) has no word form
fn native_union_word(ty: &str) -> String {
    crate::llvmgen::e2_diag(0, 0, &format!(
        "the enum {} has the native layout, which this entry signature reads or writes as words", ty))
}

pub struct Words<'a> {
    tt: &'a TypeTable,
    pub lines: Vec<String>,
    pub n: usize,
    /// (valid i1, raw word, diagnostic message) checked before entering the function
    pub checks: Vec<(String, String, String)>,
    /// caches: storage type text and whether payload activity matters for this type
    stm: HashMap<String, String>,
    hn: HashMap<String, bool>,
}

impl<'a> Words<'a> {
    pub fn new(tt: &'a TypeTable) -> Words<'a> {
        Words {
            tt,
            lines: Vec::new(),
            n: 0,
            checks: Vec::new(),
            stm: HashMap::new(),
            hn: HashMap::new(),
        }
    }

    /// st(ty, false), cached per type key
    fn s_of(&mut self, ty: &str) -> String {
        if let Some(r) = self.stm.get(ty) {
            return r.clone();
        }
        let r = if is_gopt(ty) {
            if ty.starts_with("option<") {
                st(ty, false)
            } else {
                let x = self.s_of(g_arg(ty));
                format!("{{ i1, {}, {} }}", x, self.s_of(g_error(ty)))
            }
        } else {
            st(ty, false)
        };
        self.stm.insert(ty.to_string(), r.clone());
        r
    }

    /// Whether a G3 application, tuple or compact tag below this type needs the active-payload flag.
    fn has_new(&mut self, ty: &str) -> bool {
        if let Some(&r) = self.hn.get(ty) {
            return r;
        }
        let tt = self.tt;
        let r = if tt.byte_enums.contains(ty) || is_new_app(ty) || crate::gtype::is_tuple_name(ty) {
            true
        } else if !is_user_type(ty) {
            false
        } else {
            let mut found = false;
            match tt.decl(ty) {
                Some(TypeDecl::Struct(sd)) => {
                    for f in &sd.fields {
                        if self.has_new(&f.ty) {
                            found = true;
                            break;
                        }
                    }
                }
                Some(TypeDecl::Enum(ed)) => {
                    'outer: for v in &ed.variants {
                        for f in &v.fields {
                            if self.has_new(&f.ty) {
                                found = true;
                                break 'outer;
                            }
                        }
                    }
                }
                None => {}
            }
            found
        };
        self.hn.insert(ty.to_string(), r);
        r
    }

    /// Whether reading a variant field needs the active-payload flag.
    fn variant_has_new(&mut self, v: &VariantDecl) -> bool {
        for f in &v.fields {
            if self.has_new(&f.ty) {
                return true;
            }
        }
        false
    }

    pub fn op(&mut self, text: String) -> String {
        self.n += 1;
        let r = format!("%w.{}", self.n);
        self.lines.push(format!("{} = {}", r, text));
        r
    }

    pub fn gep(&mut self, ptr: &str, off: usize) -> String {
        self.op(format!(
            "getelementptr inbounds i64, ptr {}, i64 {}",
            ptr, off
        ))
    }

    pub fn rd(&mut self, ptr: &str, off: usize) -> String {
        let g = self.gep(ptr, off);
        self.op(format!("load i64, ptr {}", g))
    }

    pub fn wr(&mut self, ptr: &str, off: usize, v: &str) {
        let g = self.gep(ptr, off);
        self.lines.push(format!("store i64 {}, ptr {}", v, g));
    }

    fn make_sum(&mut self, ty: &str, tag: &str, payload: &str) -> String {
        let lt = st(ty, false);
        let width = crate::llvmgen::sum_tag_ty(ty, false);
        let tag = if width == "i64" {
            self.op(format!("zext i1 {tag} to i64"))
        } else {
            tag.into()
        };
        let a = self.op(format!("insertvalue {lt} undef, {width} {tag}, 0"));
        self.op(format!("insertvalue {lt} {a}, i64 {payload}, 1"))
    }

    fn sum_tag(&mut self, ty: &str, x: &str) -> String {
        let raw = self.op(format!("extractvalue {} {x}, 0", st(ty, false)));
        if crate::llvmgen::sum_tag_ty(ty, false) == "i64" {
            self.op(format!("icmp ne i64 {raw}, 0"))
        } else {
            raw
        }
    }

    // A value enum can occur in both a word entry and a native vector in one module.
    // Convert the legacy variant slots at that boundary to the shared internal union layout.
    fn read_value_union(
        &mut self,
        e: &EnumDecl,
        ptr: &str,
        off: usize,
        act: Option<&str>,
        in_tuple: bool,
    ) -> R<String> {
        let lt = lty(&e.name);
        let tag = self.rd(ptr, off);
        let mut valid = self.op(format!("icmp ult i64 {tag}, {}", e.variants.len()));
        if let Some(outer) = act {
            valid = self.op(format!("select i1 {outer}, i1 {valid}, i1 true"));
        }
        self.checks.push((
            valid,
            tag.clone(),
            format!("enum {}", crate::emit_common::type_disp(&e.name)),
        ));
        let tagged = self.op(format!("insertvalue {lt} zeroinitializer, i64 {tag}, 0"));
        let slot = self.op(format!("alloca {lt}"));
        let mut value = tagged.clone();
        let mut offset = off + 1;
        for (k, variant) in e
            .variants
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.fields.is_empty())
        {
            let mut active = self.op(format!("icmp eq i64 {tag}, {k}"));
            if let Some(outer) = act {
                active = self.op(format!("and i1 {active}, {outer}"));
            }
            self.lines.push(format!("store {lt} {tagged}, ptr {slot}"));
            for (i, field) in variant.fields.iter().enumerate() {
                let field_value = self.de_new(&field.ty, ptr, offset, Some(&active), in_tuple)?;
                let dest = self.op(format!(
                    "getelementptr %pruv_v_{}__{}, ptr {slot}, i32 0, i32 {}",
                    e.name,
                    variant.name,
                    i + 1
                ));
                self.lines.push(format!(
                    "store {} {field_value}, ptr {dest}",
                    lty(&field.ty)
                ));
                offset += 1;
            }
            let candidate = self.op(format!("load {lt}, ptr {slot}"));
            value = self.op(format!(
                "select i1 {active}, {lt} {candidate}, {lt} {value}"
            ));
        }
        Ok(value)
    }

    fn write_value_union(
        &mut self,
        e: &EnumDecl,
        x: &str,
        ptr: &str,
        off: usize,
        act: Option<&str>,
    ) -> R<()> {
        let lt = lty(&e.name);
        let slot = self.op(format!("alloca {lt}"));
        self.lines.push(format!("store {lt} {x}, ptr {slot}"));
        let tag = self.op(format!("extractvalue {lt} {x}, 0"));
        self.ser_new("i64", &tag, ptr, off, act)?;
        let mut offset = off + 1;
        for (k, variant) in e
            .variants
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.fields.is_empty())
        {
            let mut active = self.op(format!("icmp eq i64 {tag}, {k}"));
            if let Some(outer) = act {
                active = self.op(format!("and i1 {active}, {outer}"));
            }
            for (i, field) in variant.fields.iter().enumerate() {
                let src = self.op(format!(
                    "getelementptr %pruv_v_{}__{}, ptr {slot}, i32 0, i32 {}",
                    e.name,
                    variant.name,
                    i + 1
                ));
                let val = self.op(format!("load {}, ptr {src}", lty(&field.ty)));
                self.ser_new(&field.ty, &val, ptr, offset, Some(&active))?;
                offset += 1;
            }
        }
        Ok(())
    }

    /// Reads a value of type ty from the words at ptr[off..]; returns the SSA name of type st(ty).
    /// `act` gates representation checks in inactive payloads. `in_tuple` enables strict bool words.
    pub fn de(
        &mut self,
        ty: &str,
        ptr: &str,
        off: usize,
        act: Option<&str>,
        in_tuple: bool,
    ) -> R<String> {
        if self.tt.union_words.contains_key(ty) && crate::llvmgen::value_enum(self.tt, ty).is_none()
        {
            return Err(native_union_word(ty));
        }
        if let Some(e) =
            crate::llvmgen::value_enum(self.tt, ty).filter(|_| self.tt.union_words.contains_key(ty))
        {
            return self.read_value_union(e, ptr, off, act, in_tuple);
        }
        if crate::llvmgen::tuple_descriptor(self.tt, ty)
            || matches!(ty, "vec<string>" | "array_bool")
        {
            let slot = self.gep(ptr, off);
            return Ok(self.op(format!("load {}, ptr {slot}", lty(ty))));
        }
        if self.tt.byte_enums.contains(ty)
            || ty == "f64"
            || crate::intwidth::is_narrow(ty)
            || (in_tuple && ty == "bool")
        {
            return self.de_new(ty, ptr, off, act, in_tuple);
        }
        let tt = self.tt;
        if is_new_app(ty) {
            // G3 application (new Option/Result, generated generic instance) and everything below it
            return self.de_new(ty, ptr, off, act, in_tuple);
        }
        match ty {
            "i64" => return Ok(self.rd(ptr, off)),
            "bool" => {
                let x = self.rd(ptr, off);
                return Ok(self.op(format!("icmp ne i64 {}, 0", x)));
            }
            "option" | "result" => {
                let x = self.rd(ptr, off);
                let t = self.op(format!("icmp ne i64 {}, 0", x));
                let p = self.rd(ptr, off + 1);
                return Ok(self.make_sum(ty, &t, &p));
            }
            _ => {}
        }
        let d = tt.decl(ty).ok_or_else(|| format!("'{}'", ty))?;
        let tstr = st(ty, false);
        let mut acc = "zeroinitializer".to_string();
        match d {
            TypeDecl::Struct(sd) => {
                let mut o = off;
                let in_tuple = in_tuple || crate::gtype::is_tuple_name(ty);
                for (i, f) in sd.fields.iter().enumerate() {
                    let x = self.de(&f.ty, ptr, o, act, in_tuple)?;
                    let fs = self.s_of(&f.ty);
                    acc = self.op(format!("insertvalue {} {}, {} {}, {}", tstr, acc, fs, x, i));
                    o += words(tt, &f.ty)?;
                }
                Ok(acc)
            }
            TypeDecl::Enum(ed) => {
                let tag = self.rd(ptr, off);
                acc = self.op(format!(
                    "insertvalue {} zeroinitializer, i64 {}, 0",
                    tstr, tag
                ));
                let mut o = off + 1;
                let mut idx = 1usize;
                for (k, v) in ed.variants.iter().enumerate() {
                    let mut ak: Option<String> = act.map(|s| s.to_string());
                    if in_tuple || self.variant_has_new(v) {
                        // only then is the activity of this payload observable
                        let mut a = self.op(format!("icmp eq i64 {}, {}", tag, k));
                        if let Some(outer) = act {
                            a = self.op(format!("and i1 {}, {}", outer, a));
                        }
                        ak = Some(a);
                    }
                    for f in &v.fields {
                        let x = self.de(&f.ty, ptr, o, ak.as_deref(), in_tuple)?;
                        let fs = self.s_of(&f.ty);
                        acc = self.op(format!(
                            "insertvalue {} {}, {} {}, {}",
                            tstr, acc, fs, x, idx
                        ));
                        o += words(tt, &f.ty)?;
                        idx += 1;
                    }
                }
                Ok(acc)
            }
        }
    }

    /// G3 reading of a value of type ty from the words at ptr[off..]. `act` is None ("true") or an i1 SSA name telling
    /// whether this value is semantically active: inactive words are read as zero, bool/tag words normalize by
    /// nonzero-to-true, and the ordinal of every active nominal enum must be < the variant count (recorded in
    /// `checks`; the wrapper rejects before requires/body).
    pub fn de_new(
        &mut self,
        ty: &str,
        ptr: &str,
        off: usize,
        act: Option<&str>,
        in_tuple: bool,
    ) -> R<String> {
        if self.tt.union_words.contains_key(ty) && crate::llvmgen::value_enum(self.tt, ty).is_none()
        {
            return Err(native_union_word(ty));
        }
        if let Some(e) =
            crate::llvmgen::value_enum(self.tt, ty).filter(|_| self.tt.union_words.contains_key(ty))
        {
            return self.read_value_union(e, ptr, off, act, in_tuple);
        }
        if crate::llvmgen::tuple_descriptor(self.tt, ty) {
            let slot = self.gep(ptr, off);
            return Ok(self.op(format!("load {}, ptr {slot}", lty(ty))));
        }
        if ty == "f64" {
            let bits = self.de_new("i64", ptr, off, act, in_tuple)?;
            return Ok(self.op(format!("bitcast i64 {bits} to double")));
        }
        if crate::intwidth::is_narrow(ty) {
            let word = self.de_new("i64", ptr, off, act, in_tuple)?;
            let t = lty(ty);
            return Ok(if t == "i64" {
                word
            } else {
                self.op(format!("trunc i64 {} to {}", word, t))
            });
        }
        let tt = self.tt;
        let on = act.is_some();
        if ty == "unit" {
            // LB8: the zero-word Ok payload of Result<(), E>
            return Ok("zeroinitializer".to_string());
        }
        if ty == "i64" {
            let w = self.rd(ptr, off);
            return Ok(match act {
                Some(a) => self.op(format!("select i1 {}, i64 {}, i64 0", a, w)),
                None => w,
            });
        }
        if ty == "bool" {
            let w = self.rd(ptr, off);
            if in_tuple {
                let checked = match act {
                    Some(a) => self.op(format!("select i1 {}, i64 {}, i64 0", a, w)),
                    None => w.clone(),
                };
                let ok = self.op(format!("icmp ule i64 {}, 1", checked));
                self.checks.push((ok, w.clone(), "bool 0..=1".to_string()));
            }
            let c = self.op(format!("icmp ne i64 {}, 0", w));
            return Ok(match act {
                Some(a) => self.op(format!("and i1 {}, {}", a, c)),
                None => c,
            });
        }
        if is_gopt(ty) {
            let x = g_arg(ty).to_string();
            let tstr = self.s_of(ty);
            let w = self.rd(ptr, off);
            let mut t = self.op(format!("icmp ne i64 {}, 0", w));
            if let Some(a) = act {
                t = self.op(format!("and i1 {}, {}", a, t));
            }
            let xv = self.de_new(&x, ptr, off + 1, Some(&t), in_tuple)?;
            let width = crate::llvmgen::sum_tag_ty(ty, false);
            let tag = if width == "i64" {
                self.op(format!("zext i1 {t} to i64"))
            } else {
                t.clone()
            };
            let mut acc = self.op(format!(
                "insertvalue {tstr} zeroinitializer, {width} {tag}, 0"
            ));
            let (xs, xv) = (self.s_of(&x), xv);
            acc = self.op(format!("insertvalue {} {}, {} {}, 1", tstr, acc, xs, xv));
            if ty.starts_with("result<") && g_error(ty) == "i64" {
                let ew = self.rd(ptr, off + 1 + words(tt, &x)?);
                let mut ea = self.op(format!("xor i1 {}, true", t));
                if let Some(a) = act {
                    ea = self.op(format!("and i1 {}, {}", a, ea));
                }
                let e = self.op(format!("select i1 {}, i64 {}, i64 0", ea, ew));
                acc = self.op(format!("insertvalue {} {}, i64 {}, 2", tstr, acc, e));
            } else if ty.starts_with("result<") {
                let et = g_error(ty);
                let mut ea = self.op(format!("xor i1 {}, true", t));
                if let Some(a) = act {
                    ea = self.op(format!("and i1 {}, {}", a, ea));
                }
                let e = self.de_new(et, ptr, off + 1 + words(tt, &x)?, Some(&ea), in_tuple)?;
                let es = self.s_of(et);
                acc = self.op(format!("insertvalue {} {}, {} {}, 2", tstr, acc, es, e));
            }
            return Ok(acc);
        }
        if ty == "option" || ty == "result" {
            // legacy Option<i64>/Result<i64> nested in a G3 value
            let w = self.rd(ptr, off);
            let mut t = self.op(format!("icmp ne i64 {}, 0", w));
            if let Some(a) = act {
                t = self.op(format!("and i1 {}, {}", a, t));
            }
            let mut p = self.rd(ptr, off + 1);
            let pa: Option<String> = if ty == "option" {
                Some(t.clone())
            } else {
                act.map(|s| s.to_string())
            };
            if let Some(pa) = pa {
                p = self.op(format!("select i1 {}, i64 {}, i64 0", pa, p));
            }
            return Ok(self.make_sum(ty, &t, &p));
        }
        let d = tt.decl(ty).ok_or_else(|| format!("'{}'", ty))?;
        let tstr = st(ty, false);
        let mut acc = "zeroinitializer".to_string();
        match d {
            TypeDecl::Struct(sd) => {
                let mut o = off;
                let in_tuple = in_tuple || crate::gtype::is_tuple_name(ty);
                for (i, f) in sd.fields.iter().enumerate() {
                    let x = self.de_new(&f.ty, ptr, o, act, in_tuple)?;
                    let fs = self.s_of(&f.ty);
                    acc = self.op(format!("insertvalue {} {}, {} {}, {}", tstr, acc, fs, x, i));
                    o += words(tt, &f.ty)?;
                }
                Ok(acc)
            }
            TypeDecl::Enum(ed) => {
                let w = self.rd(ptr, off);
                let mut ok = self.op(format!("icmp ult i64 {}, {}", w, ed.variants.len()));
                if let Some(a) = act {
                    let na = self.op(format!("xor i1 {}, true", a));
                    ok = self.op(format!("or i1 {}, {}", na, ok));
                }
                // G4: source-qualified type identity in explicit mode (Python `getattr(d, "disp", ty.name)`)
                self.checks.push((
                    ok,
                    w.clone(),
                    format!("enum {}", crate::emit_common::type_disp(ty)),
                ));
                let tag = match act {
                    Some(a) if on => self.op(format!("select i1 {}, i64 {}, i64 0", a, w)),
                    _ => w.clone(),
                };
                if tt.byte_enums.contains(ty) {
                    let byte = self.op(format!("trunc i64 {tag} to i8"));
                    return Ok(self.op(format!("insertvalue {tstr} zeroinitializer, i8 {byte}, 0")));
                }
                acc = self.op(format!(
                    "insertvalue {} zeroinitializer, i64 {}, 0",
                    tstr, tag
                ));
                let mut o = off + 1;
                let mut idx = 1usize;
                for (k, v) in ed.variants.iter().enumerate() {
                    let mut ak: Option<String> = None;
                    if !v.fields.is_empty() {
                        let mut a = self.op(format!("icmp eq i64 {}, {}", w, k));
                        if let Some(outer) = act {
                            a = self.op(format!("and i1 {}, {}", outer, a));
                        }
                        ak = Some(a);
                    }
                    for f in &v.fields {
                        let x = self.de_new(&f.ty, ptr, o, ak.as_deref(), in_tuple)?;
                        let fs = self.s_of(&f.ty);
                        acc = self.op(format!(
                            "insertvalue {} {}, {} {}, {}",
                            tstr, acc, fs, x, idx
                        ));
                        o += words(tt, &f.ty)?;
                        idx += 1;
                    }
                }
                Ok(acc)
            }
        }
    }

    /// G3 writing of the SSA value x (of type st(ty)) as words to ptr[off..]. `act` is None ("true") or an i1 telling
    /// whether this value is semantically active. Every inactive word is written explicitly as zero (a legacy-ABI
    /// value may carry dirty inactive storage), propagating the activity recursively: an Option payload is active when
    /// the tag is set, a Result error word when it is not, an enum payload when the tag selects its variant.
    pub fn ser_new(
        &mut self,
        ty: &str,
        x: &str,
        ptr: &str,
        off: usize,
        act: Option<&str>,
    ) -> R<()> {
        if self.tt.union_words.contains_key(ty) && crate::llvmgen::value_enum(self.tt, ty).is_none()
        {
            return Err(native_union_word(ty));
        }
        if let Some(e) =
            crate::llvmgen::value_enum(self.tt, ty).filter(|_| self.tt.union_words.contains_key(ty))
        {
            return self.write_value_union(e, x, ptr, off, act);
        }
        if crate::llvmgen::tuple_descriptor(self.tt, ty)
            || matches!(ty, "vec<string>" | "array_bool")
        {
            let dtype = lty(ty);
            let descriptor = match act {
                Some(a) => self.op(format!(
                    "select i1 {a}, {dtype} {x}, {dtype} zeroinitializer"
                )),
                None => x.to_owned(),
            };
            let slot = self.gep(ptr, off);
            self.lines
                .push(format!("store {dtype} {descriptor}, ptr {slot}"));
            return Ok(());
        }
        if ty == "f64" {
            let bits = self.op(format!("bitcast double {x} to i64"));
            return self.ser_new("i64", &bits, ptr, off, act);
        }
        if crate::intwidth::is_narrow(ty) {
            let width = crate::intwidth::of(ty).unwrap();
            let word = if width.bits == 64 {
                x.to_string()
            } else {
                self.op(format!(
                    "{} {} {} to i64",
                    if width.signed { "sext" } else { "zext" },
                    width.llvm(),
                    x
                ))
            };
            return self.ser_new("i64", &word, ptr, off, act);
        }
        let tt = self.tt;
        if ty == "unit" {
            // LB8: the zero-word Ok payload of Result<(), E>
            return Ok(());
        }
        if ty == "i64" {
            let v = match act {
                Some(a) => self.op(format!("select i1 {}, i64 {}, i64 0", a, x)),
                None => x.to_string(),
            };
            self.wr(ptr, off, &v);
            return Ok(());
        }
        if ty == "bool" {
            let b = match act {
                Some(a) => self.op(format!("and i1 {}, {}", a, x)),
                None => x.to_string(),
            };
            let z = self.op(format!("zext i1 {} to i64", b));
            self.wr(ptr, off, &z);
            return Ok(());
        }
        if is_gopt(ty) {
            // tag word, payload words, (Result) error word
            let xt = g_arg(ty).to_string();
            let tstr = self.s_of(ty);
            let mut t = self.sum_tag(ty, x);
            if let Some(a) = act {
                t = self.op(format!("and i1 {}, {}", a, t));
            }
            let z = self.op(format!("zext i1 {} to i64", t));
            self.wr(ptr, off, &z);
            let mut p = self.op(format!("extractvalue {} {}, 1", tstr, x));
            self.ser_new(&xt, &p, ptr, off + 1, Some(&t))?;
            if ty.starts_with("result<") {
                let e = self.op(format!("extractvalue {} {}, 2", tstr, x));
                let mut ea = self.op(format!("xor i1 {}, true", t));
                if let Some(a) = act {
                    ea = self.op(format!("and i1 {}, {}", a, ea));
                }
                self.ser_new(g_error(ty), &e, ptr, off + 1 + words(tt, &xt)?, Some(&ea))?;
            }
            return Ok(());
        }
        if ty == "option" || ty == "result" {
            // legacy Option<i64>/Result<i64> nested in a G3 value
            let mut t = self.sum_tag(ty, x);
            let mut p = self.op(format!("extractvalue {} {}, 1", st(ty, false), x));
            if let Some(a) = act {
                t = self.op(format!("and i1 {}, {}", a, t));
            }
            let pa: Option<String> = if ty == "option" {
                Some(t.clone())
            } else {
                act.map(|s| s.to_string())
            };
            if let Some(pa) = pa {
                p = self.op(format!("select i1 {}, i64 {}, i64 0", pa, p));
            }
            let z = self.op(format!("zext i1 {} to i64", t));
            self.wr(ptr, off, &z);
            self.wr(ptr, off + 1, &p);
            return Ok(());
        }
        let d = tt.decl(ty).ok_or_else(|| format!("'{}'", ty))?;
        let tstr = st(ty, false);
        match d {
            TypeDecl::Struct(sd) => {
                if sd.fields.is_empty() {
                    self.wr(ptr, off, "0");
                }
                let mut o = off;
                for (i, f) in sd.fields.iter().enumerate() {
                    let e = self.op(format!("extractvalue {} {}, {}", tstr, x, i));
                    self.ser_new(&f.ty, &e, ptr, o, act)?;
                    o += words(tt, &f.ty)?;
                }
                Ok(())
            }
            TypeDecl::Enum(ed) => {
                let tag = self.op(format!("extractvalue {} {}, 0", tstr, x));
                let tag = if tt.byte_enums.contains(ty) {
                    self.op(format!("zext i8 {tag} to i64"))
                } else {
                    tag
                };
                let tw = match act {
                    Some(a) => self.op(format!("select i1 {}, i64 {}, i64 0", a, tag)),
                    None => tag.clone(),
                };
                self.wr(ptr, off, &tw);
                let mut o = off + 1;
                let mut idx = 1usize;
                for (k, v) in ed.variants.iter().enumerate() {
                    let mut ak: Option<String> = None;
                    if !v.fields.is_empty() {
                        let mut a = self.op(format!("icmp eq i64 {}, {}", tag, k));
                        if let Some(outer) = act {
                            a = self.op(format!("and i1 {}, {}", outer, a));
                        }
                        ak = Some(a);
                    }
                    for f in &v.fields {
                        let e = self.op(format!("extractvalue {} {}, {}", tstr, x, idx));
                        self.ser_new(&f.ty, &e, ptr, o, ak.as_deref())?;
                        o += words(tt, &f.ty)?;
                        idx += 1;
                    }
                }
                Ok(())
            }
        }
    }

    /// Writes the SSA value x (of type st(ty)) as words to ptr[off..]. A purely legacy value is written as it is (the
    /// legacy ABI output stays byte-identical); a G3 application and everything nested in it goes through ser_new,
    /// also when it hangs below a legacy struct/enum (`act`: whether that legacy value is active).
    pub fn ser(&mut self, ty: &str, x: &str, ptr: &str, off: usize, act: Option<&str>) -> R<()> {
        if self.tt.union_words.contains_key(ty) && crate::llvmgen::value_enum(self.tt, ty).is_none()
        {
            return Err(native_union_word(ty));
        }
        if let Some(e) =
            crate::llvmgen::value_enum(self.tt, ty).filter(|_| self.tt.union_words.contains_key(ty))
        {
            return self.write_value_union(e, x, ptr, off, act);
        }
        if crate::llvmgen::tuple_descriptor(self.tt, ty)
            || matches!(ty, "vec<string>" | "array_bool")
        {
            let slot = self.gep(ptr, off);
            self.lines
                .push(format!("store {} {x}, ptr {slot}", lty(ty)));
            return Ok(());
        }
        if self.tt.byte_enums.contains(ty) || ty == "f64" || crate::intwidth::is_narrow(ty) {
            return self.ser_new(ty, x, ptr, off, act);
        }
        let tt = self.tt;
        if is_new_app(ty) {
            return self.ser_new(ty, x, ptr, off, act);
        }
        match ty {
            "i64" => {
                self.wr(ptr, off, x);
                Ok(())
            }
            "bool" => {
                let z = self.op(format!("zext i1 {} to i64", x));
                self.wr(ptr, off, &z);
                Ok(())
            }
            "option" | "result" => {
                let t = self.sum_tag(ty, x);
                let mut p = self.op(format!("extractvalue {} {}, 1", st(ty, false), x));
                if ty == "option" {
                    // The payload of None is serialized as 0
                    p = self.op(format!("select i1 {}, i64 {}, i64 0", t, p));
                }
                let z = self.op(format!("zext i1 {} to i64", t));
                self.wr(ptr, off, &z);
                self.wr(ptr, off + 1, &p);
                Ok(())
            }
            _ => {
                let d = tt.decl(ty).ok_or_else(|| format!("'{}'", ty))?;
                let tstr = st(ty, false);
                match d {
                    TypeDecl::Struct(sd) => {
                        if sd.fields.is_empty() {
                            self.wr(ptr, off, "0");
                        }
                        let mut o = off;
                        for (i, f) in sd.fields.iter().enumerate() {
                            let e = self.op(format!("extractvalue {} {}, {}", tstr, x, i));
                            self.ser(&f.ty, &e, ptr, o, act)?;
                            o += words(tt, &f.ty)?;
                        }
                        Ok(())
                    }
                    TypeDecl::Enum(ed) => {
                        // legacy words are written as they are; only a G3 application below has its inactivity made explicit
                        let tag = self.op(format!("extractvalue {} {}, 0", tstr, x));
                        self.wr(ptr, off, &tag);
                        let mut o = off + 1;
                        let mut idx = 1usize;
                        for (k, v) in ed.variants.iter().enumerate() {
                            let mut ak: Option<String> = act.map(|s| s.to_string());
                            if self.variant_has_new(v) {
                                let mut a = self.op(format!("icmp eq i64 {}, {}", tag, k));
                                if let Some(outer) = act {
                                    a = self.op(format!("and i1 {}, {}", outer, a));
                                }
                                ak = Some(a);
                            }
                            for f in &v.fields {
                                let e = self.op(format!("extractvalue {} {}, {}", tstr, x, idx));
                                self.ser(&f.ty, &e, ptr, o, ak.as_deref())?;
                                o += words(tt, &f.ty)?;
                                idx += 1;
                            }
                        }
                        Ok(())
                    }
                }
            }
        }
    }
}

/// The C ABI target the wrapper follows. Apple arm64 differs in the typed two-word return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbiTarget {
    SysV,
    AppleArm64,
    WinX64,
}

/// All supported targets use 64-bit pointers and natural integer alignment.
pub(crate) fn owned_layout(ty: &str, tt: &TypeTable) -> (usize, usize) {
    match ty {
        "array" => (8, 8),
        "array_u16" => (2, 2),
        _ => crate::llvmgen::native_vec_elem(ty).map_or((1, 1), |elem| field_layout(tt, elem)),
    }
}

pub(crate) fn record_layout(tt: &TypeTable, record: &StructDecl) -> (usize, usize) {
    fields_layout(tt, &record.fields)
}

pub(crate) fn enum_size(tt: &TypeTable, e: &EnumDecl) -> usize {
    8 + e
        .variants
        .iter()
        .map(|v| fields_layout(tt, &v.fields).0)
        .max()
        .unwrap_or(0)
        .next_multiple_of(8)
}

pub(crate) fn field_layout(tt: &TypeTable, ty: &str) -> (usize, usize) {
    use crate::llvmgen::{host_field_enum, host_option_payload, host_record_any};
    match ty {
        "string" | "array_u8" => (24, 8),
        "bool" => (1, 1),
        t if tt.byte_enums.contains(t) => (1, 1),
        "f64" => (8, 8),
        t if t.starts_with("vec<") => (24, 8),
        t => {
            if let Some(payload) = host_option_payload(t) {
                let (size, align) = field_layout(tt, payload);
                ((align + size).next_multiple_of(align), align)
            } else if let Some(s) = host_record_any(tt, t) {
                record_layout(tt, s)
            } else if let Some(e) = host_field_enum(tt, t) {
                (enum_size(tt, e), 8)
            } else {
                let bytes = crate::intwidth::of(t).unwrap().bits as usize / 8;
                (bytes, bytes)
            }
        }
    }
}

fn fields_layout(tt: &TypeTable, fields: &[FieldDecl]) -> (usize, usize) {
    let (mut offset, mut align) = (0usize, 1usize);
    for f in fields {
        let (size, a) = field_layout(tt, &f.ty);
        offset = offset.next_multiple_of(a) + size;
        align = align.max(a);
    }
    (offset.next_multiple_of(align), align)
}

/// Descriptor checks may be scheduled before content checks at a state entry.
fn record_field_checks(ptr: &str, ty: &str) -> (Option<String>, Vec<String>) {
    if ty == "bool" {
        return (
            None,
            vec![format!("call void @pruv_check_bool(ptr {ptr}, i64 1)")],
        );
    }
    let descriptor = format!("call void @pruv_owned_check_v1(ptr {ptr}, i64 1, i64 1)");
    let contents = if ty == "string" {
        vec![
            format!("{ptr}.v = load {{ ptr, i64, i64 }}, ptr {ptr}"),
            format!("{ptr}.d = extractvalue {{ ptr, i64, i64 }} {ptr}.v, 0"),
            format!("{ptr}.n = extractvalue {{ ptr, i64, i64 }} {ptr}.v, 1"),
            format!("call void @pruv_check_utf8(ptr {ptr}.d, i64 {ptr}.n)"),
        ]
    } else {
        Vec::new()
    };
    (Some(descriptor), contents)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordCheck {
    Tags,
    Descriptors,
    Elements,
    Bool,
    Utf8,
    Regions,
    // Validate one mixed argument, including each initialized element, before starting the next.
    Argument,
}

/// Storage written by the raw entry, including the hidden Windows return slot.
fn output_region(
    tt: &TypeTable,
    f: &Function,
    target: AbiTarget,
) -> R<Option<(&'static str, usize)>> {
    let rt = f.ret.as_str();
    if crate::borrowed::record_result(f).is_some() {
        return Ok(None);
    }
    let bytes = if crate::borrowed::option_view_result(rt) {
        24
    } else if let Some(e) = crate::llvmgen::host_enum(tt, rt) {
        enum_size(tt, e)
    } else if let Some(record) = crate::llvmgen::enum_error_record(tt, rt) {
        16 + record_layout(tt, record).0
    } else if wide_option(rt)
        || crate::llvmgen::entry_record_result(tt, f).is_some()
        || crate::llvmgen::native_option_result(tt, rt)
    {
        field_layout(tt, rt).0
    } else if let Some(size) = crate::llvmgen::host_string_sum(tt, rt) {
        size
    } else if is_array_name(rt) || rt == "str" {
        16
    } else if crate::llvmgen::host_descriptor(tt, rt)
        || crate::llvmgen::host_vec_string_ret(f)
        || crate::llvmgen::host_map_ret(f).is_some()
    {
        24
    } else if is_agg(rt) {
        words(tt, rt)? * 8
    } else if matches!(rt, "option" | "result") && target == AbiTarget::WinX64 {
        return Ok(Some(("%sret", 16)));
    } else {
        return Ok(None);
    };
    Ok(Some(("%out", bytes)))
}

type Region = (String, String, usize);

struct RecordScan<'a> {
    tt: &'a TypeTable,
    lines: Vec<String>,
    next: usize,
    prefix: &'a str,
    repr: String,
}

impl<'a> RecordScan<'a> {
    fn name(&mut self) -> String {
        self.next += 1;
        format!("{}.{}", self.prefix, self.next)
    }

    fn line(&mut self, line: String) {
        self.lines.push(format!("  {line}"));
    }

    fn op(&mut self, rhs: String) -> String {
        let id = format!("%{}", self.name());
        self.line(format!("{id} = {rhs}"));
        id
    }

    fn require(&mut self, test: &str, failure: String) {
        let id = self.name();
        self.line(format!("br i1 {test}, label %{id}.ok, label %{id}.bad"));
        self.lines.push(format!("{id}.bad:"));
        self.line(failure);
        self.line("unreachable".into());
        self.lines.push(format!("{id}.ok:"));
    }

    fn active(&mut self, tag: &str, k: usize, emit: impl FnOnce(&mut Self)) {
        let id = self.name();
        let active = self.op(format!("icmp eq i64 {tag}, {k}"));
        self.line(format!(
            "br i1 {active}, label %{id}.active, label %{id}.done"
        ));
        self.lines.push(format!("{id}.active:"));
        emit(self);
        self.line(format!("br label %{id}.done"));
        self.lines.push(format!("{id}.done:"));
    }

    fn aligned_pointer(&mut self, ptr: &str, align: usize) {
        let nonnull = self.op(format!("icmp ne ptr {ptr}, null"));
        let address = self.op(format!("ptrtoint ptr {ptr} to i64"));
        let low = self.op(format!("and i64 {address}, {}", align - 1));
        let aligned = self.op(format!("icmp eq i64 {low}, 0"));
        let valid = self.op(format!("and i1 {nonnull}, {aligned}"));
        self.require(
            &valid,
            format!("call void @pruv_panic_repr(i64 0, ptr {})", self.repr),
        );
    }

    fn tag(&mut self, ptr: &str, count: usize, check: RecordCheck, byte: bool) -> String {
        // Both Option flags and compact fieldless tags occupy one byte.
        let tag = if byte {
            let b = self.op(format!("load i8, ptr {ptr}"));
            self.op(format!("zext i8 {b} to i64"))
        } else {
            self.op(format!("load i64, ptr {ptr}"))
        };
        if matches!(check, RecordCheck::Tags | RecordCheck::Argument) {
            let ok = self.op(format!("icmp ult i64 {tag}, {count}"));
            self.require(
                &ok,
                format!("call void @pruv_panic_repr(i64 {tag}, ptr {})", self.repr),
            );
        }
        tag
    }

    fn fields(
        &mut self,
        lt: &str,
        ptr: &str,
        fields: &[FieldDecl],
        offset: usize,
        check: RecordCheck,
        region: &mut dyn FnMut(&mut Self, &str, Region),
    ) {
        for (i, field) in fields.iter().enumerate() {
            let slot = self.op(format!(
                "getelementptr {lt}, ptr {ptr}, i32 0, i32 {}",
                i + offset
            ));
            self.walk(&field.ty, &slot, check, region);
        }
    }

    fn walk(
        &mut self,
        ty: &str,
        ptr: &str,
        check: RecordCheck,
        region: &mut dyn FnMut(&mut Self, &str, Region),
    ) {
        use crate::llvmgen::{
            host_field_enum, host_option_payload, host_record_any, native_vec_elem,
        };
        if let Some(record) = host_record_any(self.tt, ty) {
            self.fields(&lty(ty), ptr, &record.fields, 0, check, region);
        } else if let Some(elem) = host_option_payload(ty) {
            if crate::intwidth::is_wide_arg(elem) || elem == "u8" {
                if matches!(check, RecordCheck::Tags | RecordCheck::Argument) {
                    self.tag(ptr, 2, check, true);
                }
                return;
            }
            let payload_off = field_layout(self.tt, elem).1;
            let tag = self.tag(ptr, 2, check, true);
            self.active(&tag, 1, |scan| {
                let slot = scan.op(format!("getelementptr i8, ptr {ptr}, i64 {payload_off}"));
                scan.walk(elem, &slot, check, region);
            });
        } else if let Some(e) = host_field_enum(self.tt, ty) {
            let tag = self.tag(
                ptr,
                e.variants.len(),
                check,
                self.tt.byte_enums.contains(ty),
            );
            for (k, variant) in e
                .variants
                .iter()
                .enumerate()
                .filter(|(_, v)| !v.fields.is_empty())
            {
                self.active(&tag, k, |scan| {
                    scan.fields(
                        &format!("%pruv_v_{ty}__{}", variant.name),
                        ptr,
                        &variant.fields,
                        1,
                        check,
                        region,
                    )
                });
            }
        } else if ty == "bool" && matches!(check, RecordCheck::Bool | RecordCheck::Argument) {
            self.line(format!("call void @pruv_check_bool(ptr {ptr}, i64 1)"));
        } else if matches!(ty, "string" | "array_u8" | "array" | "array_u16")
            || ty.starts_with("vec<")
        {
            if check == RecordCheck::Tags {
                return;
            }
            let (size, align) = owned_layout(ty, self.tt);
            if matches!(check, RecordCheck::Descriptors | RecordCheck::Argument) {
                self.line(format!(
                    "call void @pruv_owned_check_v1(ptr {ptr}, i64 {size}, i64 {align})"
                ));
            }
            let data = self.op(format!("load ptr, ptr {ptr}"));
            let len = self.op(format!("getelementptr i64, ptr {ptr}, i64 1"));
            let len = self.op(format!("load i64, ptr {len}"));
            if check == RecordCheck::Regions {
                let cap = self.op(format!("getelementptr i64, ptr {ptr}, i64 2"));
                let cap = self.op(format!("load i64, ptr {cap}"));
                region(self, ptr, (data.clone(), cap, size));
            }
            if matches!(check, RecordCheck::Utf8 | RecordCheck::Argument) && ty == "string" {
                self.line(format!("call void @pruv_check_utf8(ptr {data}, i64 {len})"));
            }
            if matches!(check, RecordCheck::Bool | RecordCheck::Argument) && ty == "vec<bool>" {
                self.line(format!("call void @pruv_check_bool(ptr {data}, i64 {len})"));
            }
            if check == RecordCheck::Descriptors {
                return;
            }
            if let Some(elem) = native_vec_elem(ty).filter(|t| {
                *t == "string"
                    || host_record_any(self.tt, t).is_some()
                    || crate::llvmgen::text_enum(self.tt, t).is_some()
                    || crate::llvmgen::value_enum(self.tt, t).is_some()
                        && matches!(
                            check,
                            RecordCheck::Elements | RecordCheck::Bool | RecordCheck::Argument
                        )
            }) {
                let id = self.name();
                let id = if check == RecordCheck::Regions || self.prefix != "record" {
                    id
                } else {
                    format!("elemchk.{id}")
                };
                self.line(format!("br label %{id}.start"));
                self.lines.push(format!("{id}.start:"));
                self.line(format!("br label %{id}.loop"));
                self.lines.push(format!("{id}.loop:"));
                self.line(format!(
                    "%{id}.i = phi i64 [ 0, %{id}.start ], [ %{id}.next, %{id}.latch ]"
                ));
                let done = self.op(format!("icmp eq i64 %{id}.i, {len}"));
                self.line(format!("br i1 {done}, label %{id}.done, label %{id}.item"));
                self.lines.push(format!("{id}.item:"));
                let slot = self.op(format!(
                    "getelementptr {}, ptr {data}, i64 %{id}.i",
                    lty(elem)
                ));
                if check == RecordCheck::Elements {
                    // GAPFIX-14c F3: a value-enum element's bool payloads wait for the Bool phase, so every element
                    // tag is checked before any bool byte is read
                    self.walk(elem, &slot, RecordCheck::Tags, region);
                    if crate::llvmgen::value_enum(self.tt, elem).is_none() {
                        self.walk(elem, &slot, RecordCheck::Descriptors, region);
                    }
                }
                self.walk(elem, &slot, check, region);
                self.line(format!("br label %{id}.latch"));
                self.lines.push(format!("{id}.latch:"));
                self.line(format!("%{id}.next = add i64 %{id}.i, 1"));
                self.line(format!("br label %{id}.loop"));
                self.lines.push(format!("{id}.done:"));
            }
        }
    }

    fn overlap(&mut self, a: &Region, b: &Region, distinct: Option<(&str, &str)>, failure: &str) {
        let (ap, an, ae) = a;
        let (bp, bn, be) = b;
        let hit = self.op(format!(
            "call i1 @pruv_overlap(ptr {ap}, i64 {an}, i64 {ae}, ptr {bp}, i64 {bn}, i64 {be})"
        ));
        let mut ok = self.op(format!("xor i1 {hit}, true"));
        if let Some((a, b)) = distinct {
            let same = self.op(format!("icmp eq ptr {a}, {b}"));
            ok = self.op(format!("or i1 {ok}, {same}"));
        }
        self.require(&ok, failure.into());
    }
}

// A raw mixed entry needs a complete region list. Other ABI forms (e.g. sealed word
// records and borrowed views) use their own marshalling and can only use the typed entry.
fn mixed_raw_signature(tt: &TypeTable, f: &Function) -> bool {
    use crate::llvmgen::{
        host_descriptor, host_record_param, host_record_result, host_state, host_vec_string_ret,
        mixed_vec_string,
    };
    let scalar = |t: &str| t == "bool" || crate::intwidth::of(t).is_some();
    f.params.iter().all(|p| {
        scalar(&p.ty)
            || mixed_vec_string(tt, f, p)
            || host_descriptor(tt, &p.ty)
            || host_record_param(tt, p).is_some()
            || host_state(tt, p).is_some()
            || p.take && p.ty == "array_u8"
            || p.mode_pos.is_some() && is_array_name(&p.ty)
    }) && (f.ret == "unit"
        || scalar(&f.ret)
        || host_descriptor(tt, &f.ret)
        || host_vec_string_ret(f)
        || host_record_result(tt, &f.ret).is_some())
}

fn scan_entry_records(
    f: &Function,
    tt: &TypeTable,
    m: &mut Mod,
    mixed: bool,
) -> R<(Vec<String>, Vec<String>, Vec<String>)> {
    use crate::llvmgen::{
        expanded_host_record, host_descriptor, host_record_param, host_state, host_vec_struct,
    };
    let expanded_vector = |ty: &str| {
        host_vec_struct(tt, ty).is_some_and(expanded_host_record)
            || crate::llvmgen::host_vec_enum(tt, ty).is_some()
    };
    // GAPFIX-34 audit #2: an `inout` state record with scalar `Option` fields gets the typed root walk too (tags,
    // bool payload bytes), so the raw entry refuses a bad representation before the body
    let needed = mixed
        || f.params.iter().any(|p| {
            crate::llvmgen::owning_record_option(tt, &p.ty)
                || host_record_param(tt, p).is_some()
                || host_state(tt, p).is_some_and(expanded_host_record)
                || crate::llvmgen::enum_with_expanded_records(tt, &p.ty)
                || expanded_vector(&p.ty)
                || crate::llvmgen::host_tuple(tt, &p.ty).is_some_and(|tuple| {
                    tuple.fields.iter().any(|field| expanded_vector(&field.ty))
                })
        });
    if !needed {
        return Ok((vec![], vec![], vec![]));
    }
    m.uses_repr = true;
    m.overlap = true;
    m.record_checks = true;
    let repr = m.string("record tag or pointer");
    let name = m.string(&crate::emit_common::type_disp(&f.name));
    let msg = m.string("overlapping argument storage");
    let failure = format!("call void @pruv_panic_requires(ptr {name}, ptr {msg})");
    let mut scan = RecordScan {
        tt,
        lines: Vec::new(),
        next: 0,
        prefix: "record",
        repr,
    };
    let mut roots = Vec::new();
    // PERFDEBT-2: roots the safe binding passes as a typed Rust value (`&pe::R`, `&mut pe::R`, `&pe::E`,
    // `&pe::PruvOption<T>`); their representation checks sit between TYPED_BEGIN / TYPED_END and `__typed` drops them
    let mut typed_roots = Vec::new();
    let mut inouts = Vec::new();
    for p in &f.params {
        let first = roots.len();
        let ptr = format!("%a.{}", mangle(&p.name));
        if let Some(tuple) = crate::llvmgen::host_tuple(tt, &p.ty) {
            scan.aligned_pointer(&ptr, 8);
            let mut offset = 0;
            for field in &tuple.fields {
                if crate::llvmgen::tuple_descriptor(tt, &field.ty) {
                    let slot = scan.op(format!("getelementptr i64, ptr {ptr}, i64 {offset}"));
                    roots.push((field.ty.as_str(), slot));
                    typed_roots.push(false);
                }
                offset += words(tt, &field.ty).expect("eligible tuple field has a word layout");
            }
        } else if crate::llvmgen::option_state(tt, p) {
            // The typed caller already supplies the internal tag and an owned mutable payload.
            inouts.push((ptr.clone(), field_layout(tt, &p.ty).0.to_string(), 1));
            roots.push((p.ty.as_str(), ptr));
            typed_roots.push(true);
        } else if crate::llvmgen::owning_record_option(tt, &p.ty) {
            // Convert the entry's full-word tag to the internal Option. Copy only active payload bytes,
            // preserving their raw representation for the subsequent record checks.
            let lt = lty(&p.ty);
            let size = field_layout(tt, g_arg(&p.ty)).0;
            let slot = format!("%option.{}", mangle(&p.name));
            scan.line(format!("{slot} = alloca {lt}"));
            scan.line(format!("store {lt} zeroinitializer, ptr {slot}"));
            if !mixed {
                scan.lines.push(TYPED_BEGIN.into());
            }
            scan.aligned_pointer(&ptr, 8);
            if !mixed {
                scan.lines.push(TYPED_END.into());
            }
            let tag = scan.op(format!("load i64, ptr {ptr}"));
            if !mixed {
                scan.lines.push(TYPED_BEGIN.into());
            }
            let valid = scan.op(format!("icmp ult i64 {tag}, 2"));
            let msg = m.string("option tag");
            scan.require(
                &valid,
                format!("call void @pruv_panic_repr(i64 {tag}, ptr {msg})"),
            );
            if !mixed {
                scan.lines.push(TYPED_END.into());
            }
            scan.active(&tag, 1, |scan| {
                let src = scan.op(format!("getelementptr i8, ptr {ptr}, i64 8"));
                let dest = scan.op(format!("getelementptr {lt}, ptr {slot}, i32 0, i32 1"));
                let bytes = scan.op(format!("load [{size} x i8], ptr {src}"));
                scan.line(format!("store [{size} x i8] {bytes}, ptr {dest}"));
                scan.line(format!("store i1 true, ptr {slot}"));
            });
            roots.push((p.ty.as_str(), slot));
            // The Rust binding constructs the active record from typed fields and
            // checks all buffer lengths, just as for a direct record below. Raw and
            // mixed entries retain the full descriptor and content walks.
            typed_roots.push(crate::llvmgen::host_record_any(tt, g_arg(&p.ty)).is_some());
            if mixed {
                inouts.push((ptr, (size + 8).to_string(), 1));
            }
        } else if wide_option(&p.ty) || crate::llvmgen::host_enum(tt, &p.ty).is_some() {
            if !mixed {
                scan.lines.push(TYPED_BEGIN.into());
            }
            scan.aligned_pointer(&ptr, field_layout(tt, &p.ty).1);
            if !mixed {
                scan.lines.push(TYPED_END.into());
            }
            roots.push((p.ty.as_str(), ptr));
            typed_roots.push(true);
        } else if let Some(record) = host_record_param(tt, p).or_else(|| host_state(tt, p)) {
            let (size, align) = record_layout(tt, record);
            if !mixed {
                scan.lines.push(TYPED_BEGIN.into());
            }
            scan.aligned_pointer(&ptr, align);
            if !mixed {
                scan.lines.push(TYPED_END.into());
            }
            if mixed || p.mode_pos.is_some() {
                inouts.push((ptr.clone(), size.to_string(), 1));
            }
            roots.push((p.ty.as_str(), ptr));
            typed_roots.push(true);
        } else if host_descriptor(tt, &p.ty)
            || p.ty == "vec<string>"
            || p.take && p.ty == "array_u8"
        {
            // a read Vec<String> the binding passes as the host's `&[String]` view (typed_ld below) has Rust String
            // elements, not owned descriptors: its own scan checks it, and walking it here read each element as
            // { ptr, len, cap } and panicked on the next String's cap word (GAPFIX-3B)
            if p.ty == "vec<string>" && !p.take && crate::llvmgen::host_vec_string(f, p) {
                continue;
            }
            if mixed {
                scan.aligned_pointer(&ptr, 8);
                inouts.push((ptr.clone(), "24".into(), 1));
            }
            roots.push((p.ty.as_str(), ptr));
            // GAPFIX-23: a host-view parameter's data is the hand buffer: `__typed` (renamed `__hostview`) never walks it
            typed_roots.push(
                crate::llvmgen::host_vec_enum(tt, &p.ty).is_some()
                    || m.host_views.contains(&(f.name.clone(), p.name.clone())),
            );
        } else if p.mode_pos.is_some() && is_array_name(&p.ty) {
            let size = match p.ty.as_str() {
                "array" => 8,
                "array_u16" => 2,
                _ => 1,
            };
            // The direct array guard precedes the entire record scan, including
            // mixed entries. Keep the bool content check in argument order.
            if mixed && p.ty == "array_bool" {
                scan.line(format!(
                    "call void @pruv_check_bool(ptr {ptr}.a, i64 {ptr}.n)"
                ));
            }
            inouts.push((format!("{ptr}.a"), format!("{ptr}.n"), size));
        } else if p.mode_pos.is_some() {
            inouts.push((
                ptr,
                "1".into(),
                crate::intwidth::of(&p.ty).map_or(1, |w| w.bits as usize / 8),
            ));
        }
        if mixed {
            // GAPFIX7B-A4 (GAPFIX-14c F3): arguments stay in declaration order; within one argument the checks run
            // in the R-6p-21 phases across all its fields (tags, active payloads' descriptors and elements, bools,
            // then UTF-8), so no field's bytes are read before every descriptor of the argument is checked
            for (ty, slot) in &roots[first..] {
                for phase in [
                    RecordCheck::Tags,
                    RecordCheck::Descriptors,
                    RecordCheck::Elements,
                    RecordCheck::Bool,
                    RecordCheck::Utf8,
                ] {
                    scan.walk(ty, slot, phase, &mut |_, _, _| {});
                }
            }
        }
    }
    if wide_option(&f.ret)
        || crate::llvmgen::entry_record_result(tt, f).is_some()
        || crate::llvmgen::native_option_result(tt, &f.ret)
    {
        inouts.push(("%out".into(), field_layout(tt, &f.ret).0.to_string(), 1));
    } else if crate::llvmgen::host_record(tt, &f.ret).is_some_and(|record| {
        !expanded_host_record(record) && record.fields.iter().any(|field| field.ty == "array_u8")
    }) {
        // R-6f-16 byte-buffer results occupy whole words, including narrow scalar fields.
        inouts.push(("%out".into(), words(tt, &f.ret)?.to_string(), 8));
    } else if host_descriptor(tt, &f.ret) || crate::llvmgen::host_vec_string_ret(f) {
        inouts.push(("%out".into(), "24".into(), 1));
    } else if let Some(record) = crate::llvmgen::enum_error_record(tt, &f.ret) {
        inouts.push((
            "%out".into(),
            (16 + record_layout(tt, record).0).to_string(),
            1,
        ));
    } else if let Some(size) = crate::llvmgen::host_string_sum(tt, &f.ret) {
        // R-6f-8 / R-6f-23: the tagged result slot is compared with every owned region of the record arguments
        inouts.push(("%out".into(), size.to_string(), 1));
    }
    // Each phase walk of one root defines nothing used outside it, so a TYPED block joins straight-line code
    // (abi_of_target adds a branch where a dropped block leaves two labels in a row).
    let typed_walk = |scan: &mut RecordScan, phase: RecordCheck| {
        for ((ty, ptr), typed) in roots.iter().zip(&typed_roots) {
            let skip = *typed || phase == RecordCheck::Utf8;
            if skip {
                scan.lines.push(TYPED_BEGIN.into());
            }
            scan.walk(ty, ptr, phase, &mut |_, _, _| {});
            if skip {
                scan.lines.push(TYPED_END.into());
            }
        }
    };
    if !mixed {
        for phase in [
            RecordCheck::Tags,
            RecordCheck::Descriptors,
            RecordCheck::Elements,
        ] {
            typed_walk(&mut scan, phase);
        }
    }
    let descriptors = std::mem::take(&mut scan.lines);
    if !mixed {
        for phase in [RecordCheck::Bool, RecordCheck::Utf8] {
            typed_walk(&mut scan, phase);
        }
    }
    let content = std::mem::take(&mut scan.lines);
    // GAPFIX-3C: walk the validated descriptor tree once, push every owned region and every inout region into a runtime
    // list, then sort and sweep it in one call (O(N log N)). The old replay compared every region with a second walk
    // of every root: O(R^2) calls of @pruv_overlap per entry call. Validation (tags, descriptors, elements) runs
    // before this, so the list is bounded by memory the host really passed; inout regions are not compared with each
    // other here (the flat checks do that).
    m.region_check = true;
    scan.lines.push(OVL_BEGIN.into());
    scan.line("%regions = alloca [5 x i64]".into());
    scan.line("store [5 x i64] zeroinitializer, ptr %regions".into());
    // The mixed sweep also compares argument slots, inout regions and the result to one another.
    let kind = if mixed { 0 } else { 1 };
    for (ptr, len, eb) in &inouts {
        scan.line(format!("call void @pruv_region_push_v1(ptr %regions, ptr {ptr}, i64 {len}, i64 {eb}, i64 {kind})"));
    }
    for (ty, ptr) in roots.iter() {
        scan.walk(ty, ptr, RecordCheck::Regions, &mut |scan, _, (data, cap, size)| {
            scan.line(format!("call void @pruv_region_push_v1(ptr %regions, ptr {data}, i64 {cap}, i64 {size}, i64 0)"));
        });
    }
    let hit = scan.op("call i32 @pruv_region_check_v1(ptr %regions)".into());
    let ok = scan.op(format!("icmp eq i32 {hit}, 0"));
    scan.require(&ok, failure);
    scan.lines.push(OVL_END.into());
    Ok((descriptors, content, scan.lines))
}

/// RGN: marker lines around every argument-overlap block (R-6p-14, R-6p-15, R-6p-17, R-6p-21 region list, flat pairs).
/// The raw C entry drops the markers and keeps the blocks; `__typed` drops the blocks. Its only supported caller is
/// the safe Rust binding, where a taken value is moved, an inout one is `&mut`, `%out` is binding-local and every
/// `PruvOwned` exclusively owns its allocation, so the only overlap a caller can build is read vs read, which the
/// body cannot observe (reads are never written or freed). Each block starts inside a basic block and ends with a
/// label or before one, and defines nothing used after it, so skipping it joins straight-line code.
const OVL_BEGIN: &str = ";pruv.overlap{";
const OVL_END: &str = ";pruv.overlap}";

/// PERFDEBT-2 (LLVMSLOW-C1): marker lines around the representation checks of an entry root that the safe binding
/// passes as a typed Rust value (a host record or state `&pe::R` / `&mut pe::R`, a host enum `&pe::E`, a wide
/// option `&pe::PruvOption<T>`; SPEC R-6p-14 typed-entry note). The raw C entry keeps the blocks, `__typed` drops
/// them: a Rust reference is non-null and aligned, Rust enum / PruvOption / bool values have valid tags and bytes,
/// and every nested `PruvOwned` descriptor comes from the private-field PruvOwned API (pruv_owned_alloc_v1 bounds
/// cap <= 2^40 and the byte size, push keeps len <= cap, data is null exactly when cap is 0). PruvText fields carry the UTF-8 invariant.
const TYPED_BEGIN: &str = ";pruv.typed{";
const TYPED_END: &str = ";pruv.typed}";

pub(crate) fn integer_extension(target: AbiTarget, ty: &str) -> &'static str {
    match (target, ty) {
        (AbiTarget::SysV | AbiTarget::AppleArm64, "u8" | "u16") => "zeroext",
        (AbiTarget::SysV | AbiTarget::AppleArm64, "i8" | "i16") => "signext",
        _ => "",
    }
}

pub fn abi_of(f: &Function, tt: &TypeTable, target: AbiTarget, m: &mut Mod) -> R<String> {
    abi_of_target(f, tt, target, m, "entry")
}

/// Python `abi_of(f, tt, m, target)`: `callee` is the internal function the wrapper calls, `entry` (checked, legacy) or
/// `body` (G4 explicit mode when the host boundary needs no requires check). The representation checks run in every mode.
pub fn abi_of_target(
    f: &Function,
    tt: &TypeTable,
    target: AbiTarget,
    m: &mut Mod,
    callee: &str,
) -> R<String> {
    // GAPFIX-17 audit: a native-layout enum reached by the word ABI is refused at the entry's own position
    abi_of_target_words(f, tt, target, m, callee).map_err(|e| {
        e.replacen(
            &crate::llvmgen::e2_diag(0, 0, ""),
            &crate::llvmgen::e2_diag(f.line, f.col, ""),
            1,
        )
    })
}

fn abi_of_target_words(
    f: &Function,
    tt: &TypeTable,
    target: AbiTarget,
    m: &mut Mod,
    callee: &str,
) -> R<String> {
    let map_kind = crate::llvmgen::host_map_params(f);
    if crate::emit_common::has_llvm_unsupported_int_sig(f, tt) {
        return Err(crate::emit_common::SMALL_INT_HOST_ERROR.into());
    }
    // G5 A3: defensive; an inout function is host-visible only as an explicit-mode host entry (the caller filters host)
    if crate::llvmgen::host_unsupported_ext(f, tt) || (crate::llvmgen::has_inout(f) && !m.explicit)
    {
        return Err(format!(
            "llvmgen: {} has no host ABI wrapper (inout or extended signature)",
            f.name
        ));
    }
    let n = mangle(&f.name);
    let mut ext: Vec<String> = Vec::new();
    let mut pre: Vec<String> = Vec::new();
    // GAPFIX-14c4 (audit): Option<str> / Option<[u16]> length checks, placed with the other lengths
    let mut opt_lens: Vec<String> = Vec::new();
    // GAPFIX-14c4 (audit): the bool bytes and the payload copy of `Option<Vec<T>>`, after every shape check
    let mut optvec_contents: Vec<String> = Vec::new();
    let mut args: Vec<String> = Vec::new();
    let mut tuple_slots = Vec::new();
    let mut w = Words::new(tt);
    let mut descriptors = Vec::new();
    let mut nested_descriptors = Vec::new();
    let mut state_regions = Vec::new();
    let mut nested_overlap = Vec::new();
    // GAPFIX-14c4 (audit 2): descriptor buffer / capacity loads the overlap checks use (nested ones too), emitted
    // before every overlap block; and the Option<Vec<T>> overlap lines, after all content checks
    let mut ovl_loads: Vec<String> = Vec::new();
    let mut optvec_overlap: Vec<String> = Vec::new();
    // Expand enum fields into the same descriptor checks used by direct inputs.
    // Inactive fields point to canonical empty storage, never to inactive payload bytes.
    let mut tags = Vec::new();
    let mut inputs = Vec::new();
    let mut enum_regions = Vec::new();
    let mixed = f
        .params
        .iter()
        .any(|p| crate::llvmgen::mixed_vec_string(tt, f, p));
    let (record_descriptors, record_contents, record_overlap) =
        scan_entry_records(f, tt, m, mixed)?;
    let direct = crate::llvmgen::direct_typed_words(tt, f);
    let split_options = direct.is_some() || crate::llvmgen::split_option_inputs(f);
    let large = crate::llvmgen::typed_large_result(tt, f);
    let byte_result = tt.byte_enums.contains(&f.ret);
    let mut typed_loads = Vec::new();
    let mut raw_checks = Vec::new();
    // A standalone scalar option only needs a valid pointer and a byte tag.
    // The record walker already checks these roots when it scans a compound entry.
    if record_descriptors.is_empty() && f.params.iter().any(|p| wide_option(&p.ty)) {
        m.uses_repr = true;
        let mut scan = RecordScan {
            tt,
            lines: Vec::new(),
            next: 0,
            prefix: "record",
            repr: m.string("record tag or pointer"),
        };
        for p in f.params.iter().filter(|p| wide_option(&p.ty)) {
            let ptr = format!("%a.{}", mangle(&p.name));
            scan.aligned_pointer(&ptr, field_layout(tt, &p.ty).1);
            scan.tag(&ptr, 2, RecordCheck::Tags, true);
        }
        if split_options {
            tags.push(TYPED_BEGIN.into());
        }
        tags.extend(scan.lines);
        if split_options {
            tags.push(TYPED_END.into());
        }
    }
    let take_bytes = |p: &Param| p.take && p.ty == "array_u8";
    let multiple_takes = f
        .params
        .iter()
        .filter(|p| {
            p.take
                && (crate::llvmgen::host_descriptor(tt, &p.ty)
                    || is_array_name(&p.ty)
                    || p.ty == "str")
        })
        .count()
        > 1;
    let mut tuple_inputs = false;
    for p in &f.params {
        inputs.push((p.clone(), false));
        let q = mangle(&p.name);
        if let Some(tuple) = crate::llvmgen::host_tuple(tt, &p.ty) {
            tuple_inputs = true;
            let mut off = 0;
            for field in &tuple.fields {
                if crate::llvmgen::tuple_descriptor(tt, &field.ty) {
                    let mut input = p.clone();
                    input.ty = field.ty.clone();
                    input.name = format!("tuple.{q}.{off}");
                    let name = mangle(&input.name);
                    tags.push(format!(
                        "  %a.{name} = getelementptr i64, ptr %a.{q}, i64 {off}"
                    ));
                    inputs.push((input, true));
                }
                off += words(tt, &field.ty)?;
            }
            continue;
        }
        let Some(e) = crate::llvmgen::host_enum(tt, &p.ty) else {
            continue;
        };
        if crate::llvmgen::enum_with_expanded_records(tt, &p.ty) {
            continue;
        }
        let msg = m.string(&format!("enum {}", crate::emit_common::type_disp(&e.name)));
        m.uses_repr = true;
        tags.extend([
            format!("  %tag.{q} = load i64, ptr %a.{q}"),
            format!("  %valid.{q} = icmp ult i64 %tag.{q}, {}", e.variants.len()),
            format!("  br i1 %valid.{q}, label %valid.{q}.ok, label %valid.{q}.bad"),
            format!("valid.{q}.bad:"),
            format!("  call void @pruv_panic_repr(i64 %tag.{q}, ptr {msg})"),
            "  unreachable".into(),
            format!("valid.{q}.ok:"),
            format!("  %empty.{q} = alloca {{ ptr, i64, i64 }}"),
            format!("  store {{ ptr, i64, i64 }} zeroinitializer, ptr %empty.{q}"),
        ]);
        for (k, v) in e
            .variants
            .iter()
            .enumerate()
            .filter(|(_, v)| !v.fields.is_empty())
        {
            tags.push(format!("  %active.{q}.{k} = icmp eq i64 %tag.{q}, {k}"));
            for (i, field) in v.fields.iter().enumerate() {
                let fp = format!("%field.{q}.{k}.{i}");
                tags.push(format!(
                    "  {fp} = getelementptr %pruv_v_{}__{}, ptr %a.{q}, i32 0, i32 {}",
                    e.name,
                    v.name,
                    i + 1
                ));
                let mut leaves = Vec::new();
                if let Some(s) = crate::llvmgen::host_record_any(tt, &field.ty) {
                    for (j, sf) in s.fields.iter().enumerate() {
                        let ptr = format!("{fp}.{j}");
                        tags.push(format!(
                            "  {ptr} = getelementptr {}, ptr {fp}, i32 0, i32 {j}",
                            lty(&s.name)
                        ));
                        leaves.push((ptr, sf));
                    }
                } else {
                    leaves.push((fp, field));
                }
                for (ptr, leaf) in leaves {
                    let mut input = p.clone();
                    input.name = ptr.clone();
                    input.ty = leaf.ty.clone();
                    let name = mangle(&input.name);
                    tags.push(format!(
                        "  %a.{name} = select i1 %active.{q}.{k}, ptr {ptr}, ptr %empty.{q}"
                    ));
                    // GAPFIX-18 audit: a fieldless enum payload field (`x: B`) or `x: Option<B>` has its tag word (and
                    // the option flag byte) checked like the outer tag; an inactive variant reads the zeroed slot
                    let inner = host_option_payload(&leaf.ty)
                        .filter(|t| leaf.ty != "option" && fieldless_enum(tt, t));
                    if let Some(bt) =
                        inner.or(Some(leaf.ty.as_str()).filter(|t| fieldless_enum(tt, t)))
                    {
                        let n = match tt.decl(bt) {
                            Some(TypeDecl::Enum(e)) => e.variants.len(),
                            _ => 0,
                        };
                        let bmsg = m.string(&format!("enum {}", crate::emit_common::type_disp(bt)));
                        let tag_ptr = if inner.is_some() {
                            tags.extend([
                                format!("  %oflag.{name} = load i8, ptr %a.{name}"),
                                format!("  %oflag.{name}.ok = icmp ult i8 %oflag.{name}, 2"),
                                format!("  br i1 %oflag.{name}.ok, label %oflag.{name}.good, label %oflag.{name}.bad"),
                                format!("oflag.{name}.bad:"),
                                format!("  %oflag.{name}.w = zext i8 %oflag.{name} to i64"),
                                format!("  call void @pruv_panic_repr(i64 %oflag.{name}.w, ptr {bmsg})"),
                                "  unreachable".into(), format!("oflag.{name}.good:"),
                                format!("  %otag.{name} = getelementptr {{ i1, {} }}, ptr %a.{name}, i32 0, i32 1", lty(bt)),
                            ]);
                            format!("%otag.{name}")
                        } else {
                            format!("%a.{name}")
                        };
                        tags.extend([
                            format!("  %btag.{name} = load i64, ptr {tag_ptr}"),
                            format!("  %btag.{name}.in = icmp ult i64 %btag.{name}, {n}"),
                        ]);
                        let ok = if inner.is_some() {
                            tags.extend([
                                format!("  %btag.{name}.none = icmp eq i8 %oflag.{name}, 0"),
                                format!(
                                    "  %btag.{name}.ok = or i1 %btag.{name}.none, %btag.{name}.in"
                                ),
                            ]);
                            format!("%btag.{name}.ok")
                        } else {
                            format!("%btag.{name}.in")
                        };
                        tags.extend([
                            format!(
                                "  br i1 {ok}, label %btag.{name}.good, label %btag.{name}.bad"
                            ),
                            format!("btag.{name}.bad:"),
                            format!("  call void @pruv_panic_repr(i64 %btag.{name}, ptr {bmsg})"),
                            "  unreachable".into(),
                            format!("btag.{name}.good:"),
                        ]);
                        continue;
                    }
                    if leaf.ty == "bool" {
                        pre.push(format!("call void @pruv_check_bool(ptr %a.{name}, i64 1)"));
                    } else if leaf.ty == "array_u8"
                        || crate::llvmgen::host_descriptor_any(tt, &leaf.ty)
                    {
                        enum_regions.push((name, owned_layout(&leaf.ty, tt).0));
                        inputs.push((input, true));
                    }
                }
            }
        }
    }
    // The top-level descriptors must all pass before following any record-vector pointer.
    let mut owned_regions = Vec::new();
    let mut region_loads = Vec::new();
    if tuple_inputs {
        for (p, field) in &inputs {
            if !field && !crate::llvmgen::host_descriptor(tt, &p.ty) {
                continue;
            }
            let q = mangle(&p.name);
            region_loads.extend([
                format!("  %owned.{q} = load {{ ptr, i64, i64 }}, ptr %a.{q}"),
                format!("  %owned.{q}.data = extractvalue {{ ptr, i64, i64 }} %owned.{q}, 0"),
                format!("  %owned.{q}.cap = extractvalue {{ ptr, i64, i64 }} %owned.{q}, 2"),
            ]);
            owned_regions.push((
                format!("%owned.{q}.data"),
                format!("%owned.{q}.cap"),
                owned_layout(&p.ty, tt).0,
                p.take,
            ));
        }
    }
    for (p, field) in &inputs {
        let q = mangle(&p.name);
        if crate::llvmgen::sealed_record(tt, &p.ty).is_some()
            || crate::llvmgen::host_tuple(tt, &p.ty).is_some()
        {
            ext.push(format!("ptr %a.{q}"));
            let ty = lty(&p.ty);
            let value = w.de(&p.ty, &format!("%a.{q}"), 0, None, false)?;
            pre.append(&mut w.lines);
            if crate::llvmgen::is_ext_t(tt, &p.ty) {
                tuple_slots.push(format!("  %tuple.{q} = alloca {ty}"));
                tuple_slots.push(format!("  store {ty} {value}, ptr %tuple.{q}"));
                args.push(format!("ptr %tuple.{q}"));
            } else {
                args.push(format!("{ty} {value}"));
            }
        } else if crate::llvmgen::option_state(tt, p) {
            ext.push(format!("ptr %a.{q}"));
            args.push(format!("ptr %a.{q}"));
        } else if crate::llvmgen::owning_record_option(tt, &p.ty) {
            ext.push(format!("ptr %a.{q}"));
            let lt = lty(&p.ty);
            if crate::llvmgen::is_ext_t(tt, &p.ty) {
                // GAPFIX-30: an `Option<Vec<R|E>>` body param is an extended (by-pointer) value
                args.push(format!("ptr %option.{q}"));
            } else {
                pre.push(format!("%record.arg.{q} = load {lt}, ptr %option.{q}"));
                args.push(format!("{lt} %record.arg.{q}"));
            }
        } else if wide_option(&p.ty)
            || crate::llvmgen::host_enum(tt, &p.ty).is_some()
            || crate::llvmgen::host_record_param(tt, p).is_some()
        {
            ext.push(format!("ptr %a.{q}"));
            if crate::llvmgen::is_ext_t(tt, &p.ty) {
                args.push(format!("ptr %a.{q}"));
            } else {
                let lt = lty(&p.ty);
                if split_options && wide_option(&p.ty) {
                    pre.push(TYPED_BEGIN.into());
                }
                pre.push(format!("%record.arg.{q} = load {lt}, ptr %a.{q}"));
                if split_options && wide_option(&p.ty) {
                    pre.push(TYPED_END.into());
                }
                args.push(format!("{lt} %record.arg.{q}"));
            }
        } else if let Some(state) = crate::llvmgen::host_state(tt, p) {
            let ptr = format!("%a.{q}");
            ext.push(format!("ptr {ptr}"));
            args.push(format!("ptr {ptr}"));
            if mixed {
                continue;
            } // Already validated and registered by the record walker.
            let msg = m.string("data of owned buffer");
            m.uses_repr = true;
            descriptors.extend([
                format!("  %null.{q} = icmp eq ptr {ptr}, null"),
                format!("  br i1 %null.{q}, label %null.{q}.bad, label %null.{q}.ok"),
                format!("null.{q}.bad:"),
                format!("  call void @pruv_panic_repr(i64 0, ptr {msg})"),
                "  unreachable".into(),
                format!("null.{q}.ok:"),
            ]);
            state_regions.push((ptr.clone(), record_layout(tt, state).0.to_string(), 1usize));
            for (i, field) in state.fields.iter().enumerate() {
                if !matches!(field.ty.as_str(), "string" | "bool" | "array_u8") {
                    continue;
                }
                let fp = format!("%state.{q}.{i}");
                descriptors.push(format!(
                    "  {fp} = getelementptr {}, ptr {ptr}, i32 0, i32 {i}",
                    lty(&state.name)
                ));
                let (descriptor, contents) = record_field_checks(&fp, &field.ty);
                if let Some(check) = descriptor {
                    descriptors.extend([
                        format!("  {check}"),
                        format!("  {fp}.buf = load ptr, ptr {fp}"),
                        format!(
                            "  {fp}.cp = getelementptr {{ ptr, i64, i64 }}, ptr {fp}, i32 0, i32 2"
                        ),
                        format!("  {fp}.cap = load i64, ptr {fp}.cp"),
                    ]);
                    state_regions.push((format!("{fp}.buf"), format!("{fp}.cap"), 1));
                }
                pre.extend(contents);
            }
        } else if let Some(kind) = (!field).then(|| map_kind(p)).flatten() {
            // LG-MAP-L3 (LG16-L2): the binding's descriptor of entry views ([key ptr, key len, value] for i64 / bool,
            // [key ptr, key len, value ptr, value len] for String) becomes a borrowed native table: keys and String
            // values point into the host map (cap 0, never freed here); after the call only the table is freed
            let (unit, ew) = if kind == "string" {
                ("strs", 4)
            } else {
                ("str", 3)
            };
            if unit == "str" {
                m.str_map = true;
            } else {
                m.text_maps.insert(unit);
            }
            descriptors.push(format!(
                "  call void @pruv_owned_check_v1(ptr %a.{q}, i64 {}, i64 8)",
                ew * 8
            ));
            ext.push(format!("ptr %a.{q}"));
            args.push(format!("ptr %map.{q}"));
            let msg = m.string("str length");
            m.uses_repr = true;
            let bound = |v: &str, tag: &str| {
                [
                    format!("%{v}.big = icmp ugt i64 %{v}, {}", 1u64 << 40),
                    format!("br i1 %{v}.big, label %{tag}.bad.{q}, label %{tag}.ok.{q}"),
                    format!("{tag}.bad.{q}:"),
                    format!("call void @pruv_panic_repr(i64 %{v}, ptr {msg})"),
                    "unreachable".into(),
                    format!("{tag}.ok.{q}:"),
                ]
            };
            pre.extend([
                format!("%md.{q} = load ptr, ptr %a.{q}"),
                format!("%mnp.{q} = getelementptr {{ ptr, i64, i64 }}, ptr %a.{q}, i32 0, i32 1"),
                format!("%mn.{q} = load i64, ptr %mnp.{q}"),
                format!("%map.{q} = call ptr @pruv_{unit}_map_new()"),
                format!("br label %mscan.start.{q}"),
                format!("mscan.start.{q}:"),
                format!("br label %mscan.{q}"),
                format!("mscan.{q}:"),
                format!("%mi.{q} = phi i64 [ 0, %mscan.start.{q} ], [ %mnext.{q}, %mlatch.{q} ]"),
                format!("%mend.{q} = icmp eq i64 %mi.{q}, %mn.{q}"),
                format!("br i1 %mend.{q}, label %mdone.{q}, label %mitem.{q}"),
                format!("mitem.{q}:"),
                format!("%mo.{q} = mul i64 %mi.{q}, {ew}"),
                format!("%me.{q} = getelementptr i64, ptr %md.{q}, i64 %mo.{q}"),
                format!("%mk.{q} = load ptr, ptr %me.{q}"),
                format!("%mkl.{q}.p = getelementptr i64, ptr %me.{q}, i64 1"),
                format!("%mkl.{q} = load i64, ptr %mkl.{q}.p"),
                format!("%mv.{q}.p = getelementptr i64, ptr %me.{q}, i64 2"),
            ]);
            pre.extend(bound(&format!("mkl.{q}"), "mklen"));
            pre.push(format!(
                "call void @pruv_check_utf8(ptr %mk.{q}, i64 %mkl.{q})"
            ));
            pre.push(format!("%ms.{q} = call ptr @pruv_{unit}_map_insert(ptr %map.{q}, ptr %mk.{q}, i64 %mkl.{q}, i64 0)"));
            match kind {
                "i64" => pre.extend([
                    format!("%mv.{q} = load i64, ptr %mv.{q}.p"),
                    format!("store i64 %mv.{q}, ptr %ms.{q}"),
                ]),
                "bool" => pre.extend([
                    format!("%mv.{q} = load i64, ptr %mv.{q}.p"),
                    format!("%mvb.{q} = icmp ne i64 %mv.{q}, 0"),
                    format!("store i1 %mvb.{q}, ptr %ms.{q}"),
                ]),
                _ => {
                    pre.extend([
                        format!("%mvd.{q} = load ptr, ptr %mv.{q}.p"),
                        format!("%mvl.{q}.p = getelementptr i64, ptr %me.{q}, i64 3"),
                        format!("%mvl.{q} = load i64, ptr %mvl.{q}.p"),
                    ]);
                    pre.extend(bound(&format!("mvl.{q}"), "mvlen"));
                    pre.extend([
                        format!("call void @pruv_check_utf8(ptr %mvd.{q}, i64 %mvl.{q})"),
                        format!(
                            "%mv1.{q} = insertvalue {{ ptr, i64, i64 }} undef, ptr %mvd.{q}, 0"
                        ),
                        format!(
                            "%mv2.{q} = insertvalue {{ ptr, i64, i64 }} %mv1.{q}, i64 %mvl.{q}, 1"
                        ),
                        format!("%mv3.{q} = insertvalue {{ ptr, i64, i64 }} %mv2.{q}, i64 0, 2"),
                        format!("store {{ ptr, i64, i64 }} %mv3.{q}, ptr %ms.{q}"),
                    ]);
                }
            }
            pre.extend([
                format!("br label %mlatch.{q}"),
                format!("mlatch.{q}:"),
                format!("%mnext.{q} = add i64 %mi.{q}, 1"),
                format!("br label %mscan.{q}"),
                format!("mdone.{q}:"),
            ]);
        } else if mixed
            && !field
            && (crate::llvmgen::mixed_vec_string(tt, f, p)
                || crate::llvmgen::host_descriptor(tt, &p.ty))
        {
            // The native descriptor goes directly to the body after the ordered record scan.
            ext.push(format!("ptr %a.{q}"));
            args.push(format!("ptr %a.{q}"));
        } else if !field && crate::llvmgen::host_nested_param(f, p) {
            // LG7-8 (R-6f-12b): the binding's row views; it checks the outer and row lengths (and, where the body's
            // cell reads are not checked at the read, every String length) before the call, so nothing is walked here
            ext.push(format!("ptr %a.{q}"));
            args.push(format!("ptr %a.{q}"));
        } else if !field && crate::llvmgen::host_vec_string(f, p) {
            // L-LG13: the outer descriptor of { ptr, i64, i64 } elements, then each element's descriptor and UTF-8
            descriptors.push(format!(
                "  call void @pruv_owned_check_v1(ptr %a.{q}, i64 24, i64 8)"
            ));
            ext.push(format!("ptr %a.{q}"));
            args.push(format!("ptr %a.{q}"));
            let e = format!("%field.{q}.0");
            pre.extend([
                format!("%d.{q} = load ptr, ptr %a.{q}"),
                format!("%np.{q} = getelementptr {{ ptr, i64, i64 }}, ptr %a.{q}, i32 0, i32 1"),
                format!("%n.{q} = load i64, ptr %np.{q}"),
                format!("br label %scan.start.{q}"),
                format!("scan.start.{q}:"),
                format!("br label %scan.{q}"),
                format!("scan.{q}:"),
                format!(
                    "%i.{q} = phi i64 [ 0, %scan.start.{q} ], [ %next.{q}, %{}.{q} ]",
                    if p.take { "item" } else { "vlen.ok" }
                ),
                format!("%end.{q} = icmp eq i64 %i.{q}, %n.{q}"),
                format!("br i1 %end.{q}, label %done.{q}, label %item.{q}"),
                format!("item.{q}:"),
                format!("{e} = getelementptr {{ ptr, i64, i64 }}, ptr %d.{q}, i64 %i.{q}"),
            ]);
            let (descriptor, contents) = record_field_checks(&e, "string");
            pre.extend(descriptor);
            pre.extend(contents);
            if !p.take {
                // LMAPAP-P1: the `__typed` entry (the Rust binding's `&[String]` views: type-valid UTF-8, len == cap,
                // non-null data) drops the element descriptor and UTF-8 calls above and keeps only this inline
                // length bound (here it repeats the descriptor check's bound, so the raw entry is unchanged)
                let msg = m.string("str length");
                m.uses_repr = true;
                pre.extend([
                    format!("{e}.big = icmp ugt i64 {e}.n, {}", 1u64 << 40),
                    format!("br i1 {e}.big, label %vlen.bad.{q}, label %vlen.ok.{q}"),
                    format!("vlen.bad.{q}:"),
                    format!("call void @pruv_panic_repr(i64 {e}.n, ptr {msg})"),
                    "unreachable".into(),
                    format!("vlen.ok.{q}:"),
                ]);
            }
            pre.extend([
                format!("%next.{q} = add i64 %i.{q}, 1"),
                format!("br label %scan.{q}"),
                format!("done.{q}:"),
            ]);
        } else if !field && crate::llvmgen::host_opt_vec_param(p) {
            let tag = format!("%a.{q}.tag");
            let ptr = format!("%a.{q}");
            ext.extend([format!("i64 {tag}"), format!("ptr {ptr}")]);
            let ty = st(&p.ty, false);
            let vec_ty = g_arg(&p.ty);
            let prefix = format!("optvec.{q}");
            let mut scan = RecordScan {
                tt,
                lines: Vec::new(),
                next: 0,
                prefix: &prefix,
                repr: m.string("descriptor pointer"),
            };
            m.uses_repr = true;
            m.record_checks = true;
            let valid = scan.op(format!("icmp ult i64 {tag}, 2"));
            scan.require(
                &valid,
                format!(
                    "call void @pruv_panic_repr(i64 {tag}, ptr {})",
                    m.string("option tag")
                ),
            );
            let slot = scan.op(format!("alloca {ty}"));
            scan.line(format!("store {ty} zeroinitializer, ptr {slot}"));
            let out = output_region(tt, f, target)?;
            scan.active(&tag, 1, |scan| {
                scan.aligned_pointer(&ptr, 8);
                // GAPFIX-14c4 (audit): the shape here; the bool bytes with the other contents (`optvec_contents`)
                for phase in [
                    RecordCheck::Tags,
                    RecordCheck::Descriptors,
                    RecordCheck::Elements,
                ] {
                    scan.walk(vec_ty, &ptr, phase, &mut |_, _, _| {});
                }
            });
            tags.extend(std::mem::take(&mut scan.lines));
            let content_prefix = format!("optvecc.{q}");
            let mut scan = RecordScan {
                tt,
                lines: Vec::new(),
                next: 0,
                prefix: &content_prefix,
                repr: m.string("descriptor pointer"),
            };
            scan.active(&tag, 1, |scan| {
                for phase in [RecordCheck::Bool, RecordCheck::Utf8] {
                    scan.walk(vec_ty, &ptr, phase, &mut |_, _, _| {});
                }
                let desc = lty(vec_ty);
                let payload = scan.op(format!("load {desc}, ptr {ptr}"));
                let some = scan.op(format!("insertvalue {ty} zeroinitializer, i1 true, 0"));
                let some = scan.op(format!("insertvalue {ty} {some}, {desc} {payload}, 1"));
                scan.line(format!("store {ty} {some}, ptr {slot}"));
            });
            optvec_contents.extend(scan.lines);
            if let Some((out, bytes)) = out {
                // GAPFIX-14c4 (audit 2): the output overlap after every parameter's contents (a later bad bool byte first)
                let ovl_prefix = format!("optveco.{q}");
                let mut scan = RecordScan {
                    tt,
                    lines: Vec::new(),
                    next: 0,
                    prefix: &ovl_prefix,
                    repr: m.string("descriptor pointer"),
                };
                m.overlap = true;
                let output = (out.into(), bytes.to_string(), 1);
                let failure = format!(
                    "call void @pruv_panic_requires(ptr {}, ptr {})",
                    m.string(&crate::emit_common::type_disp(&f.name)),
                    m.string("overlapping argument storage")
                );
                scan.active(&tag, 1, |scan| {
                    scan.lines.push(OVL_BEGIN.into());
                    scan.overlap(&(ptr.clone(), "24".into(), 1), &output, None, &failure);
                    scan.walk(vec_ty, &ptr, RecordCheck::Regions, &mut |s, _, r| {
                        s.overlap(&r, &output, None, &failure)
                    });
                    scan.lines.push(OVL_END.into());
                });
                optvec_overlap.extend(scan.lines);
            }
            args.push(format!("ptr {slot}"));
        } else if !field && crate::llvmgen::host_opt_string(f, p) {
            // LGOPTSTR-L1: (present flag, ptr, len) -> internal { i1, { ptr, i64, i64 } } (a read view: cap = len); an
            // absent value ignores ptr / len. The raw entry checks the Some bytes' UTF-8 (the `__typed` one drops it)
            ext.push(format!("i64 %a.{q}.t"));
            ext.push(format!("ptr %a.{q}.a"));
            ext.push(format!("i64 %a.{q}.n"));
            let msg = m.string("str length");
            m.uses_repr = true;
            let st = crate::llvmgen::st(&p.ty, false);
            opt_lens.extend([
                // select first: an absent value's len may be poison, so only the selected len reaches the branch
                format!("%c.{q}.t = icmp ne i64 %a.{q}.t, 0"),
                format!("%a.{q}.s = select i1 %c.{q}.t, ptr %a.{q}.a, ptr null"),
                format!("%a.{q}.l = select i1 %c.{q}.t, i64 %a.{q}.n, i64 0"),
                format!("%c.{q}.bad = icmp ugt i64 %a.{q}.l, {}", 1u64 << 40),
                format!("br i1 %c.{q}.bad, label %optlen.bad.{q}, label %optlen.ok.{q}"),
                format!("optlen.bad.{q}:"),
                format!("call void @pruv_panic_repr(i64 %a.{q}.l, ptr {msg})"),
                "unreachable".into(),
                format!("optlen.ok.{q}:"),
            ]);
            pre.extend([
                format!("call void @pruv_check_utf8(ptr %a.{q}.s, i64 %a.{q}.l)"),
                format!("%c.{q}.v1 = insertvalue {st} zeroinitializer, i1 %c.{q}.t, 0"),
                format!("%c.{q}.v2 = insertvalue {st} %c.{q}.v1, ptr %a.{q}.s, 1, 0"),
                format!("%c.{q}.v3 = insertvalue {st} %c.{q}.v2, i64 %a.{q}.l, 1, 1"),
            ]);
            if crate::borrowed::is_option_str_view(&p.ty) {
                args.push(format!("{st} %c.{q}.v3"));
            } else {
                pre.extend([
                    format!("%c.{q}.v = insertvalue {st} %c.{q}.v3, i64 %a.{q}.l, 1, 2"),
                    format!("%c.{q} = alloca {st}"),
                    format!("store {st} %c.{q}.v, ptr %c.{q}"),
                ]);
                args.push(format!("ptr %c.{q}"));
            }
        } else if !field && crate::llvmgen::host_opt_u16(f, p) {
            // L-LG10: (present flag, ptr, len) -> internal { i1, { ptr, i64 } }; an absent value ignores ptr / len
            ext.push(format!("i64 %a.{q}.t"));
            ext.push(format!("ptr %a.{q}.a"));
            ext.push(format!("i64 %a.{q}.n"));
            let msg = m.string("array length");
            m.uses_repr = true;
            let st = crate::llvmgen::st(&p.ty, false);
            opt_lens.extend([
                // select first (GAPFIX-14c4 audit 2): an absent value's len may be poison
                format!("%c.{q}.t = icmp ne i64 %a.{q}.t, 0"),
                format!("%c.{q}.p = select i1 %c.{q}.t, ptr %a.{q}.a, ptr null"),
                format!("%c.{q}.l = select i1 %c.{q}.t, i64 %a.{q}.n, i64 0"),
                format!("%c.{q}.bad = icmp ugt i64 %c.{q}.l, {}", 1u64 << 40),
                format!("br i1 %c.{q}.bad, label %optlen.bad.{q}, label %optlen.ok.{q}"),
                format!("optlen.bad.{q}:"),
                format!("call void @pruv_panic_repr(i64 %c.{q}.l, ptr {msg})"),
                "unreachable".into(),
                format!("optlen.ok.{q}:"),
            ]);
            pre.extend([
                format!("%c.{q}.v1 = insertvalue {st} zeroinitializer, i1 %c.{q}.t, 0"),
                format!("%c.{q}.v2 = insertvalue {st} %c.{q}.v1, ptr %c.{q}.p, 1, 0"),
                format!("%c.{q}.v = insertvalue {st} %c.{q}.v2, i64 %c.{q}.l, 1, 1"),
                format!("%c.{q} = alloca {st}"),
                format!("store {st} %c.{q}.v, ptr %c.{q}"),
            ]);
            args.push(format!("ptr %c.{q}"));
        } else if *field || crate::llvmgen::host_descriptor(tt, &p.ty) || take_bytes(p) {
            let record = crate::llvmgen::host_vec_struct(tt, &p.ty);
            let (size, align) = owned_layout(&p.ty, tt);
            if !field
                && crate::llvmgen::host_vec_enum(tt, &p.ty).is_some()
                && m.host_views.contains(&(f.name.clone(), p.name.clone()))
            {
                // GAPFIX-34 audit #1: a host-view `Vec<E>` is the hand buffer in Rust layout (a zero-size or 1-byte
                // enum is not 8-aligned): `__hostview` checks the descriptor bounds only, the raw entry the mirror layout
                descriptors.extend([
                    format!("  call void @pruv_owned_check_v1(ptr %a.{q}, i64 1, i64 1)"),
                    TYPED_BEGIN.into(),
                    format!(
                        "  call void @pruv_owned_check_v1(ptr %a.{q}, i64 {size}, i64 {align})"
                    ),
                    TYPED_END.into(),
                ]);
            } else {
                descriptors.push(format!(
                    "  call void @pruv_owned_check_v1(ptr %a.{q}, i64 {size}, i64 {align})"
                ));
            }
            if !field && take_bytes(p) {
                // LMAPAL-G3: the checked descriptor's data / len / cap become the body's owned (a, n, c) parameter
                ext.push(format!("ptr %a.{q}"));
                pre.extend([
                    format!("%v.{q} = load {{ ptr, i64, i64 }}, ptr %a.{q}"),
                    format!("%d.{q} = extractvalue {{ ptr, i64, i64 }} %v.{q}, 0"),
                    format!("%n.{q} = extractvalue {{ ptr, i64, i64 }} %v.{q}, 1"),
                    format!("%c.{q} = extractvalue {{ ptr, i64, i64 }} %v.{q}, 2"),
                ]);
                args.extend([
                    format!("ptr %d.{q}"),
                    format!("i64 %n.{q}"),
                    format!("i64 %c.{q}"),
                ]);
            } else if !field {
                ext.push(format!("ptr %a.{q}"));
                args.push(format!("ptr %a.{q}"));
            }
            if let Some(s) = record {
                if record_descriptors.is_empty()
                    && s.fields
                        .iter()
                        .any(|f| matches!(f.ty.as_str(), "bool" | "string" | "array_u8"))
                {
                    let t = lty(&s.name);
                    // inout regions an element's String/[u8] buffer must not overlap (the outer buffer is in the
                    // straight-line overlap list below); checked per element after that field's descriptor check
                    let mut inouts: Vec<_> = owned_regions
                        .iter()
                        .filter(|r| p.take || r.3)
                        .map(|(a, n, e, _)| (a.clone(), n.clone(), *e))
                        .collect();
                    // LMAPAL-G3: an element buffer must not alias a taken [u8] block either (its capacity bytes,
                    // loaded in the straight-line overlap block, which runs before these checks)
                    for o in f.params.iter().filter(|o| {
                        o.mode_pos.is_some()
                            || take_bytes(o) && o.name != p.name
                            || tuple_inputs && p.take && (is_array_name(&o.ty) || o.ty == "str")
                    }) {
                        let oq = mangle(&o.name);
                        if take_bytes(o) {
                            inouts.push((format!("%buf.{oq}"), format!("%cap.{oq}"), 1));
                        } else if crate::llvmgen::host_state(tt, o).is_some() {
                            inouts.extend(state_regions.iter().cloned());
                        } else if is_array_name(&o.ty) || o.ty == "str" {
                            let eb = if o.ty == "array_u8" || o.ty == "array_bool" || o.ty == "str"
                            {
                                1
                            } else if o.ty == "array_u16" {
                                2
                            } else {
                                8
                            };
                            inouts.push((format!("%a.{oq}.a"), format!("%a.{oq}.n"), eb));
                        } else if is_agg(&o.ty) && !crate::llvmgen::host_descriptor(tt, &o.ty) {
                            inouts.push((
                                format!("%a.{oq}"),
                                (words(tt, &o.ty)? * 8).to_string(),
                                1,
                            ));
                        }
                    }
                    let ov_msgs = if inouts.is_empty() {
                        None
                    } else {
                        let disp = m
                            .fn_disp
                            .get(&f.name)
                            .cloned()
                            .unwrap_or_else(|| f.name.clone());
                        let msg_fn = m.string(&disp);
                        let msg = m.string(
                            if tuple_inputs || multiple_takes || f.params.iter().any(take_bytes) {
                                "overlapping argument storage"
                            } else {
                                "inout argument overlaps another argument"
                            },
                        );
                        m.overlap = true;
                        Some((msg_fn, msg))
                    };
                    for pass in ["descriptors", "contents", "overlap"] {
                        let descriptors_only = pass == "descriptors";
                        if descriptors_only && !tuple_inputs {
                            continue;
                        }
                        let overlap_only = pass == "overlap";
                        if overlap_only
                            && (state_regions.is_empty() && tags.is_empty() || ov_msgs.is_none())
                        {
                            continue;
                        }
                        let mut scan = Vec::new();
                        let ov_msgs = ov_msgs.as_ref().filter(|_| {
                            state_regions.is_empty() && tags.is_empty() || overlap_only
                        });
                        let q = if descriptors_only || overlap_only {
                            format!("{pass}.{q}")
                        } else {
                            q.clone()
                        };
                        let arg = mangle(&p.name);
                        let latch = if ov_msgs.is_some() { "latch" } else { "item" };
                        scan.extend([
                            format!("%d.{q} = load ptr, ptr %a.{arg}"),
                            format!("%np.{q} = getelementptr {{ ptr, i64, i64 }}, ptr %a.{arg}, i32 0, i32 1"),
                            format!("%n.{q} = load i64, ptr %np.{q}"),
                            format!("br label %scan.start.{q}"), format!("scan.start.{q}:"),
                            format!("br label %scan.{q}"), format!("scan.{q}:"),
                            format!("%i.{q} = phi i64 [ 0, %scan.start.{q} ], [ %next.{q}, %{latch}.{q} ]"),
                            format!("%end.{q} = icmp eq i64 %i.{q}, %n.{q}"),
                            format!("br i1 %end.{q}, label %done.{q}, label %item.{q}"), format!("item.{q}:"),
                        ]);
                        for (i, field) in s.fields.iter().enumerate() {
                            if !matches!(field.ty.as_str(), "bool" | "string" | "array_u8") {
                                continue;
                            }
                            let ptr = format!("%field.{q}.{i}");
                            scan.push(format!(
                                "{ptr} = getelementptr {t}, ptr %d.{q}, i64 %i.{q}, i32 {i}"
                            ));
                            if !overlap_only {
                                let (descriptor, contents) = record_field_checks(&ptr, &field.ty);
                                if descriptors_only || !tuple_inputs {
                                    scan.extend(descriptor);
                                }
                                if !descriptors_only {
                                    scan.extend(contents);
                                }
                            }
                            if field.ty != "bool" {
                                if let Some((msg_fn, msg)) = &ov_msgs {
                                    if !overlap_only {
                                        scan.push(OVL_BEGIN.into());
                                    }
                                    scan.push(format!(
                                        "{ptr}.ov = load {{ ptr, i64, i64 }}, ptr {ptr}"
                                    ));
                                    scan.push(format!(
                                        "{ptr}.od = extractvalue {{ ptr, i64, i64 }} {ptr}.ov, 0"
                                    ));
                                    scan.push(format!(
                                        "{ptr}.oc = extractvalue {{ ptr, i64, i64 }} {ptr}.ov, 2"
                                    ));
                                    // Nested buffers of different owned components are compared once for the whole
                                    // entry (@pruv_nested_overlap_v1 below, GAPFIX-3C); the outer record blocks and all
                                    // inout regions are covered by the flat checks.
                                    for (k, (a, l, eb)) in inouts.iter().enumerate() {
                                        let lb = format!("ovf.{q}.{i}.{k}");
                                        scan.push(format!("%{lb} = call i1 @pruv_overlap(ptr {ptr}.od, i64 {ptr}.oc, i64 1, ptr {a}, i64 {l}, i64 {eb})"));
                                        scan.push(format!(
                                            "br i1 %{lb}, label %{lb}.bad, label %{lb}.ok"
                                        ));
                                        scan.push(format!("{lb}.bad:"));
                                        scan.push(format!("call void @pruv_panic_requires(ptr {msg_fn}, ptr {msg})"));
                                        scan.push("unreachable".into());
                                        scan.push(format!("{lb}.ok:"));
                                    }
                                    if !overlap_only {
                                        scan.push(OVL_END.into());
                                    }
                                }
                            }
                        }
                        if ov_msgs.is_some() {
                            // the overlap branches split the element block: the back edge comes from a latch block
                            scan.extend([format!("br label %latch.{q}"), format!("latch.{q}:")]);
                        }
                        scan.extend([
                            format!("%next.{q} = add i64 %i.{q}, 1"),
                            format!("br label %scan.{q}"),
                            format!("done.{q}:"),
                        ]);
                        if m.host_views.contains(&(f.name.clone(), p.name.clone())) {
                            // GAPFIX-23 audit: a host view's data is the hand buffer in host layout; the per-element
                            // mirror field walk stays in the raw entry only (`__typed`, renamed `__hostview`, drops it)
                            scan.insert(0, TYPED_BEGIN.into());
                            scan.push(TYPED_END.into());
                        }
                        if descriptors_only {
                            nested_descriptors.extend(scan);
                        } else if overlap_only {
                            nested_overlap.push(OVL_BEGIN.into());
                            nested_overlap.extend(scan);
                            nested_overlap.push(OVL_END.into());
                        } else {
                            pre.extend(scan);
                        }
                    }
                }
            } else if size == 1 && p.ty != "array_u8" {
                pre.push(format!("%v.{q} = load {{ ptr, i64, i64 }}, ptr %a.{q}"));
                pre.push(format!(
                    "%d.{q} = extractvalue {{ ptr, i64, i64 }} %v.{q}, 0"
                ));
                pre.push(format!(
                    "%n.{q} = extractvalue {{ ptr, i64, i64 }} %v.{q}, 1"
                ));
                let check = if p.ty == "string" {
                    "pruv_check_utf8"
                } else {
                    "pruv_check_bool"
                };
                pre.push(format!("call void @{check}(ptr %d.{q}, i64 %n.{q})"));
            }
        } else if is_array_name(&p.ty) || p.ty == "str" {
            ext.push(format!("ptr %a.{}.a", q));
            ext.push(format!("i64 %a.{}.n", q));
            args.push(format!("ptr %a.{}.a", q));
            args.push(format!("i64 %a.{}.n", q));
            if p.ty == "array_bool" {
                // G2 A5: at the raw entry, first check that every byte is 0/1
                pre.push(format!(
                    "call void @pruv_check_bool(ptr %a.{}.a, i64 %a.{}.n)",
                    q, q
                ));
            }
            if p.ty == "str" {
                // G2 B2: at the raw entry, first check that the byte sequence is valid UTF-8
                pre.push(format!(
                    "call void @pruv_check_utf8(ptr %a.{}.a, i64 %a.{}.n)",
                    q, q
                ));
            }
        } else if is_agg(&p.ty) {
            ext.push(format!("ptr %a.{}", q));
            let first = w.checks.len();
            let x = w.de(&p.ty, &format!("%a.{}", q), 0, None, false)?;
            let lt = lty(&p.ty);
            args.push(format!("{lt} {x}"));
            let byte = tt.byte_enums.contains(&p.ty);
            if byte || crate::llvmgen::typed_record(tt, &p.ty).is_some() {
                raw_checks.extend(first..w.checks.len());
                pre.push(TYPED_BEGIN.into());
                pre.append(&mut w.lines);
                pre.push(TYPED_END.into());
                typed_loads.push(if byte {
                    format!("  {x} = insertvalue {lt} zeroinitializer, i8 %a.{q}, 0")
                } else {
                    format!("  {x} = load {lt}, ptr %a.{q}")
                });
            } else {
                pre.append(&mut w.lines);
            }
        } else if p.ty == "f64" {
            let arg = format!("double %a.{q}");
            ext.push(arg.clone());
            args.push(arg);
        } else if let Some(width) = crate::intwidth::of(&p.ty) {
            let arg = format!("{} %a.{}", width.llvm(), q);
            let attr = integer_extension(target, &p.ty);
            ext.push(if attr.is_empty() {
                arg.clone()
            } else {
                format!("{} {} %a.{}", width.llvm(), attr, q)
            });
            args.push(arg);
        } else if p.ty == "bool" {
            ext.push(format!("i64 %a.{}", q));
            pre.push(format!("%c.{} = icmp ne i64 %a.{}, 0", q, q));
            args.push(format!("i1 %c.{}", q));
        } else {
            ext.push(format!("i64 %a.{}.t", q));
            ext.push(format!("i64 %a.{}.v", q));
            pre.push(format!("%c.{}.t = icmp ne i64 %a.{}.t, 0", q, q));
            pre.push(format!(
                "%c.{}.g1 = insertvalue {} undef, i1 %c.{}.t, 0",
                q, OPT, q
            ));
            pre.push(format!(
                "%c.{}.g = insertvalue {} %c.{}.g1, i64 %a.{}.v, 1",
                q, OPT, q, q
            ));
            args.push(format!("{} %c.{}.g", OPT, q));
        }
    }
    // GAPFIX-3C: one O(N log N) check of the nested String / [u8] buffers of every owned Vec<record> input of a tuple
    // entry (replaces a loop over every other element per element and field pair). A pair of components is compared
    // when at least one is taken; two read views may alias.
    if tuple_inputs && record_descriptors.is_empty() {
        let mut streams = Vec::new();
        let mut comps = 0;
        let mut any_take = false;
        for (other, _) in &inputs {
            let Some(record) = crate::llvmgen::host_vec_struct(tt, &other.ty) else {
                continue;
            };
            let nested: Vec<usize> = record
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| matches!(f.ty.as_str(), "string" | "array_u8"))
                .map(|(j, _)| j)
                .collect();
            if nested.is_empty() {
                continue;
            }
            any_take |= other.take;
            streams.push((
                mangle(&other.name),
                lty(&record.name),
                nested,
                other.take,
                comps,
            ));
            comps += 1;
        }
        if comps > 1 && any_take {
            let count: usize = streams.iter().map(|s| s.2.len()).sum();
            let disp = m
                .fn_disp
                .get(&f.name)
                .cloned()
                .unwrap_or_else(|| f.name.clone());
            let msg_fn = m.string(&disp);
            let msg = m.string("overlapping argument storage");
            m.nested_overlap = true;
            nested_overlap.extend([
                OVL_BEGIN.into(),
                format!("%nested.streams = alloca i64, i64 {}", count * 5),
            ]);
            let mut k = 0;
            for (arg, rt, nested, take, comp) in &streams {
                for j in nested {
                    let lb = format!("nested.s{k}");
                    nested_overlap.extend([
                        format!("%{lb}.base = load ptr, ptr %a.{arg}"),
                        format!("%{lb}.np = getelementptr i64, ptr %a.{arg}, i64 1"),
                        format!("%{lb}.n = load i64, ptr %{lb}.np"),
                        format!("%{lb}.f = getelementptr {rt}, ptr %{lb}.base, i64 0, i32 {j}"),
                        format!("%{lb}.sp = getelementptr {rt}, ptr null, i64 1"),
                        format!("%{lb}.stride = ptrtoint ptr %{lb}.sp to i64"),
                        format!(
                            "%{lb}.slot = getelementptr i64, ptr %nested.streams, i64 {}",
                            k * 5
                        ),
                        format!("store ptr %{lb}.f, ptr %{lb}.slot"),
                    ]);
                    for (w, v) in [
                        (1, format!("%{lb}.n")),
                        (2, format!("%{lb}.stride")),
                        (3, comp.to_string()),
                        (4, (*take as i32).to_string()),
                    ] {
                        nested_overlap.extend([
                            format!("%{lb}.w{w} = getelementptr i64, ptr %{lb}.slot, i64 {w}"),
                            format!("store i64 {v}, ptr %{lb}.w{w}"),
                        ]);
                    }
                    k += 1;
                }
            }
            nested_overlap.extend([
                format!("%nested.hit = call i32 @pruv_nested_overlap_v1(ptr %nested.streams, i64 {count})"),
                "%nested.bad = icmp ne i32 %nested.hit, 0".into(),
                "br i1 %nested.bad, label %nested.fail, label %nested.ok".into(),
                "nested.fail:".into(),
                format!("call void @pruv_panic_requires(ptr {msg_fn}, ptr {msg})"),
                "unreachable".into(),
                "nested.ok:".into(),
                OVL_END.into(),
            ]);
        }
    }
    let rt = f.ret.as_str();
    let entry = format!("@{}__pruv_{}", n, callee);
    let argl = args.join(", ");
    let mut body: Vec<String> = Vec::new();
    // Overlap check of an inout entry: the very first lines (before representation / enum checks, requires, body)
    if !mixed {
        // pointer-carrying arguments in declaration order: (ptr, len, elem bytes, is inout); the result storage is last
        let mut ptrs: Vec<(String, String, usize, bool)> = Vec::new();
        let mut taken = std::collections::HashSet::new();
        // LMAPAL-G3: a taken [u8] block is checked against every other region (the body frees or moves its capacity
        // bytes, so no read view may alias it)
        let mut owned_bytes = std::collections::HashSet::new();
        let any_bytes = f.params.iter().any(take_bytes);
        for p in &f.params {
            let q = mangle(&p.name);
            let io = p.mode_pos.is_some();
            if crate::llvmgen::host_state(tt, p).is_some() {
                ptrs.extend(
                    state_regions
                        .iter()
                        .cloned()
                        .map(|(a, l, e)| (a, l, e, true)),
                );
            } else if !take_bytes(p) && (is_array_name(&p.ty) || p.ty == "str") {
                let eb = if p.ty == "array_u8" || p.ty == "array_bool" || p.ty == "str" {
                    1
                } else if p.ty == "array_u16" {
                    2
                } else {
                    8
                };
                if multiple_takes && p.take {
                    taken.insert(ptrs.len());
                }
                ptrs.push((format!("%a.{}.a", q), format!("%a.{}.n", q), eb, io));
            } else if take_bytes(p)
                || crate::llvmgen::host_descriptor(tt, &p.ty)
                    && (crate::llvmgen::has_inout(f) || tuple_inputs || multiple_takes || any_bytes)
            {
                ptrs.push((format!("%a.{q}"), "24".into(), 1, false));
                if tuple_inputs {
                    continue;
                }
                let sz = owned_layout(&p.ty, tt).0;
                ovl_loads.push(format!("  %buf.{q} = load ptr, ptr %a.{q}"));
                ovl_loads.push(format!(
                    "  %cap.ptr.{q} = getelementptr {{ ptr, i64, i64 }}, ptr %a.{q}, i32 0, i32 2"
                ));
                ovl_loads.push(format!("  %cap.{q} = load i64, ptr %cap.ptr.{q}"));
                if multiple_takes && p.take {
                    taken.insert(ptrs.len());
                }
                if take_bytes(p) {
                    owned_bytes.insert(ptrs.len());
                }
                ptrs.push((format!("%buf.{q}"), format!("%cap.{q}"), sz, false));
            } else if crate::llvmgen::host_vec_string(f, p)
                || crate::llvmgen::host_nested_param(f, p)
            {
                // L-LG13: the outer descriptor itself (its element buffers are covered by the sole-owner rule)
                ptrs.push((format!("%a.{q}"), "24".into(), 1, false));
            } else if crate::borrowed::is_option_str_view(&p.ty) {
                ptrs.push((format!("%a.{q}.s"), format!("%a.{q}.l"), 1, false));
            } else if is_agg(&p.ty)
                && !crate::llvmgen::host_descriptor(tt, &p.ty)
                && !crate::llvmgen::host_opt_vec_param(p)
            {
                let size = match crate::llvmgen::host_enum(tt, &p.ty) {
                    Some(e) => enum_size(tt, e),
                    None if wide_option(&p.ty)
                        || crate::llvmgen::owning_record_option(tt, &p.ty)
                        || crate::llvmgen::host_record_param(tt, p).is_some() =>
                    {
                        field_layout(tt, &p.ty).0
                    }
                    None => words(tt, &p.ty)? * 8,
                };
                ptrs.push((format!("%a.{}", q), size.to_string(), 1, io));
            }
        }
        if crate::llvmgen::has_inout(f) || tuple_inputs || multiple_takes || any_bytes {
            for (q, size) in enum_regions.iter().filter(|_| !tuple_inputs) {
                ovl_loads.push(format!("  %buf.{q} = load ptr, ptr %a.{q}"));
                ovl_loads.push(format!(
                    "  %cp.{q} = getelementptr {{ ptr, i64, i64 }}, ptr %a.{q}, i32 0, i32 2"
                ));
                ovl_loads.push(format!("  %cap.{q} = load i64, ptr %cp.{q}"));
                ptrs.push((format!("%buf.{q}"), format!("%cap.{q}"), *size, false));
            }
            if let Some((out, bytes)) = output_region(tt, f, target)? {
                ptrs.push((out.into(), bytes.to_string(), 1, false));
            }
            if ptrs.len() == 1 {
                // a lone inout region has no partner, but @pruv_overlap also rejects a negative length / size overflow of
                // one side: check it against the empty sentinel region (an empty region never overlaps)
                ptrs.push(("null".to_string(), "0".to_string(), 1, false));
            }
            ptrs.extend(owned_regions);
            let mut pairs: Vec<(usize, usize)> = Vec::new();
            for i in 0..ptrs.len() {
                for j in (i + 1)..ptrs.len() {
                    if ptrs[i].3
                        || ptrs[j].3
                        || taken.contains(&i) && taken.contains(&j)
                        || owned_bytes.contains(&i)
                        || owned_bytes.contains(&j)
                    {
                        pairs.push((i, j));
                    }
                }
            }
            if !pairs.is_empty() {
                // strings interned in Python order: function identity first, then the message
                let disp = m
                    .fn_disp
                    .get(&f.name)
                    .cloned()
                    .unwrap_or_else(|| f.name.clone());
                let msg_fn = m.string(&disp);
                let msg = m.string(if tuple_inputs || multiple_takes || any_bytes {
                    "overlapping argument storage"
                } else {
                    "inout argument overlaps another argument"
                });
                m.overlap = true;
                body.push(format!("  {OVL_BEGIN}"));
                for (k, &(i, j)) in pairs.iter().enumerate() {
                    let (a, b) = (&ptrs[i], &ptrs[j]);
                    body.push(format!(
                        "  %ov.{} = call i1 @pruv_overlap(ptr {}, i64 {}, i64 {}, ptr {}, i64 {}, i64 {})",
                        k, a.0, a.1, a.2, b.0, b.1, b.2
                    ));
                }
                let mut flag = "%ov.0".to_string();
                for k in 1..pairs.len() {
                    let nf = format!("%ov.or.{}", k);
                    body.push(format!("  {} = or i1 {}, %ov.{}", nf, flag, k));
                    flag = nf;
                }
                body.push(format!("  br i1 {}, label %ovl.bad, label %ovl.ok", flag));
                body.push("ovl.bad:".to_string());
                body.push(format!(
                    "  call void @pruv_panic_requires(ptr {}, ptr {})",
                    msg_fn, msg
                ));
                body.push("  unreachable".to_string());
                body.push("ovl.ok:".to_string());
                body.push(format!("  {OVL_END}"));
            }
        }
    }
    // T0: compare each length once, before any buffer read. Reuse the
    // unsigned comparison bits on the error path to name the first bad
    // parameter. ORing lengths instead can flag valid (2^40, 1) pairs.
    // GAPFIX-14c4 (audit): the overlap check always runs after every length, shape and content check
    let overlap = std::mem::take(&mut body);
    let lps: Vec<&Param> = f
        .params
        .iter()
        .filter(|p| !take_bytes(p) && (is_array_name(&p.ty) || p.ty == "str"))
        .collect();
    for (i, p) in lps.iter().enumerate() {
        body.push(format!(
            "  %ln.p{i} = icmp ugt i64 %a.{}.n, {}",
            mangle(&p.name),
            1u64 << 40
        ));
    }
    if !lps.is_empty() {
        let mut any = "%ln.p0".to_string();
        for i in 1..lps.len() {
            body.push(format!("  %ln.or.{i} = or i1 {any}, %ln.p{i}"));
            any = format!("%ln.or.{i}");
        }
        body.push(format!("  br i1 {any}, label %len.bad.0, label %len.ok"));
        for (i, p) in lps.iter().enumerate() {
            let q = mangle(&p.name);
            let msg = m.string(if p.ty == "str" {
                "str length"
            } else {
                "array length"
            });
            m.uses_repr = true;
            body.push(format!("len.bad.{i}:"));
            if i + 1 < lps.len() {
                body.push(format!(
                    "  br i1 %ln.p{i}, label %len.fail.{i}, label %len.bad.{}",
                    i + 1
                ));
                body.push(format!("len.fail.{i}:"));
            }
            body.push(format!(
                "  call void @pruv_panic_repr(i64 %a.{q}.n, ptr {msg})"
            ));
            body.push("  unreachable".to_string());
        }
        body.push("len.ok:".to_string());
    }
    // GAPFIX14C3-B1: every array length (also an `Option<str>` / `Option<[u16]>` one) is checked before any tag,
    // descriptor or element content, so a bad later length is reported first, as in the f64 entries
    body.extend(opt_lens.iter().map(|x| format!("  {x}")));
    body.extend(
        record_descriptors
            .into_iter()
            .chain(tags)
            .chain(descriptors)
            .chain(region_loads)
            .chain(nested_descriptors.into_iter().map(|x| format!("  {x}"))),
    );
    // the descriptor buffer / capacity words after the descriptor checks: element loops in `pre` use them too
    body.extend(ovl_loads);
    body.extend(record_contents);
    body.extend(optvec_contents);
    body.extend(pre.iter().map(|x| format!("  {}", x)));
    for (k, (okv, wv, message)) in w.checks.iter().enumerate() {
        let raw_only = raw_checks.binary_search(&k).is_ok();
        if raw_only {
            body.push(TYPED_BEGIN.into());
        }
        // Reject invalid host words before requires and the body.
        let msg = m.string(message);
        m.uses_repr = true;
        body.push(format!(
            "  br i1 {}, label %enum.ok{}, label %enum.bad{}",
            okv, k, k
        ));
        body.push(format!("enum.bad{}:", k));
        body.push(format!(
            "  call void @pruv_panic_repr(i64 {}, ptr {})",
            wv, msg
        ));
        body.push("  unreachable".to_string());
        body.push(format!("enum.ok{}:", k));
        if raw_only {
            body.push(TYPED_END.into());
        }
    }
    body.extend(optvec_overlap);
    body.extend(nested_overlap.iter().map(|x| format!("  {x}")));
    body.extend(overlap);
    body.extend(record_overlap);
    body.extend(tuple_slots);
    let takes: Vec<_> = inputs
        .iter()
        .filter(|(p, field)| {
            p.take
                && (*field
                    || crate::llvmgen::host_descriptor(tt, &p.ty)
                    || take_bytes(p)
                    || crate::llvmgen::host_vec_string(f, p)
                    || crate::llvmgen::mixed_vec_string(tt, f, p))
        })
        .map(|(p, _)| p)
        .collect();
    if !takes.is_empty() {
        body.push("  %handoff.prev = load ptr, ptr @pruv_handoffs".into());
        for p in &takes {
            let q = mangle(&p.name);
            if crate::llvmgen::host_vec_string(f, p) || crate::llvmgen::mixed_vec_string(tt, f, p) {
                body.push(format!("  %handoff.slot.{q} = alloca %pruv.record"));
                body.push(format!("  call void @pruv_record_begin(ptr %handoff.slot.{q}, ptr %a.{q}, i64 24, ptr @pruv_vdrop__string)"));
                m.vec_elems.insert(("string".to_string(), false));
                continue;
            }
            let size = owned_layout(&p.ty, tt).0;
            if let Some(elem) = crate::llvmgen::host_vec_struct(tt, &p.ty)
                .map(|s| &s.name)
                .or_else(|| crate::llvmgen::host_vec_enum(tt, &p.ty).map(|e| &e.name))
            {
                body.push(format!("  %handoff.slot.{q} = alloca %pruv.record"));
                body.push(format!("  call void @pruv_record_begin(ptr %handoff.slot.{q}, ptr %a.{q}, i64 {size}, ptr @pruv_vdrop__{elem})"));
                m.vec_elems.insert((elem.clone(), false));
                continue;
            }
            body.push(format!("  %handoff.slot.{q} = alloca %pruv.handoff"));
            body.push(format!(
                "  call void @pruv_handoff_begin(ptr %handoff.slot.{q}, ptr %a.{q}, i64 {size})"
            ));
        }
    }
    // A direct typed result shares every preceding check with the raw entry.
    if direct.is_some() || large {
        body.push(TYPED_BEGIN.into());
    }
    let scalar_ret;
    let ret: &str;
    if crate::borrowed::record_result(f).is_some() {
        body.push(format!("  %r = call ptr {entry}({argl})"));
        body.push("  ret ptr %r".into());
        ret = "ptr";
    } else if let Some(kind) = crate::llvmgen::host_map_ret(f) {
        // LG-MAP-L3 (LG16-L2): the table's live entries are packed into one Pruv buffer (n entries of [key ptr, len,
        // cap, value word(s)]) that the host adopts with the key / value buffers; the table itself is freed here
        let (ew, pw) = if kind == "string" { (7, 6) } else { (5, 4) };
        if kind == "string" {
            m.text_maps.insert("strs");
        } else {
            m.str_map = true;
        }
        ext.push("ptr %out".into());
        body.push(format!("  %r = call ptr {entry}({argl})"));
        body.extend([
            "  %rn = load i64, ptr %r".to_string(),
            "  %rc.p = getelementptr { i64, i64, ptr }, ptr %r, i32 0, i32 1".into(),
            "  %rc = load i64, ptr %rc.p".into(),
            "  %rt.p = getelementptr { i64, i64, ptr }, ptr %r, i32 0, i32 2".into(),
            "  %rt = load ptr, ptr %rt.p".into(),
            "  %rz = icmp eq i64 %rn, 0".into(),
            "  br i1 %rz, label %rempty, label %rfill".into(),
            "rempty:".into(),
            "  store { ptr, i64, i64 } zeroinitializer, ptr %out".into(),
            "  br label %rfree".into(),
            "rfill:".into(),
            format!(
                "  %rb = call ptr @pruv_raw_alloc_v3(i64 %rn, i64 {}, i64 8)",
                pw * 8
            ),
            "  br label %rscan".into(),
            "rscan:".into(),
            "  %ri = phi i64 [ 0, %rfill ], [ %rnext, %rlatch ]".into(),
            "  %rj = phi i64 [ 0, %rfill ], [ %rj2, %rlatch ]".into(),
            "  %rend = icmp eq i64 %ri, %rc".into(),
            "  br i1 %rend, label %rdone, label %rlook".into(),
            "rlook:".into(),
            format!("  %ro = mul i64 %ri, {ew}"),
            "  %rnode = getelementptr i64, ptr %rt, i64 %ro".into(),
            "  %rtag = load i64, ptr %rnode".into(),
            "  %rvac = icmp eq i64 %rtag, 0".into(),
            "  br i1 %rvac, label %rlatch, label %rmove".into(),
            "rmove:".into(),
            format!("  %rdo = mul i64 %rj, {pw}"),
            "  %rd = getelementptr i64, ptr %rb, i64 %rdo".into(),
            "  %rk.p = getelementptr i64, ptr %rnode, i64 1".into(),
            "  %rk = load { ptr, i64, i64 }, ptr %rk.p".into(),
            "  store { ptr, i64, i64 } %rk, ptr %rd".into(),
            "  %rv.p = getelementptr i64, ptr %rnode, i64 4".into(),
            "  %rdv = getelementptr i64, ptr %rd, i64 3".into(),
        ]);
        body.extend(match kind {
            "i64" => vec![
                "  %rv = load i64, ptr %rv.p".to_string(),
                "  store i64 %rv, ptr %rdv".into(),
            ],
            "bool" => vec![
                "  %rv1 = load i1, ptr %rv.p".to_string(),
                "  %rv = zext i1 %rv1 to i64".into(),
                "  store i64 %rv, ptr %rdv".into(),
            ],
            _ => vec![
                "  %rv = load { ptr, i64, i64 }, ptr %rv.p".to_string(),
                "  store { ptr, i64, i64 } %rv, ptr %rdv".into(),
            ],
        });
        body.extend([
            "  %rj1 = add i64 %rj, 1".to_string(),
            "  br label %rlatch".into(),
            "rlatch:".into(),
            "  %rj2 = phi i64 [ %rj, %rlook ], [ %rj1, %rmove ]".into(),
            "  %rnext = add i64 %ri, 1".into(),
            "  br label %rscan".into(),
            "rdone:".into(),
            "  %rd0 = insertvalue { ptr, i64, i64 } undef, ptr %rb, 0".into(),
            "  %rd1 = insertvalue { ptr, i64, i64 } %rd0, i64 %rn, 1".into(),
            "  %rd2 = insertvalue { ptr, i64, i64 } %rd1, i64 %rn, 2".into(),
            "  store { ptr, i64, i64 } %rd2, ptr %out".into(),
            "  br label %rfree".into(),
            "rfree:".into(),
            format!("  %rw = mul i64 %rc, {ew}"),
            "  call void @pruv_free(ptr %rt, i64 %rw)".into(),
            "  call void @pruv_free(ptr %r, i64 3)".into(),
            "  ret void".into(),
        ]);
        ret = "void";
    } else if let Some(record) = crate::llvmgen::enum_error_record(tt, rt) {
        ext.push("ptr %out".into());
        let ty = crate::llvmgen::st(rt, false);
        let success = lty(&record.name);
        let error_offset = 8 + record_layout(tt, record).0;
        if crate::llvmgen::is_ext_t(tt, rt) {
            args.insert(0, "ptr %result.buf".into());
            body.push(format!("  %result.buf = alloca {ty}"));
            body.push(format!("  call void {entry}({})", args.join(", ")));
            body.push(format!("  %rs.v = load {ty}, ptr %result.buf"));
        } else {
            body.push(format!("  %rs.v = call {ty} {entry}({argl})"));
        }
        body.extend([
            format!("  %rs.ok = extractvalue {ty} %rs.v, 0"),
            "  %rs.tag = zext i1 %rs.ok to i64".into(),
            "  store i64 %rs.tag, ptr %out".into(),
            "  br i1 %rs.ok, label %result.ok, label %result.err".into(),
            "result.ok:".into(),
            format!("  %rs.payload = extractvalue {ty} %rs.v, 1"),
            "  %rs.payload.ptr = getelementptr i8, ptr %out, i64 8".into(),
            format!("  store {success} %rs.payload, ptr %rs.payload.ptr"),
            "  ret void".into(),
            "result.err:".into(),
            format!("  %rs.error.tag = extractvalue {ty} %rs.v, 2, 0"),
            format!("  %rs.error.ptr = getelementptr i8, ptr %out, i64 {error_offset}"),
            "  store i64 %rs.error.tag, ptr %rs.error.ptr".into(),
            "  ret void".into(),
        ]);
        ret = "void";
    } else if wide_option(rt)
        || crate::llvmgen::entry_record_result(tt, f).is_some()
        || crate::llvmgen::host_enum(tt, rt).is_some()
        || crate::llvmgen::native_option_result(tt, rt)
    {
        ext.push("ptr %out".into());
        let ty = lty(rt);
        if crate::llvmgen::is_ext_t(tt, rt) {
            body.push(format!("  %result.buf = alloca {ty}"));
            args.insert(0, "ptr %result.buf".into());
            body.push(format!("  call void {entry}({})", args.join(", ")));
            body.push(format!("  %result.value = load {ty}, ptr %result.buf"));
        } else {
            body.push(format!("  %result.value = call {ty} {entry}({argl})"));
        }
        body.push(format!("  store {ty} %result.value, ptr %out"));
        body.push("  ret void".into());
        ret = "void";
    } else if crate::llvmgen::host_string_sum(tt, rt).is_some() {
        // L-LG11: C layout `{ int64_t tag; [int64_t some;] pruv_owned_v1 value; [int64_t err;] }`; an inactive
        // descriptor / error word is written as zero, so the host never sees bytes of an inactive slot
        ext.push("ptr %out".into());
        let ty = crate::llvmgen::st(rt, false);
        let d = "{ ptr, i64, i64 }";
        body.push(format!("  %result.buf = alloca {ty}"));
        args.insert(0, "ptr %result.buf".into());
        body.push(format!("  call void {entry}({})", args.join(", ")));
        body.push(format!("  %rs.v = load {ty}, ptr %result.buf"));
        body.push(format!("  %rs.t = extractvalue {ty} %rs.v, 0"));
        body.push("  %rs.tz = zext i1 %rs.t to i64".into());
        body.push("  store i64 %rs.tz, ptr %out".into());
        let nested = crate::llvmgen::host_string_sum_nested(rt);
        let (live, path, off) = if nested {
            body.push(format!("  %rs.s = extractvalue {ty} %rs.v, 1, 0"));
            body.push("  %rs.live = and i1 %rs.t, %rs.s".into());
            body.push("  %rs.sz = zext i1 %rs.live to i64".into());
            body.push("  %rs.so = getelementptr inbounds i8, ptr %out, i64 8".into());
            body.push("  store i64 %rs.sz, ptr %rs.so".into());
            ("%rs.live", "1, 1", 16)
        } else {
            ("%rs.t", "1", 8)
        };
        body.push(format!("  %rs.d = extractvalue {ty} %rs.v, {path}"));
        body.push(format!(
            "  %rs.dz = select i1 {live}, {d} %rs.d, {d} zeroinitializer"
        ));
        body.push(format!(
            "  %rs.do = getelementptr inbounds i8, ptr %out, i64 {off}"
        ));
        body.push(format!("  store {d} %rs.dz, ptr %rs.do"));
        if rt.starts_with("result<") {
            // GAPFIX-14c D: the error word is the i64 error, 0 for a unit struct, the variant index of a fieldless enum
            match crate::llvmgen::sum_error_word(tt, crate::llvmgen::g_error(rt)) {
                Some(crate::llvmgen::ErrWord::Unit) => body.push("  %rs.e = add i64 0, 0".into()),
                Some(crate::llvmgen::ErrWord::Tag) => {
                    body.push(format!("  %rs.e = extractvalue {ty} %rs.v, 2, 0"))
                }
                _ => body.push(format!("  %rs.e = extractvalue {ty} %rs.v, 2")),
            }
            body.push("  %rs.ez = select i1 %rs.t, i64 0, i64 %rs.e".into());
            body.push(format!(
                "  %rs.eo = getelementptr inbounds i8, ptr %out, i64 {}",
                off + 24
            ));
            body.push("  store i64 %rs.ez, ptr %rs.eo".into());
        }
        body.push("  ret void".into());
        ret = "void";
    } else if crate::llvmgen::host_descriptor(tt, rt) || crate::llvmgen::host_vec_string_ret(f) {
        // LG-27: a Vec<String> result is the outer descriptor; its element descriptors move to the host with it
        ext.push("ptr %out".into());
        body.push("  %result.buf = alloca { ptr, i64, i64 }".into());
        args.insert(0, "ptr %result.buf".into());
        body.push(format!("  call void {entry}({})", args.join(", ")));
        body.push("  %result.value = load { ptr, i64, i64 }, ptr %result.buf".into());
        body.push("  store { ptr, i64, i64 } %result.value, ptr %out".into());
        body.push("  ret void".into());
        ret = "void";
    } else if crate::borrowed::option_view_result(rt) {
        // Keep the pointer typed and the tag independent of a possibly null empty view.
        ext.push("ptr %out".into());
        let ty = lty(rt);
        body.push(format!("  %r = call {ty} {entry}({argl})"));
        body.push(format!("  %present = extractvalue {ty} %r, 0"));
        body.push(format!("  %payload = extractvalue {ty} %r, 1"));
        body.push("  %tag64 = zext i1 %present to i64".into());
        body.push("  store i64 %tag64, ptr %out".into());
        body.push("  %slot = getelementptr inbounds i64, ptr %out, i64 1".into());
        body.push(
            "  %view = select i1 %present, { ptr, i64 } %payload, { ptr, i64 } zeroinitializer"
                .into(),
        );
        body.push("  store { ptr, i64 } %view, ptr %slot".into());
        body.push("  ret void".into());
        ret = "void";
    } else if crate::llvmgen::view_ret(f) {
        // GAPFIX-2: a borrowed view result (R-6f-7) or a static text result (R-6g9-19) is `{ ptr, len }` into the
        // caller's `from` arguments or read-only data: nothing is shrunk, copied or freed, and the host never frees it
        ext.push("ptr %out".to_string());
        body.push(format!(
            "  %r = call {} {}({})",
            crate::llvmgen::VIEW,
            entry,
            argl
        ));
        body.push(format!(
            "  %x0 = extractvalue {} %r, 0",
            crate::llvmgen::VIEW
        ));
        body.push(format!(
            "  %x1 = extractvalue {} %r, 1",
            crate::llvmgen::VIEW
        ));
        body.push(
            "  %o0 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 0".to_string(),
        );
        body.push(
            "  %o1 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 1".to_string(),
        );
        body.push("  store ptr %x0, ptr %o0".to_string());
        body.push("  store i64 %x1, ptr %o1".to_string());
        body.push("  ret void".to_string());
        ret = "void";
    } else if is_array_name(rt) || rt == "str" {
        ext.push("ptr %out".to_string());
        body.push(format!("  %r = call {} {}({})", lty(rt), entry, argl));
        body.push(format!("  %x0r = extractvalue {} %r, 0", lty(rt)));
        body.push(format!("  %x1 = extractvalue {} %r, 1", lty(rt)));
        body.push(format!("  %x2 = extractvalue {} %r, 2", lty(rt)));
        // P3: the host frees with the exact length, so the buffer is normalized to cap == len first (only a moved
        // truncate has cap != len; the cap is a runtime value here, so pruv_shrink_v2 runs only when cap != len)
        let sz = if rt == "array_u8" || rt == "array_bool" || rt == "str" {
            1
        } else if rt == "array_u16" {
            2
        } else {
            crate::storage::elem_size(m.storage.layout_of(f))
        };
        m.shrink = true;
        body.push(
            "  %o0 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 0".to_string(),
        );
        body.push(
            "  %o1 = getelementptr inbounds { ptr, i64 }, ptr %out, i32 0, i32 1".to_string(),
        );
        body.push("  store i64 %x1, ptr %o1".to_string());
        body.push("  %x3 = icmp eq i64 %x2, %x1".to_string());
        body.push("  br i1 %x3, label %shr.same, label %shr.do".to_string());
        body.push("shr.do:".to_string());
        body.push(format!(
            "  %x0 = call ptr @pruv_shrink_v2(ptr %x0r, i64 %x2, i64 %x1, i64 {}, i64 {})",
            sz, sz
        ));
        body.push("  store ptr %x0, ptr %o0".to_string());
        body.push("  ret void".to_string());
        body.push("shr.same:".to_string());
        body.push("  store ptr %x0r, ptr %o0".to_string());
        body.push("  ret void".to_string());
        ret = "void";
    } else if (rt == "option" || rt == "result") && target == AbiTarget::WinX64 {
        // Windows x64: a 16-byte aggregate is returned through a hidden sret pointer (first parameter)
        ext.insert(0, "ptr sret({ i64, i64 }) align 8 %sret".to_string());
        body.push(format!("  %r = call {} {}({})", lty(rt), entry, argl));
        body.push(format!("  %x0 = extractvalue {} %r, 0", lty(rt)));
        body.push(format!("  %x1 = extractvalue {} %r, 1", lty(rt)));
        body.push("  %x0z = zext i1 %x0 to i64".to_string());
        body.push(
            "  %sl0 = getelementptr inbounds { i64, i64 }, ptr %sret, i32 0, i32 0".to_string(),
        );
        body.push(
            "  %sl1 = getelementptr inbounds { i64, i64 }, ptr %sret, i32 0, i32 1".to_string(),
        );
        body.push("  store i64 %x0z, ptr %sl0, align 8".to_string());
        body.push("  store i64 %x1, ptr %sl1, align 8".to_string());
        body.push("  ret void".to_string());
        ret = "void";
    } else if rt == "option" || rt == "result" {
        // Returns a { i64, i64 } value (two registers on macOS arm64 / SysV x86-64)
        body.push(format!("  %r = call {} {}({})", lty(rt), entry, argl));
        body.push(format!("  %x0 = extractvalue {} %r, 0", lty(rt)));
        body.push(format!("  %x1 = extractvalue {} %r, 1", lty(rt)));
        body.push("  %x0z = zext i1 %x0 to i64".to_string());
        body.push("  %t0 = insertvalue { i64, i64 } undef, i64 %x0z, 0".to_string());
        body.push("  %t1 = insertvalue { i64, i64 } %t0, i64 %x1, 1".to_string());
        body.push("  ret { i64, i64 } %t1".to_string());
        ret = "{ i64, i64 }";
    } else if is_agg(rt) {
        ext.push("ptr %out".to_string());
        if crate::llvmgen::is_ext_t(tt, rt) {
            body.push(format!("  %result.buf = alloca {}", lty(rt)));
            args.insert(0, "ptr %result.buf".into());
            body.push(format!("  call void {entry}({})", args.join(", ")));
            body.push(format!("  %r = load {}, ptr %result.buf", lty(rt)));
        } else {
            body.push(format!("  %r = call {} {}({})", lty(rt), entry, argl));
        }
        if byte_result {
            body.push(TYPED_BEGIN.into());
        }
        w.ser(rt, "%r", "%out", 0, None)?;
        for x in &w.lines {
            body.push(format!("  {}", x));
        }
        if byte_result {
            body.push(TYPED_END.into());
        }
        body.push("  ret void".to_string());
        ret = "void";
    } else if rt == "unit" {
        body.push(format!("  call void {}({})", entry, argl));
        body.push("  ret void".to_string());
        ret = "void";
    } else if rt == "bool" {
        body.push(format!("  %r = call i1 {}({})", entry, argl));
        body.push("  %rz = zext i1 %r to i64".to_string());
        body.push("  ret i64 %rz".to_string());
        ret = "i64";
    } else {
        let t = lty(rt);
        body.push(format!("  %r = call {} {}({})", t, entry, argl));
        body.push(format!("  ret {} %r", t));
        scalar_ret = format!("{} {}", integer_extension(target, rt), t);
        ret = scalar_ret.trim_start();
    }
    if !takes.is_empty() {
        for line in &mut body {
            if line.starts_with("  ret ") {
                line.insert_str(0, "  store ptr %handoff.prev, ptr @pruv_handoffs\n");
            }
        }
    }
    // LG-MAP-L3: free each borrowed view table (header and slots only; its keys and values are the host's)
    let views: Vec<(String, usize)> = f
        .params
        .iter()
        .filter_map(|p| {
            map_kind(p).map(|kind| (mangle(&p.name), if kind == "string" { 7 } else { 5 }))
        })
        .collect();
    if !views.is_empty() {
        let mut k = 0;
        for line in &mut body {
            if line
                .lines()
                .next_back()
                .is_some_and(|s| s.starts_with("  ret "))
            {
                let mut drop = String::new();
                for (q, words) in &views {
                    drop.push_str(&format!(concat!(
                        "  %mc.{q}.{k}.p = getelementptr {{ i64, i64, ptr }}, ptr %map.{q}, i32 0, i32 1\n",
                        "  %mc.{q}.{k} = load i64, ptr %mc.{q}.{k}.p\n",
                        "  %mt.{q}.{k}.p = getelementptr {{ i64, i64, ptr }}, ptr %map.{q}, i32 0, i32 2\n",
                        "  %mt.{q}.{k} = load ptr, ptr %mt.{q}.{k}.p\n",
                        "  %mw.{q}.{k} = mul i64 %mc.{q}.{k}, {words}\n",
                        "  call void @pruv_free(ptr %mt.{q}.{k}, i64 %mw.{q}.{k})\n",
                        "  call void @pruv_free(ptr %map.{q}, i64 3)\n"), q = q, k = k, words = words));
                }
                line.insert_str(0, &drop);
                k += 1;
            }
        }
    }
    if direct.is_some() || large {
        body.push(TYPED_END.into());
    }
    // RGN: `__typed` takes the body without the overlap blocks (OVL_BEGIN), the raw entry keeps them without the markers
    let mut depth = 0usize;
    let mut typed_body: Vec<String> = Vec::with_capacity(body.len());
    for x in &body {
        match x.trim() {
            OVL_BEGIN | TYPED_BEGIN => depth += 1,
            OVL_END | TYPED_END => depth -= 1,
            _ if depth == 0 => {
                // PERFDEBT-2: a dropped block that ended in a label can leave two labels in a row
                if let Some(next) =
                    ir_label(x).filter(|_| typed_body.last().is_some_and(|l| ir_label(l).is_some()))
                {
                    typed_body.push(format!("  br label %{next}"));
                }
                typed_body.push(x.clone());
            }
            _ => {}
        }
    }
    debug_assert_eq!(depth, 0, "unbalanced overlap markers in {}", f.name);
    body.retain(|x| !matches!(x.trim(), OVL_BEGIN | OVL_END | TYPED_BEGIN | TYPED_END));
    // Only arguments passed by caller slot need storage. Tuple decoding already
    // builds a local slot, and taken byte arrays pass their data, length and capacity.
    let typed_call = format!("{entry}({})", args.join(", "));
    let mut copies = Vec::new();
    for p in f.params.iter().filter(|p| p.take) {
        let q = mangle(&p.name);
        let caller = format!("ptr %a.{q}");
        if let Some(arg) = args.iter_mut().find(|arg| **arg == caller) {
            let ty = lty(&p.ty);
            copies.push(format!("  %take.slot.{q} = alloca {ty}"));
            copies.push(format!("  %take.value.{q} = load {ty}, {caller}"));
            copies.push(format!("  store {ty} %take.value.{q}, ptr %take.slot.{q}"));
            *arg = format!("ptr %take.slot.{q}");
        }
    }
    if !copies.is_empty() {
        let i = body
            .iter()
            .position(|line| line.ends_with(&typed_call))
            .expect("ABI body call");
        body[i] = body[i].replace(&typed_call, &format!("{entry}({})", args.join(", ")));
        body.splice(i..i, copies);
    }
    let mut out = format!(
        "define {} @pruv_abi_{}({}) {{\nentry:\n{}\n}}\n",
        ret,
        n,
        ext.join(", "),
        body.join("\n")
    );
    // G2 A5: the typed Rust binding passes a type-valid &[bool] through this entry, which has no byte check
    // G2 B2: the same for &str (the valid-UTF-8 check line is omitted)
    // LMAPAP-P1: the same for a read Vec<String> (`&[String]` views the binding builds): the per-element
    // descriptor and UTF-8 calls go, the inline length bound stays
    // GAPFIX-14c F1 (GAPFIX-1b): a taken Vec<String> too: pruv__strings_take built every element descriptor from a
    // Rust String (UTF-8 by type, empty ones normalised to null data, cap > 2^40 goes through the checked copy path,
    // the Rust allocator marker), so the per-element check proves nothing new; the outer descriptor check stays
    let typed_vs: Vec<String> = f
        .params
        .iter()
        .filter(|p| crate::llvmgen::host_vec_string(f, p))
        .map(|p| {
            format!(
                "  call void @pruv_owned_check_v1(ptr %field.{}.0, i64 1, i64 1)",
                mangle(&p.name)
            )
        })
        .chain(
            f.params
                .iter()
                .filter(|p| !mixed && typed_owned_scalar(p))
                .flat_map(|p| {
                    // LG-LLVM-DEBT-2: the binding passes `&PruvOwned<bool|i64>.as_raw()`, whose fields are private and kept by
                    // the safe API (pruv_owned_alloc_v1 bounds cap <= 2^40 and checks the byte size; push keeps len <= cap;
                    // data is null exactly when cap is 0; the only foreign way in, unsafe from_raw, runs pruv_owned_check_v1
                    // and requires valid T values), so the descriptor check and the per-byte 0/1 scan add nothing.
                    // PERFDEBT-4 C2: the same holds for a taken `PruvOwned<T>` (`&mut into_raw()` of the moved value).
                    let q = mangle(&p.name);
                    let (size, align) = owned_layout(&p.ty, tt);
                    [
                        format!(
                            "  call void @pruv_owned_check_v1(ptr %a.{q}, i64 {size}, i64 {align})"
                        ),
                        format!("  call void @pruv_check_bool(ptr %d.{q}, i64 %n.{q})"),
                    ]
                }),
        )
        .chain(
            f.params
                .iter()
                .filter(|p| !p.take && crate::llvmgen::host_vec_struct(tt, &p.ty).is_some())
                .map(|p| {
                    // with_capacity/from_slice allocate checked storage, push preserves its bounds,
                    // from_raw checks the descriptor, and the growth clamp bounds from_pruv results.
                    let q = mangle(&p.name);
                    let (size, align) = owned_layout(&p.ty, tt);
                    format!("  call void @pruv_owned_check_v1(ptr %a.{q}, i64 {size}, i64 {align})")
                }),
        )
        .chain(
            f.params
                .iter()
                .filter_map(|p| crate::llvmgen::host_vec_struct(tt, &p.ty).map(|s| (p, s)))
                .flat_map(|(p, s)| {
                    // GAPFIX-5c: the flat R-6p-14 element scan (a Vec<record> param outside the R-6p-21 record scan). The binding
                    // built every element through PruvOwned::push with PruvText in String fields. Nested descriptors come
                    // from the private-field PruvOwned API (pruv_owned_alloc_v1 bounds cap <= 2^40) and bools are Rust bools, so
                    // the typed entry drops the per-element checks; the per-element overlap calls (inout regions) stay.
                    let q = mangle(&p.name);
                    s.fields.iter().enumerate().flat_map(move |(i, field)| {
                        let ptrs = [
                            format!("%field.{q}.{i}"),
                            format!("%field.descriptors.{q}.{i}"),
                        ];
                        let ty = field.ty.clone();
                        ptrs.into_iter().flat_map(move |ptr| match ty.as_str() {
                            "bool" => {
                                vec![format!("  call void @pruv_check_bool(ptr {ptr}, i64 1)")]
                            }
                            "string" | "array_u8" => vec![format!(
                                "  call void @pruv_owned_check_v1(ptr {ptr}, i64 1, i64 1)"
                            )],
                            _ => vec![],
                        })
                    })
                }),
        )
        .collect();
    // LMAPAU-P1: the binding hands the host `&[String]` buffer itself (Rust's { cap, ptr, len } String read from
    // 8 bytes in), so an element's third word is the next String's cap or, for the last one, past the buffer: the
    // typed scan reads only the length word (one scalar load), never the whole element
    // LG-LLVM-7: the outer descriptor is the binding's own (non-null data exactly when n > 0, 8-aligned, len == cap
    // == n), so the out-of-line runtime check becomes the one bound it can still miss, inline: cap <= 2^40
    let cap_msg = if !f
        .params
        .iter()
        .any(|p| !p.take && crate::llvmgen::host_vec_string(f, p) || map_kind(p).is_some())
    {
        String::new()
    } else {
        m.uses_repr = true;
        m.string("cap of owned buffer")
    };
    let typed_ld: Vec<(String, Option<String>)> = f.params.iter().filter(|p| !p.take && crate::llvmgen::host_vec_string(f, p)).flat_map(|p| {
        let q = mangle(&p.name);
        let e = format!("%field.{q}.0");
        let outer = (format!("  call void @pruv_owned_check_v1(ptr %a.{q}, i64 24, i64 8)"), Some([
            format!("  %c0.{q}.p = getelementptr {{ ptr, i64, i64 }}, ptr %a.{q}, i32 0, i32 2"),
            format!("  %c0.{q} = load i64, ptr %c0.{q}.p"),
            format!("  %c0.{q}.big = icmp ugt i64 %c0.{q}, {}", 1u64 << 40),
            format!("  br i1 %c0.{q}.big, label %cap.bad.{q}, label %cap.ok.{q}"),
            format!("  cap.bad.{q}:"),
            format!("  call void @pruv_panic_repr(i64 %c0.{q}, ptr {cap_msg})"),
            "  unreachable".into(),
            format!("  cap.ok.{q}:"),
        ].join("\n")));
        [outer,(format!("  {e}.v = load {{ ptr, i64, i64 }}, ptr {e}"), Some(format!("  {e}.np = getelementptr inbounds {{ ptr, i64, i64 }}, ptr {e}, i32 0, i32 1"))),
         (format!("  {e}.d = extractvalue {{ ptr, i64, i64 }} {e}.v, 0"), None),
         (format!("  {e}.n = extractvalue {{ ptr, i64, i64 }} {e}.v, 1"), Some(format!("  {e}.n = load i64, ptr {e}.np")))]
    }).collect();
    // LG-LLVM-9: a lazy read Vec<String> (llvmgen::lazy_elem_params) loses the whole element scan here: the
    // functions that read its elements check each read element's 2^40 bound instead
    let mut skip: Option<String> = None;
    let skip_typed_loop = |line: &str, skip: &mut Option<String>| -> bool {
        if let Some(end) = skip.as_deref() {
            if line == end {
                *skip = None;
            }
            return true;
        }
        // GAPFIX-5c: private PruvOwned fields, pruv_owned_alloc_v1's cap <= 2^40, push-time
        // PruvElement checks, Rust-valid bool/enum tags and no mutable element access guarantee
        // the initialized prefix. The loop exports no SSA values. Keep the separate region walk.
        if let Some(id) = line
            .strip_prefix("  br label %elemchk.")
            .and_then(|s| s.strip_suffix(".start"))
        {
            *skip = Some(format!("elemchk.{id}.done:"));
            return true;
        }
        for p in f
            .params
            .iter()
            .filter(|p| !p.take && m.lazy_roots.contains(&(f.name.clone(), p.name.clone())))
        {
            let q = mangle(&p.name);
            if line == format!("  br label %scan.start.{q}") {
                *skip = Some(format!("  done.{q}:"));
                return true;
            }
        }
        false
    };
    let mut typed_done: std::collections::HashSet<String> = std::collections::HashSet::new();
    let tb: Vec<&str> = typed_body
        .iter()
        .filter(|x| !skip_typed_loop(x, &mut skip))
        .map(|x| {
            typed_ld
                .iter()
                .find(|(o, _)| o == x)
                .map_or(Some(x.as_str()), |(_, r)| {
                    // R-6p-21: a record param's phased checks (tags, descriptors, bytes, UTF-8, overlap) re-emit the same
                    // descriptor check for a `&[String]` param; the first one dominates the rest, so only it is replaced
                    // and the repeats go (their %c0.<q> names would otherwise be defined once per phase)
                    if typed_done.insert(x.clone()) {
                        r.as_deref()
                    } else {
                        None
                    }
                })
        })
        .flatten()
        .filter(|line| {
            if typed_vs.iter().any(|t| t == *line) {
                return false;
            }
            // ABI text comes from PruvText or a native Rust str/String view.
            if line.trim_start().starts_with("call void @pruv_check_utf8(") {
                return false;
            }
            !f.params.iter().filter(|p| p.ty == "array_bool").any(|p| {
                let q = mangle(&p.name);
                *line == format!("  call void @pruv_check_bool(ptr %a.{q}.a, i64 %a.{q}.n)")
            })
        })
        .collect();
    // PERFDEBT-4 C2: a `__typed` entry whose takes are all scalar `PruvOwned<T>` vectors registers no handoff records.
    // Every stop exits the process (R-6p-11), so the records only freed those buffers right before exit; through the
    // Rust binding that is left to process exit (SPEC R-6p-12), and the body's handoff updates find no record of ours.
    // The test is on the declared params (`f.params`): `takes` also holds the scalar-vector components that a taken tuple
    // or enum spreads into synthetic params, and those still need their records (R-6p-16 / R-6p-17 cleanup).
    let tb: Vec<String> = if !mixed
        && !takes.is_empty()
        && f.params
            .iter()
            .filter(|p| p.take)
            .all(|p| typed_owned_scalar(p))
    {
        let slots: Vec<String> = takes
            .iter()
            .map(|p| format!("  %handoff.slot.{} = ", mangle(&p.name)))
            .collect();
        let begins: Vec<String> = takes
            .iter()
            .map(|p| {
                format!(
                    "  call void @pruv_handoff_begin(ptr %handoff.slot.{}, ",
                    mangle(&p.name)
                )
            })
            .collect();
        tb.into_iter()
            .filter(|x| {
                *x != "  %handoff.prev = load ptr, ptr @pruv_handoffs"
                    && !slots
                        .iter()
                        .chain(&begins)
                        .any(|s| x.starts_with(s.as_str()))
            })
            .map(|x| x.replace("  store ptr %handoff.prev, ptr @pruv_handoffs\n", ""))
            .collect()
    } else {
        tb.into_iter().map(str::to_string).collect()
    };
    let mut tb: Vec<String> = tb;
    if split_options {
        let mut slots = ext.iter_mut();
        for p in f.params.iter().filter(|p| wide_option(&p.ty)) {
            let q = mangle(&p.name);
            let ptr = format!("ptr %a.{q}");
            let slot = slots
                .find(|arg| **arg == ptr)
                .expect("raw option parameter");
            let value = lty(g_arg(&p.ty));
            let ty = lty(&p.ty);
            *slot = format!("i64 %a.{q}.tag, {value} %a.{q}.value");
            typed_loads.push(format!("  %direct.{q}.t = icmp ne i64 %a.{q}.tag, 0"));
            typed_loads.push(format!(
                "  %direct.{q}.o = insertvalue {ty} poison, i1 %direct.{q}.t, 0"
            ));
            typed_loads.push(format!(
                "  %record.arg.{q} = insertvalue {ty} %direct.{q}.o, {value} %a.{q}.value, 1"
            ));
        }
    }
    tb.splice(..0, typed_loads);
    let byte_ext = integer_extension(target, "u8");
    for p in f.params.iter().filter(|p| tt.byte_enums.contains(&p.ty)) {
        let name = format!("%a.{}", mangle(&p.name));
        let ptr = format!("ptr {name}");
        let slot = ext
            .iter_mut()
            .find(|s| **s == ptr)
            .expect("word enum parameter");
        *slot = if byte_ext.is_empty() {
            format!("i8 {name}")
        } else {
            format!("i8 {byte_ext} {name}")
        };
    }
    // LG-LLVM-DEBT-5: every binding call goes through `__typed`, so a scalar-only entry is inlined by an
    // LTO-linked host too.
    // LG4b: a tagged pair (Option/Result of a scalar) leaves `__typed` through a trailing `ptr %out` (tag at offset 0,
    // value at 8) on every target. A `{ i64, i64 }` return is `[2 x i64]` in rustc's aarch64 declaration (and sret on
    // Windows), and a call whose type differs from the define is never inlined; the raw C entry keeps its form.
    let (ret, ext, tb): (&str, Vec<String>, Vec<String>) = if let Some(n) = direct {
        crate::llvmgen::direct_typed_return(f, n, target, &entry, &argl, ext, tb)
    } else if large {
        ext.pop();
        let lt = lty(rt);
        tb.push(format!("  %direct = call {lt} {entry}({argl})"));
        if let Some(e) = crate::llvmgen::value_enum(tt, rt) {
            // repr(C, u8): tag and one aligned union. Only the selected payload is live.
            let n = e.variants.iter().map(|v| v.fields.len()).max().unwrap();
            ext.insert(0, format!("ptr sret({{ i8, [{n} x i64] }}) align 8 %sret"));
            tb.push(format!("  %tag = extractvalue {lt} %direct, 0"));
            tb.push("  %byte = trunc i64 %tag to i8".into());
            tb.push("  store i8 %byte, ptr %sret".into());
            tb.push("  switch i64 %tag, label %done [".into());
            for (k, _) in e
                .variants
                .iter()
                .enumerate()
                .filter(|(_, v)| !v.fields.is_empty())
            {
                tb.push(format!("    i64 {k}, label %case.{k}"));
            }
            tb.push("  ]".into());
            let mut index = 1;
            for (k, v) in e
                .variants
                .iter()
                .enumerate()
                .filter(|(_, v)| !v.fields.is_empty())
            {
                tb.push(format!("case.{k}:"));
                for j in 1..=v.fields.len() {
                    let path = if tt.union_words.contains_key(rt) {
                        format!("1, {}", j - 1)
                    } else {
                        index.to_string()
                    };
                    tb.push(format!("  %v.{index} = extractvalue {lt} %direct, {path}"));
                    tb.push(format!(
                        "  %p.{index} = getelementptr i64, ptr %sret, i64 {j}"
                    ));
                    tb.push(format!("  store i64 %v.{index}, ptr %p.{index}"));
                    index += 1;
                }
                tb.push("  br label %done".into());
            }
            tb.push("done:".into());
        } else {
            let align = field_layout(tt, rt).1;
            ext.insert(0, format!("ptr sret({lt}) align {align} %sret"));
            tb.push(format!("  store {lt} %direct, ptr %sret"));
        }
        tb.push("  ret void".into());
        ("void", ext, tb)
    } else if byte_result {
        ext.pop();
        // Keep any handoff restoration and view cleanup attached to the return.
        let end = tb.last_mut().unwrap();
        let cleanup = end.strip_suffix("  ret void").unwrap();
        *end = format!(
            "{cleanup}  %byte = extractvalue {} %r, 0\n  ret i8 %byte",
            lty(rt)
        );
        (
            if byte_ext.is_empty() {
                "i8"
            } else {
                "zeroext i8"
            },
            ext,
            tb,
        )
    } else if rt == "bool" {
        tb.retain(|line| line.trim() != "%rz = zext i1 %r to i64");
        for line in &mut tb {
            if let Some(prefix) = line.strip_suffix("ret i64 %rz") {
                *line = format!("{prefix}ret i1 %r");
            }
        }
        ("zeroext i1", ext, tb)
    } else if rt == "option" || rt == "result" {
        let mut te: Vec<String> = ext
            .iter()
            .filter(|x| !x.starts_with("ptr sret("))
            .cloned()
            .collect();
        te.push("ptr %out".into());
        let lines = tb
            .iter()
            .map(|x| match x.trim() {
                // the same lines as the Windows raw entry's sret stores, so `__typed` is one text on every target
                "%t0 = insertvalue { i64, i64 } undef, i64 %x0z, 0" => concat!(
                    "  %sl0 = getelementptr inbounds { i64, i64 }, ptr %out, i32 0, i32 0\n",
                    "  %sl1 = getelementptr inbounds { i64, i64 }, ptr %out, i32 0, i32 1"
                )
                .to_string(),
                "%t1 = insertvalue { i64, i64 } %t0, i64 %x1, 1" => concat!(
                    "  store i64 %x0z, ptr %sl0, align 8\n",
                    "  store i64 %x1, ptr %sl1, align 8"
                )
                .to_string(),
                _ => match x.strip_suffix("ret { i64, i64 } %t1") {
                    Some(head) => format!("{head}ret void"),
                    None => x.replace("%sret", "%out"),
                },
            })
            .collect();
        ("void", te, lines)
    } else {
        (ret, ext.clone(), tb.iter().map(|x| x.to_string()).collect())
    };
    let typed = format!(
        "define {} @pruv_abi_{}__typed({}) alwaysinline {{\nentry:\n{}\n}}\n",
        ret,
        n,
        ext.join(", "),
        tb.join("\n")
    );
    // GAPFIX-1b: a relaxed Vec<String> signature (take next to other takes / arrays, read next to `inout` arrays) has no
    // raw C symbol: the raw entry checks no overlap of string element buffers, the typed one is called from safe Rust
    // GAPFIX14C3-B2: the raw C ABI excludes sealed records (SPEC R-6f-20), so a sealed signature has only the twin
    // Nested mutable state has no raw C surface. Only the Rust binding transfers its ownership.
    if f.params.iter().any(|p| {
        crate::llvmgen::option_state(tt, p)
            || crate::llvmgen::host_state(tt, p).is_some_and(crate::llvmgen::nested_state)
    }) || crate::llvmgen::vec_string_typed_only(f)
        || mixed && !mixed_raw_signature(tt, f)
        || crate::llvmgen::sealed_signature(f, tt)
    {
        return Ok(typed);
    }
    out.push_str(&format!("\n{typed}"));
    Ok(out)
}

/// A basic-block label line (`name:` at column 0) and its name.
fn ir_label(line: &str) -> Option<&str> {
    line.trim_start()
        .strip_suffix(':')
        .filter(|l| !l.is_empty() && !l.contains(' ') && !l.starts_with(';'))
}

/// LG-LLVM-DEBT-2: a read top-level `Vec<bool>` / `Vec<i64>` the binding passes as `&PruvOwned<T>`; it goes through
/// `__typed` (also bindings::typed_abi_name), which drops the checks the PruvOwned API already guarantees.
/// A read or taken scalar vector parameter that the Rust binding passes as a `PruvOwned<T>` (read: `as_raw()`, take:
/// `&mut into_raw()`, a fresh temporary per argument), so `__typed` can skip its descriptor check and bool scan.
pub(crate) fn typed_owned_scalar(p: &Param) -> bool {
    p.mode_pos.is_none() && crate::gtype::key_is_scalar_vec(&p.ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_scalar_wrappers(actual: &str, raw: &str) {
        let typed = raw
            .replacen("@pruv_abi_f(", "@pruv_abi_f__typed(", 1)
            .replacen(") {", ") alwaysinline {", 1);
        let typed = if raw.contains("  %rz = zext i1 %r to i64") {
            typed
                .replacen("define i64", "define zeroext i1", 1)
                .replace("  %rz = zext i1 %r to i64\n  ret i64 %rz", "  ret i1 %r")
        } else {
            typed
        };
        assert_eq!(actual, format!("{raw}\n{typed}"));
    }

    #[test]
    fn abi_i64_bool() {
        let tt = TypeTable::new(&[]);
        let f = Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: "f".into(),
            params: vec![
                Param {
                    nominal_slice: false,
                    proof_read: false,
                    borrowed_keys: false,
                    view_source: None,
                    by_ref: false,
                    name: "x".into(),
                    ty: "i64".into(),
                    refine: None,
                    take: false,
                    mode_pos: None,
                },
                Param {
                    nominal_slice: false,
                    proof_read: false,
                    borrowed_keys: false,
                    view_source: None,
                    by_ref: false,
                    name: "b".into(),
                    ty: "bool".into(),
                    refine: None,
                    take: false,
                    mode_pos: None,
                },
            ],
            ret: "bool".into(),
            effects: vec![],
            requires: vec![],
            ensures: vec![],
            body: vec![],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        };
        assert_scalar_wrappers(
            &abi_of(&f, &tt, AbiTarget::SysV, &mut Mod::new()).unwrap(),
            "define i64 @pruv_abi_f(i64 %a.x, i64 %a.b) {\nentry:\n  %c.b = icmp ne i64 %a.b, 0\n  %r = call i1 @f__pruv_entry(i64 %a.x, i1 %c.b)\n  %rz = zext i1 %r to i64\n  ret i64 %rz\n}\n"
        );
        // i64/bool returns are independent of the target
        assert_eq!(
            abi_of(&f, &tt, AbiTarget::WinX64, &mut Mod::new()).unwrap(),
            abi_of(&f, &tt, AbiTarget::SysV, &mut Mod::new()).unwrap()
        );
    }

    fn opt_fn() -> Function {
        Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: "f".into(),
            params: vec![Param {
                nominal_slice: false,
                proof_read: false,
                borrowed_keys: false,
                view_source: None,
                by_ref: false,
                name: "x".into(),
                ty: "i64".into(),
                refine: None,
                take: false,
                mode_pos: None,
            }],
            ret: "option".into(),
            effects: vec![],
            requires: vec![],
            ensures: vec![],
            body: vec![],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        }
    }

    #[test]
    fn wide_integer_vector_checks_only_the_descriptor() {
        let tt = TypeTable::new(&[]);
        for (width, bytes) in [("usize", 8), ("u64", 8), ("u32", 4), ("i32", 4)] {
            let mut f = opt_fn();
            f.params[0].ty = format!("vec<{width}>");
            f.ret = format!("option<{width}>");
            assert_eq!(field_layout(&tt, &f.ret), (2 * bytes, bytes));
            for target in [AbiTarget::SysV, AbiTarget::WinX64] {
                let ir = abi_of(&f, &tt, target, &mut Mod::new()).unwrap();
                let (raw, typed) = ir.split_once("define void @pruv_abi_f__typed").unwrap();
                let check = format!("@pruv_owned_check_v1(ptr %a.x, i64 {bytes}, i64 {bytes})");
                assert!(raw.contains(&check));
                assert!(!typed.contains(&check));
                assert!(!ir.contains("elemchk.") && !ir.contains("@pruv_check_bool"));
            }
        }
    }

    #[test]
    fn typed_flat_record_vec_skips_element_checks() {
        // GAPFIX-5c, work/gapplan5/repro e09: the flat R-6p-14 element scan
        let mut prog = crate::parser::parse_source(
            "
            pub struct Row { id: String, n: i64, ok: bool }
            pub fn count(rows: Vec<Row>) -> i64 { return len(rows); }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let mut m = Mod::new();
        m.explicit = true;
        let ir = abi_of(&prog.functions[0], &tt, AbiTarget::SysV, &mut m).unwrap();
        let (raw, typed) = ir.split_once("define i64 @pruv_abi_count__typed").unwrap();
        for call in [
            "@pruv_check_utf8(ptr %field.",
            "@pruv_owned_check_v1(ptr %field.",
            "@pruv_check_bool(ptr %field.",
        ] {
            assert!(raw.contains(call), "{call}");
            assert!(!typed.contains(call), "{call}");
        }
        assert!(raw.contains("@pruv_owned_check_v1(ptr %a.rows"));
        assert!(!typed.contains("@pruv_owned_check_v1(ptr %a.rows"));
    }

    #[test]
    fn typed_take_strings_skips_element_checks() {
        // GAPFIX-14c F1 (GAPFIX-1b): pruv__strings_take built every element from a Rust String; the raw C entry
        // keeps the per-element check, the typed twin keeps only the outer descriptor check
        let mut prog = crate::parser::parse_source(
            "
            pub fn count_long(take v: Vec<String>) -> i64 { return len(v); }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let mut m = Mod::new();
        m.explicit = true;
        let ir = abi_of(&prog.functions[0], &tt, AbiTarget::SysV, &mut m).unwrap();
        let (raw, typed) = ir
            .split_once("define i64 @pruv_abi_count_long__typed")
            .unwrap();
        assert!(raw.contains("@pruv_owned_check_v1(ptr %field.v.0"));
        assert!(!typed.contains("@pruv_owned_check_v1(ptr %field.v.0"));
        assert!(typed.contains("@pruv_owned_check_v1(ptr %a.v"));
    }

    #[test]
    fn typed_scalar_take_drops_check_and_handoff() {
        // PERFDEBT-4 C2: a taken `PruvOwned<T>` through `__typed` has no descriptor check and no handoff record; the raw C
        // entry keeps both (and its handoff record is unlinked before ret)
        let mut prog = crate::parser::parse_source("
            pub fn sum2(take a: Vec<i64>, take b: Vec<bool>) -> i64 { return wrapping_add(len(a), len(b)); }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let mut m = Mod::new();
        m.explicit = true;
        let ir = abi_of(&prog.functions[0], &tt, AbiTarget::SysV, &mut m).unwrap();
        let (raw, typed) = ir.split_once("define i64 @pruv_abi_sum2__typed").unwrap();
        for call in [
            "@pruv_owned_check_v1(ptr %a.a",
            "@pruv_owned_check_v1(ptr %a.b",
            "@pruv_check_bool(ptr %d.b",
            "@pruv_handoff_begin",
            "store ptr %handoff.prev, ptr @pruv_handoffs",
        ] {
            assert!(raw.contains(call), "{call}");
            assert!(!typed.contains(call), "{call}");
        }
        assert!(!typed.contains("%handoff."));
        // a taken tuple spreads its vector into a synthetic take param; the declared param is no `PruvOwned<T>`, so
        // `__typed` keeps the handoff record (R-6p-17 cleanup)
        let mut prog = crate::parser::parse_source(
            "
            pub fn tup(take p: (Vec<i64>, i64)) -> i64 { return 0; }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let mut m = Mod::new();
        m.explicit = true;
        let ir = abi_of(&prog.functions[0], &tt, AbiTarget::SysV, &mut m).unwrap();
        let (raw, typed) = ir.split_once("define i64 @pruv_abi_tup__typed").unwrap();
        assert!(raw.contains("@pruv_handoff_begin"));
        assert!(typed.contains("@pruv_handoff_begin"));
    }

    #[test]
    fn typed_record_scan_keeps_root_checks_and_drops_region_walk() {
        let mut prog = crate::parser::parse_source(
            "
            pub struct Row { id: String, n: Option<i64> }
            pub fn count(rows: Vec<Row>) -> i64 { return len(rows); }
            pub fn read(row: Row) -> i64 { return 0; }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let emit = |f| {
            let mut m = Mod::new();
            m.explicit = true;
            abi_of(f, &tt, AbiTarget::SysV, &mut m).unwrap()
        };
        let count = emit(&prog.functions[0]);
        let (raw, typed) = count
            .split_once("define i64 @pruv_abi_count__typed")
            .unwrap();
        for call in ["@pruv_check_utf8", "@pruv_owned_check_v1(ptr %record."] {
            let before = raw.split_once(call).unwrap().0;
            let id = before
                .rsplit_once("  br label %elemchk.")
                .unwrap()
                .1
                .split_once(".start")
                .unwrap()
                .0;
            assert!(!before.contains(&format!("elemchk.{id}.done:")));
            assert!(!typed.contains(call));
        }
        assert!(!typed.contains("elemchk."));
        assert!(raw.contains("@pruv_owned_check_v1(ptr %a.rows"));
        assert!(!typed.contains("@pruv_owned_check_v1(ptr %a.rows"));
        let region = |body: &str| {
            body.split_once("  %regions = alloca")
                .unwrap()
                .1
                .split_once("call i32 @pruv_region_check_v1(ptr %regions)")
                .unwrap()
                .0
                .to_owned()
        };
        // RGN: the raw entry keeps the region list; `__typed` (safe Rust caller) has no overlap block and no marker
        assert!(region(raw).contains("@pruv_region_push_v1"));
        for gone in [
            "%regions",
            "@pruv_region_push_v1",
            "@pruv_region_check_v1",
            "@pruv_overlap",
            ";pruv.overlap",
        ] {
            assert!(!typed.contains(gone), "{gone}");
        }
        assert!(!raw.contains(";pruv.overlap"));

        let read = emit(&prog.functions[1]);
        let (raw, typed) = read.split_once("define i64 @pruv_abi_read__typed").unwrap();
        assert!(raw.contains("@pruv_check_utf8"));
        assert!(!typed.contains("@pruv_check_utf8"));
        for call in [
            "@pruv_owned_check_v1(ptr %record.",
            "@pruv_panic_repr",
            ";pruv.typed",
        ] {
            assert!(!typed.contains(call), "{call}");
        }
        assert!(
            raw.contains("@pruv_owned_check_v1(ptr %record.") && raw.contains("@pruv_panic_repr")
        );
        assert!(!raw.contains(";pruv.typed"));
    }

    #[test]
    fn typed_record_roots_drop_value_checks() {
        // PERFDEBT-2: enum, Option, bool and nested descriptor checks of typed roots go; labels stay well formed
        let mut prog = crate::parser::parse_source("
            pub enum Kind { A, B }
            pub struct Inner { s: String, b: bool }
            pub struct Row { k: Kind, ok: bool, o: Option<i64>, t: Option<String>, rows: Vec<Inner> }
            pub fn read(row: Row) -> i64 { return 0; }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        let tt = crate::llvmgen::new_tt(&prog);
        let mut m = Mod::new();
        m.explicit = true;
        let ir = abi_of(&prog.functions[0], &tt, AbiTarget::SysV, &mut m).unwrap();
        let (raw, typed) = ir.split_once("define i64 @pruv_abi_read__typed").unwrap();
        for call in [
            "@pruv_owned_check_v1",
            "@pruv_check_bool",
            "@pruv_panic_repr",
            "elemchk.",
        ] {
            assert!(raw.contains(call), "{call}");
            assert!(!typed.contains(call), "{call}");
        }
        assert!(raw.contains("@pruv_check_utf8"));
        assert!(!typed.contains("@pruv_check_utf8"));
        let lines: Vec<&str> = typed.lines().collect();
        for pair in lines.windows(2) {
            assert!(
                !(ir_label(pair[0]).is_some() && ir_label(pair[1]).is_some()),
                "{pair:?}"
            );
        }
    }

    #[test]
    fn relaxed_vec_string_signature_has_no_raw_symbol() {
        // GAPFIX-1b: the raw `pruv_abi_f` of a signature only the relaxed rule accepts is not defined
        let param = |name: &str, ty: &str, take: bool, inout: bool| Param {
            nominal_slice: false,
            proof_read: false,
            borrowed_keys: false,
            view_source: None,
            by_ref: false,
            name: name.into(),
            ty: ty.into(),
            refine: None,
            take,
            mode_pos: inout.then_some((0, 0)),
        };
        let mut f = opt_fn();
        f.ret = "i64".into();
        let cases = [
            (
                vec![
                    param("a", "vec<string>", true, false),
                    param("n", "i64", false, false),
                ],
                false,
            ),
            (
                vec![
                    param("a", "vec<string>", false, false),
                    param("b", "array_u8", false, false),
                ],
                false,
            ),
            (
                vec![
                    param("a", "vec<string>", true, false),
                    param("b", "vec<string>", true, false),
                ],
                true,
            ),
            (
                vec![
                    param("a", "vec<string>", true, false),
                    param("b", "array_u8", false, false),
                ],
                true,
            ),
            (
                vec![
                    param("a", "vec<string>", false, false),
                    param("b", "array_u8", false, true),
                ],
                true,
            ),
            // GAPFIX-12 item 1: a read Option<String> next to a take parameter is typed-only; next to reads it keeps both
            (
                vec![
                    param("a", "vec<string>", true, false),
                    param("o", "option<string>", false, false),
                ],
                true,
            ),
            (
                vec![
                    param("a", "vec<string>", false, false),
                    param("o", "option<string>", false, false),
                ],
                false,
            ),
            (
                vec![
                    param("o", "option<string>", false, false),
                    param("n", "i64", false, false),
                ],
                false,
            ),
        ];
        for (params, typed_only) in cases {
            f.params = params;
            assert_eq!(
                crate::llvmgen::vec_string_typed_only(&f),
                typed_only,
                "{:?}",
                f.params
                    .iter()
                    .map(|p| (&p.ty, p.take, p.mode_pos))
                    .collect::<Vec<_>>()
            );
        }
    }

    /// LG4b: the tagged-pair `__typed` twin, the same text on every target (out pointer, two stores, `ret void`)
    fn typed_pair(ty: &str) -> String {
        format!(concat!(
            "define void @pruv_abi_f__typed(i64 %a.x, ptr %out) alwaysinline {{\nentry:\n",
            "  %r = call {ty} @f__pruv_entry(i64 %a.x)\n  %x0 = extractvalue {ty} %r, 0\n  %x1 = extractvalue {ty} %r, 1\n",
            "  %x0z = zext i1 %x0 to i64\n",
            "  %sl0 = getelementptr inbounds {{ i64, i64 }}, ptr %out, i32 0, i32 0\n",
            "  %sl1 = getelementptr inbounds {{ i64, i64 }}, ptr %out, i32 0, i32 1\n",
            "  store i64 %x0z, ptr %sl0, align 8\n  store i64 %x1, ptr %sl1, align 8\n",
            "  ret void\n}}\n"), ty = ty)
    }

    #[test]
    fn abi_option_sysv() {
        let tt = TypeTable::new(&[]);
        for ret in ["option", "result"] {
            let ty = lty(ret);
            let mut f = opt_fn();
            f.ret = ret.into();
            let t = abi_of(&f, &tt, AbiTarget::SysV, &mut Mod::new()).unwrap();
            let raw = format!("define {{ i64, i64 }} @pruv_abi_f(i64 %a.x) {{\nentry:\n  %r = call {ty} @f__pruv_entry(i64 %a.x)\n  %x0 = extractvalue {ty} %r, 0\n  %x1 = extractvalue {ty} %r, 1\n  %x0z = zext i1 %x0 to i64\n  %t0 = insertvalue {{ i64, i64 }} undef, i64 %x0z, 0\n  %t1 = insertvalue {{ i64, i64 }} %t0, i64 %x1, 1\n  ret {{ i64, i64 }} %t1\n}}\n");
            assert_eq!(t, format!("{raw}\n{}", typed_pair(&ty)));
        }
    }

    #[test]
    fn abi_option_win_sret() {
        let tt = TypeTable::new(&[]);
        for ret in ["option", "result"] {
            let ty = lty(ret);
            let mut f = opt_fn();
            f.ret = ret.into();
            let t = abi_of(&f, &tt, AbiTarget::WinX64, &mut Mod::new()).unwrap();
            let (raw, typed) = t.split_once("\ndefine void @pruv_abi_f__typed").unwrap();
            assert!(raw.starts_with("define void @pruv_abi_f(ptr sret({ i64, i64 }) align 8 %sret, i64 %a.x) {\nentry:\n"));
            assert!(raw.contains("  store i64 %x0z, ptr %sl0, align 8\n  store i64 %x1, ptr %sl1, align 8\n  ret void\n}\n"));
            assert_eq!(
                format!("define void @pruv_abi_f__typed{typed}"),
                typed_pair(&ty)
            );
        }
    }

    /// `inout a: [i64]` host entry returning `ret` (explicit mode)
    fn inout_arr_fn(ret: &str) -> Function {
        let mut f = opt_fn();
        f.params = vec![Param {
            nominal_slice: false,
            proof_read: false,
            borrowed_keys: false,
            view_source: None,
            by_ref: false,
            name: "a".into(),
            ty: "array".into(),
            refine: None,
            take: false,
            mode_pos: Some((1, 1)),
        }];
        f.ret = ret.into();
        f
    }

    #[test]
    fn abi_inout_win_sret_overlap() {
        // Windows x64: the hidden %sret is result storage, so the lone inout region is checked against it
        let tt = TypeTable::new(&[]);
        let mut m = Mod::new();
        m.explicit = true;
        let t = abi_of(&inout_arr_fn("option"), &tt, AbiTarget::WinX64, &mut m).unwrap();
        assert!(
            t.contains("@pruv_overlap(ptr %a.a.a, i64 %a.a.n, i64 8, ptr %sret, i64 16, i64 1)")
        );
        assert!(!t.contains("ptr null"));
    }

    #[test]
    fn abi_inout_lone_sentinel_overlap() {
        // a lone inout region (no other pointer, i64 result) is validated against the empty sentinel region
        let tt = TypeTable::new(&[]);
        let mut m = Mod::new();
        m.explicit = true;
        let t = abi_of(&inout_arr_fn("i64"), &tt, AbiTarget::SysV, &mut m).unwrap();
        assert!(t.contains(
            "%ov.0 = call i1 @pruv_overlap(ptr %a.a.a, i64 %a.a.n, i64 8, ptr null, i64 0, i64 1)"
        ));
        assert!(t.contains("  br i1 %ov.0, label %ovl.bad, label %ovl.ok\n"));
        assert!(m.overlap);
        // RGN: only the raw entry carries the flat pair block; `__typed` joins the code before and after it
        let (raw, typed) = t.split_once("@pruv_abi_f__typed").unwrap();
        assert!(raw.contains("%ov.0 = call i1 @pruv_overlap") && !raw.contains(";pruv.overlap"));
        assert!(
            !typed.contains("@pruv_overlap")
                && !typed.contains("ovl.")
                && !typed.contains(";pruv.overlap")
        );
    }
}
