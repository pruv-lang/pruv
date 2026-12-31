//! G3: the structured type and its shared API (counterpart of the G3 part of vast.py / typeinfo.py, G3_SPEC 7.2).
//!
//! This module is independent of the checker.
//! Declarations are described by a lookup `name -> Some((nparams, fields))`, where `fields` is the flat list of
//! field types of the declaration (all variants for an enum), written with `mk_param(&decl_owner(name), i, <param name>)`
//! for its i-th type parameter.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};

/// A structured type, mirroring Python's `Type(name, args, owner, index)`.
///
/// * legacy types: `name` only (`i64`, `bool`, `unit`, `array`, `option`, `result`, `array_u8`, `array_u16`, `array_bool`, `str`, `u8`, `u16`,
///   or a non-generic user type name), `args` empty;
/// * structured types: `args` holds the type arguments (`Option<X>`, `Result<X>`, `[X]` -> `[X]`; `D<X0,..>` -> `[X0,..]`);
/// * a bound type parameter: `owner` is the declaration identity (`fn:<name>` / `type:<name>`) and `index` its position;
///   `name` is only for printing.
///
/// Build structured types with the `mk_*` functions: they normalize to the legacy form
/// (`Option<i64>` -> `option`, `Result<i64>` -> `result`, `[i64]`/`[u8]`/`[u16]`/`[bool]` -> `array`/`array_u8`/`array_u16`/`array_bool`).
///
/// Equality and hashing are structural; a parameter's identity is (owner, index), its name is ignored.
#[derive(Debug, Clone)]
pub struct GType {
    pub name: String,
    pub args: Vec<GType>,
    pub owner: Option<String>,
    pub index: usize,
}

impl PartialEq for GType {
    fn eq(&self, other: &GType) -> bool {
        if self.owner.is_some() || other.owner.is_some() {
            return self.owner == other.owner && self.index == other.index;
        }
        self.name == other.name && self.args == other.args
    }
}

impl Eq for GType {}

impl Hash for GType {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match &self.owner {
            Some(o) => {
                1u8.hash(state);
                o.hash(state);
                self.index.hash(state);
            }
            None => {
                0u8.hash(state);
                self.name.hash(state);
                self.args.hash(state);
            }
        }
    }
}

impl GType {
    /// A raw type with no normalization (a legacy name, or an application built by hand).
    pub fn new(name: &str, args: Vec<GType>) -> GType {
        GType {
            name: name.to_string(),
            args,
            owner: None,
            index: 0,
        }
    }
    pub fn i64() -> GType {
        GType::new("i64", Vec::new())
    }
    pub fn f64() -> GType {
        GType::new("f64", Vec::new())
    }
    pub fn bool() -> GType {
        GType::new("bool", Vec::new())
    }
    pub fn unit() -> GType {
        GType::new("unit", Vec::new())
    }
    pub fn u8() -> GType {
        GType::new("u8", Vec::new())
    }
    pub fn u16() -> GType {
        GType::new("u16", Vec::new())
    }
    pub fn str() -> GType {
        GType::new("str", Vec::new())
    }
    /// Legacy `[i64]`.
    pub fn array() -> GType {
        GType::new("array", Vec::new())
    }
    /// Legacy `Option<i64>`.
    pub fn option() -> GType {
        GType::new("option", Vec::new())
    }
    /// Legacy `Result<i64>`.
    pub fn result() -> GType {
        GType::new("result", Vec::new())
    }

    /// The underlying buffer type of a supported borrowed view.
    pub fn view_base(&self) -> Option<&GType> {
        match self.args.as_slice() {
            [base]
                if self.owner.is_none()
                    && self.name == "@ref"
                    && base.owner.is_none()
                    && base.args.is_empty()
                    && crate::borrowed::is_view_base(&base.name) =>
            {
                Some(base)
            }
            _ => None,
        }
    }

    /// The buffer type carried directly by an Option or a Result with an i64 error.
    pub fn view_payload(&self) -> Option<&GType> {
        match (
            self.owner.as_ref(),
            self.name.as_str(),
            self.args.as_slice(),
        ) {
            (None, "option" | "result", [view]) => view.view_base(),
            (None, "result", [view, err]) if *err == Self::i64() => view.view_base(),
            _ => None,
        }
    }

    /// The error payload when it differs from the implicit i64.
    pub fn result_error(&self) -> Option<&GType> {
        match (
            self.owner.as_ref(),
            self.name.as_str(),
            self.args.as_slice(),
        ) {
            (None, "result", [_, e]) if *e != GType::i64() => Some(e),
            _ => None,
        }
    }
    pub fn array_u8() -> GType {
        GType::new("array_u8", Vec::new())
    }
    pub fn array_u16() -> GType {
        GType::new("array_u16", Vec::new())
    }
    pub fn array_bool() -> GType {
        GType::new("array_bool", Vec::new())
    }

    /// G6: Vec / HashMap / String (internal names vec / hashmap / string), never a bound parameter.
    pub fn is_vector(&self) -> bool {
        self.owner.is_none() && matches!(self.name.as_str(), "vec" | "vecdeque")
    }

    pub fn is_collection(&self) -> bool {
        self.owner.is_none() && collection_arity(&self.name).is_some()
    }

    pub(crate) fn is_text_option(&self) -> bool {
        self.owner.is_none()
            && self.name == "option"
            && matches!(self.args.as_slice(), [a] if a.is_owned_text())
    }

    pub(crate) fn is_owned_text(&self) -> bool {
        self.owner.is_none()
            && self.args.is_empty()
            && matches!(self.name.as_str(), "string" | "boxed_str")
    }

    /// R-6e-22b: a collection value that owns a heap buffer and can still be compared (an owned String, an `Option`
    /// of one, a row of `Vec<Vec<T>>`). It is not `Copy`, so a foreign check that reads it after the operation
    /// moved it away must either clone it first or test presence only. Every other value the checks compare is
    /// `Copy`; extended and resource values are not compared at all (`owned_payload`).
    pub(crate) fn is_heap_value(&self) -> bool {
        self.is_owned_text() || self.is_text_option() || crate::check::nested_row(self)
    }

    /// The `Option<&T>` adapter that yields an owned `Option<T>` for a map value a contract reads.
    pub(crate) fn option_copy_method(&self) -> &'static str {
        if self.is_heap_value() {
            "cloned"
        } else {
            "copied"
        }
    }

    pub(crate) fn has_string_error(&self) -> bool {
        self.result_error()
            .is_some_and(|e| e.owner.is_none() && e.name == "string" && e.args.is_empty())
    }

    /// R-6e-29: an Option or Result whose Some / Ok payload is an owned String, or (Result only) an
    /// `Option<String>`.
    pub(crate) fn has_string_value(&self) -> bool {
        let plain_string = |t: &GType| t.owner.is_none() && t.name == "string" && t.args.is_empty();
        match (self.owner.as_ref(), self.name.as_str(), self.args.first()) {
            (None, "option", Some(a)) => a.is_owned_text(),
            (None, "result", Some(a)) => {
                plain_string(a)
                    || (a.owner.is_none()
                        && a.name == "option"
                        && a.args.first().is_some_and(plain_string))
            }
            _ => false,
        }
    }

    /// R-6e-31: an `Option` whose `Some` payload is an owned array `[i64]` / `[u8]` / `[u16]`
    /// or a `Vec<i64>` / `Vec<bool>` (the payload is moved in by the constructor and out by `match`, like R-6e-29).
    pub(crate) fn has_buffer_value(&self) -> bool {
        self.owner.is_none() && self.name == "option" && self.args.first().is_some_and(|a| {
            a.owner.is_none()
                && (matches!(
                    a.to_key().as_str(),
                    "array" | "array_u8" | "array_u16" | "array<f64>"
                | "vec<f64>" | "vec<string>" | "vec<bool>" | "vec<i64>" // R-6e-31f
                | "vec<u64>" | "vec<usize>" | "vec<u32>" | "vec<i32>"
                ) || a.name == "vec"
                    && matches!(a.args.as_slice(), [s] if s.is_user_type() && s.args.is_empty()))
        })
    }

    /// An Option / Result whose Some / Ok payload is owned: an R-6e-29 String value or an R-6e-31 buffer.
    pub(crate) fn has_owned_value(&self) -> bool {
        self.has_string_value() || self.has_buffer_value() || self.has_vec_ok_value()
    }

    /// A `Result<Vec<T>, E>` with an explicit error whose Ok payload is a `Vec` of a
    /// scalar or a user type owns that vector like the R-6e-31 `Option<Vec<T>>` Some payload; the error is a value
    /// error (an integer, bool or plain user type) as on the LLVM owned-Ok layout.
    pub(crate) fn has_vec_ok_value(&self) -> bool {
        self.owner.is_none() && self.name == "result" && self.args.len() == 2
            && self.args.get(1).is_some_and(|e| crate::llvmgen::value_error_key(&e.to_key()))
            && self.args.first().is_some_and(|a| a.owner.is_none() && a.name == "vec"
                && (crate::gtype::key_is_scalar_vec(&a.to_key())
                    || matches!(a.args.as_slice(), [s] if s.is_user_type() && s.args.is_empty())))
    }

    pub(crate) fn is_entry_vec_result(&self) -> bool {
        self.name == "result"
            && self.owner.is_none()
            && self.result_error().is_none()
            && self.args.first().is_some_and(|a| a.to_key() == "vec<i64>")
    }

    /// An Option or Result that owns a heap payload (String error, R-6e-29 String value, R-6e-31 buffer).
    pub(crate) fn owns_string(&self) -> bool {
        self.has_string_error() || self.has_owned_value() || self.is_entry_vec_result()
    }

    /// The payload of constructor `ctor` of this type is owned (moved into the arm binder / out of the argument).
    pub(crate) fn ctor_owns_string(&self, ctor: &str) -> bool {
        match ctor {
            "Err" => self.has_string_error(),
            "Some" | "Ok" => self.has_owned_value() || self.is_entry_vec_result(),
            _ => false,
        }
    }

    /// A collection or an Option / Result carrying an owned String.
    pub(crate) fn is_collection_owner(&self) -> bool {
        self.is_collection() || self.owns_string()
    }

    /// R-6d-12: droppable handles and records containing them, including inside collections.
    pub fn contains_resource(&self, resources: &std::collections::HashSet<String>) -> bool {
        !resources.is_empty()
            && self.owner.is_none()
            && (resources.contains(&self.name)
                || self.args.iter().any(|a| a.contains_resource(resources)))
    }

    // Empty collections implement Default independently of their element type.
    pub(crate) fn resource_blocks_take(
        &self,
        resources: &std::collections::HashSet<String>,
    ) -> bool {
        self.contains_resource(resources) && !self.is_collection()
    }

    /// G6: this is a collection type or has one anywhere inside its type arguments.
    pub fn contains_collection(&self) -> bool {
        self.is_collection() || self.args.iter().any(|a| a.contains_collection())
    }

    pub fn is_fx_map(&self) -> bool {
        self.owner.is_none()
            && self.name == "hashmap"
            && matches!(self.args.as_slice(), [_, _, h] if is_fx_marker(h))
    }

    pub(crate) fn string_record_map_value(&self) -> Option<&GType> {
        match (
            self.owner.as_ref(),
            self.name.as_str(),
            self.args.as_slice(),
        ) {
            (None, "hashmap", [k, v, ..])
                if k.is_owned_text() && v.args.is_empty() && v.is_user_type() =>
            {
                Some(v)
            }
            _ => None,
        }
    }

    /// R-6e-6: `HashMap<String, String>` (or `Box<str>` keys), a map that owns text on both sides
    pub(crate) fn is_string_value_map(&self) -> bool {
        matches!(
            (self.owner.as_ref(), self.name.as_str(), self.args.as_slice()),
            (None, "hashmap", [k, v, ..]) if k.is_owned_text()
                && v.owner.is_none() && v.args.is_empty() && v.name == "string"
        )
    }

    pub(crate) fn int_width(&self) -> Option<&'static crate::intwidth::IntWidth> {
        if self.owner.is_none() && self.args.is_empty() {
            crate::intwidth::of(&self.name)
        } else {
            None
        }
    }

    /// Whether this names a user struct/enum (declared or not); not a built-in name and not a parameter.
    pub fn is_user_type(&self) -> bool {
        self.owner.is_none()
            && self.int_width().is_none()
            && !crate::typeinfo::is_builtin_type_name(&self.name)
    }

    /// Whether this is an array type (legacy or structured).
    pub fn is_array(&self) -> bool {
        matches!(
            self.name.as_str(),
            "array" | "array_u8" | "array_u16" | "array_bool"
        )
    }

    /// Element type of an array type; None when this is not an array type.
    pub fn array_elem(&self) -> Option<GType> {
        if self.name == "array" && !self.args.is_empty() {
            return Some(self.args[0].clone());
        }
        match self.name.as_str() {
            "array" => Some(GType::i64()),
            "array_u8" => Some(GType::u8()),
            "array_u16" => Some(GType::u16()),
            "array_bool" => Some(GType::bool()),
            _ => None,
        }
    }

    /// The fixed-length array `[elem; n]` (name `@fixed:<n>`, one argument).
    pub fn fixed(elem: GType, n: u64) -> GType {
        GType::new(&format!("{}{}", FIXED_PREFIX, n), vec![elem])
    }

    // Const arguments share the existing generic substitution and specialization machinery.
    // A symbolic argument has the same owner/index identity as a type parameter.
    pub fn const_arg(value: u64) -> GType {
        GType::new(&format!("@const:{}", value), Vec::new())
    }

    pub fn const_value(&self) -> Option<u64> {
        self.name.strip_prefix("@const:")?.parse().ok()
    }

    pub fn is_const_arg(&self) -> bool {
        self.name.starts_with("@const:")
    }

    pub fn fixed_with_len(elem: GType, len: GType) -> GType {
        match len.const_value() {
            Some(n) => Self::fixed(elem, n),
            None => GType::new("@fixed:param", vec![elem, len]),
        }
    }

    pub fn fixed_shape(&self) -> Option<(&GType, GType)> {
        if let ("@fixed:param", [elem, len]) = (self.name.as_str(), self.args.as_slice()) {
            return Some((elem, len.clone()));
        }
        self.fixed_parts().map(|(e, n)| (e, Self::const_arg(n)))
    }

    pub fn is_fixed_str(&self) -> bool {
        self.is_fixed() && self.args[0] == Self::str()
    }

    /// `f64` in a position that needs `Eq`/`Hash` (a map key or a set element),
    /// anywhere inside this type.
    pub fn f64_key(&self) -> bool {
        let here = self.owner.is_none()
            && match (self.name.as_str(), self.args.first()) {
                ("hashmap" | "hashset", Some(k)) => k.mentions_f64(),
                _ => false,
            };
        here || self.args.iter().any(Self::f64_key)
    }

    /// `f64` anywhere in this type, the type itself included.
    pub fn mentions_f64(&self) -> bool {
        (self.owner.is_none() && self.name == "f64" && self.args.is_empty())
            || self.args.iter().any(Self::mentions_f64)
    }

    pub fn contains_fixed_str(&self) -> bool {
        self.is_fixed_str() || self.args.iter().any(Self::contains_fixed_str)
    }

    pub fn is_scalar_tuple(&self) -> bool {
        tuple_components(&self.name).is_some_and(|fields| {
            fields
                .iter()
                .all(|f| matches!(f.as_str(), "bool" | "f64") || crate::intwidth::of(f).is_some())
        })
    }

    pub fn fixed_elem_bytes(elem: &GType) -> u64 {
        if let Some(fields) = tuple_components(&elem.name) {
            // LLVM stores the scalar fields in declaration order with natural alignment.
            let mut offset = 0u64;
            let mut alignment = 1;
            for field in fields {
                let width = Self::fixed_elem_bytes(&GType::from_key(&field));
                alignment = alignment.max(width);
                offset = offset.next_multiple_of(width) + width;
            }
            return offset.next_multiple_of(alignment);
        }
        if *elem == Self::str() {
            16
        } else if *elem == Self::f64() || elem.owner.is_some() || elem.is_user_type() {
            // Element permits i64 and bool, so both layouts must fit.
            8
        } else {
            crate::intwidth::of(&elem.name).map_or(1, |w| (w.bits / 8) as u64)
        }
    }

    /// (element, length) of a fixed-length array type.
    pub fn fixed_parts(&self) -> Option<(&GType, u64)> {
        if self.owner.is_some() || self.args.len() != 1 {
            return None;
        }
        let n = self.name.strip_prefix(FIXED_PREFIX)?.parse().ok()?;
        Some((&self.args[0], n))
    }

    pub fn is_fixed(&self) -> bool {
        self.fixed_parts().is_some() || self.name == "@fixed:param" && self.args.len() == 2
    }

    /// Legacy array type holding `elem`; None when no such legacy array type exists.
    pub fn array_of(elem: &GType) -> Option<GType> {
        if *elem == GType::i64() {
            Some(GType::array())
        } else if *elem == GType::u8() {
            Some(GType::array_u8())
        } else if *elem == GType::u16() {
            Some(GType::array_u16())
        } else if *elem == GType::bool() {
            Some(GType::array_bool())
        } else {
            None
        }
    }
}

/// G6: the fixed owned collection types (G6_SPEC 10.1): internal name -> number of type arguments.
pub fn collection_arity(name: &str) -> Option<usize> {
    match name {
        "vec" | "vecdeque" | "hashset" => Some(1),
        "hashmap" => Some(2),
        "string" | "boxed_str" => Some(0),
        "file" => Some(0),                         // G10
        "process" | "process_args" => Some(0),     // G10 proc
        "socket" | "listener" | "loop" => Some(0), // G10 net
        _ => None,
    }
}

/// G6: internal collection name -> source spelling.
pub fn collection_spelling(name: &str) -> Option<&'static str> {
    match name {
        "vec" => Some("Vec"),
        "vecdeque" => Some("VecDeque"),
        "hashset" => Some("HashSet"),
        "hashmap" => Some("HashMap"),
        "string" => Some("String"),
        "boxed_str" => Some("Box<str>"),
        "file" => Some("File"),       // G10
        "process" => Some("Process"), // G10 proc
        "process_args" => Some("ProcessArgs"),
        "socket" => Some("Socket"), // G10 net
        "listener" => Some("Listener"),
        "loop" => Some("Loop"),
        _ => None,
    }
}

/// G6: whether an AST type key (see `to_key`) denotes a collection type; a key that is not a collection (or not parseable) -> false.
pub fn key_is_collection(key: &str) -> bool {
    match GType::try_from_key(key) {
        Ok(t) => t.is_collection(),
        Err(_) => false,
    }
}

pub fn key_contains_resource(key: &str, resources: &std::collections::HashSet<String>) -> bool {
    !resources.is_empty()
        && (resources.contains(key)
            || key.contains('<')
                && GType::try_from_key(key).is_ok_and(|t| t.contains_resource(resources)))
}

/// `seed` and every declared type that holds a value of it, directly or through other declarations.
pub(crate) fn resource_owners(
    types: &[crate::ast::TypeDecl],
    seed: &str,
) -> std::collections::HashSet<String> {
    let mut owners = std::collections::HashSet::from([seed.to_owned()]);
    loop {
        let n = owners.len();
        for d in types {
            if d.all_fields()
                .iter()
                .any(|p| key_contains_resource(&p.ty, &owners))
            {
                owners.insert(d.name().to_owned());
            }
        }
        if owners.len() == n {
            return owners;
        }
    }
}

// Collections have an empty Default even when their elements own resources.
pub(crate) fn resource_blocks_take(
    key: &str,
    resources: &std::collections::HashSet<String>,
) -> bool {
    !resources.is_empty()
        && (resources.contains(key)
            || key.contains('<')
                && GType::try_from_key(key).is_ok_and(|ty| ty.resource_blocks_take(resources)))
}

pub(crate) fn key_is_collection_owner(key: &str) -> bool {
    GType::try_from_key(key).is_ok_and(|ty| ty.is_collection_owner())
}

/// Concrete Vec results that can be exposed by a Rust host entry.
pub(crate) fn key_is_owned_descriptor(key: &str) -> bool {
    key == "string" || key_is_scalar_vec(key)
}

/// Owned field types also include float vectors. Do not widen the integer ABI.
pub(crate) fn key_is_field_vec(key: &str) -> bool {
    key == "vec<f64>" || key_is_scalar_vec(key)
}

pub(crate) fn key_is_scalar_vec(key: &str) -> bool {
    matches!(
        key,
        "vec<i64>" | "vec<bool>" | "vec<u64>" | "vec<usize>" | "vec<u32>" | "vec<i32>"
    )
}

/// A fixed-length array `[T; N]` argument borrowed as the read-only legacy array `[T]` of the same element,
/// for the duration of one internal call.
pub(crate) fn key_is_fixed_borrow(actual: &str, expected: &str) -> bool {
    let (a, e) = (GType::from_key(actual), GType::from_key(expected));
    e.is_array()
        && (e.args.is_empty() || e.array_elem() == Some(GType::f64()))
        && a.fixed_shape()
            .is_some_and(|(el, _)| Some(el.clone()) == e.array_elem())
}

pub(crate) fn key_is_vec_slice_arg(actual: &str, expected: &str) -> bool {
    matches!(
        (actual, expected),
        ("vec<i64>", "array") | ("vec<bool>", "array_bool")
    )
}

pub(crate) fn key_is_nested_collection_field(key: &str) -> bool {
    // R-6e-22b: a `Vec<Vec<T>>` field holds nested owned rows like a `Vec<String>` field
    if let Some(args) = key
        .strip_prefix("hashmap<")
        .and_then(|s| s.strip_suffix('>'))
    {
        let args = args.strip_suffix(",Fx").unwrap_or(args);
        return matches!(
            args.split_once(','),
            Some((
                "string" | "boxed_str" | "i64" | "bool" | "array_u16",
                "bool" | "i64"
            )) | Some(("string" | "boxed_str", "usize" | "u32"))
                | Some(("i64" | "bool", "f64"))
        );
    }
    matches!(
        key,
        "vec<string>"
            | "vec<boxed_str>"
            | "vec<option<string>>"
            | "vec<option<boxed_str>>"
            | "vec<vec<string>>"
            | "vec<vec<i64>>"
            | "vec<vec<bool>>"
    )
}

/// Collection types permitted as owned fields of non-generic declarations.
pub(crate) fn key_is_owned_field(key: &str, tt: &crate::typeinfo::TypeTable) -> bool {
    // R-6e-29: an `Option<String>` field owns its String like a String field
    // R-6e-31: an `Option<[i64]>` / `Option<Vec<i64>>` field owns its buffer the same way
    key_is_field_vec(key)
        || crate::llvmgen::host_vec_enum(tt, key).is_some()
        || matches!(
            key,
            "string" | "boxed_str" | "option<string>" | "option<boxed_str>"
        )
        || key_is_nested_collection_field(key)
        || GType::try_from_key(key).is_ok_and(|t| t.has_buffer_value())
}

// ---------- keys: the string form carried in the AST (ast.rs `Type = String`) ----------

/// Whether an AST type string is a structured (G3) key rather than a legacy plain name.
/// A tuple type `(T0, T1, ..)` is a synthetic non-generic struct with fields `0`, `1`, .. whose name encodes
/// the component type keys: `pruv_tup` then `_<len>_<escaped key>` per component (`_` -> `__`, `<` -> `_l`,
/// `>` -> `_r`, `,` -> `_c`), so the name is an identifier and decodes back to the components.
pub const TUPLE_PREFIX: &str = "Pruv__tup";
/// The name prefix of a fixed-length array type `[T; N]` (`@fixed:N<T>`).
pub const FIXED_PREFIX: &str = "@fixed:";
/// The storage cap of one fixed-length array, in bytes.
pub const FIXED_MAX_BYTES: u64 = 65536;
/// The name of a tuple literal whose type the checker has not resolved yet.
pub const TUPLE_PENDING: &str = "Pruv__tup";
/// Fixed arity cap of tuples (SPEC R-6s-1).
pub const TUPLE_MAX_ARITY: usize = 8;

pub fn tuple_name(comps: &[GType]) -> String {
    let mut s = TUPLE_PREFIX.to_string();
    for c in comps {
        let mut e = String::new();
        for ch in c.to_key().chars() {
            match ch {
                '_' => e.push_str("__"),
                '<' => e.push_str("_l"),
                '>' => e.push_str("_r"),
                ',' => e.push_str("_c"),
                o => e.push(o),
            }
        }
        s.push_str(&format!("_{}_{}", e.len(), e));
    }
    s
}

/// The component type keys of a tuple name (None for any other name, including TUPLE_PENDING).
pub fn tuple_components(name: &str) -> Option<Vec<String>> {
    let rest = name.strip_prefix(TUPLE_PREFIX)?;
    let b = rest.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < b.len() {
        if b[i] != b'_' {
            return None;
        }
        i += 1;
        let st = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let n: usize = rest.get(st..i)?.parse().ok()?;
        if i >= b.len() || b[i] != b'_' {
            return None;
        }
        i += 1;
        let enc = rest.get(i..i + n)?;
        i += n;
        let mut k = String::new();
        let mut it = enc.chars();
        while let Some(ch) = it.next() {
            if ch == '_' {
                match it.next()? {
                    '_' => k.push('_'),
                    'l' => k.push('<'),
                    'r' => k.push('>'),
                    'c' => k.push(','),
                    _ => return None,
                }
            } else {
                k.push(ch);
            }
        }
        out.push(k);
    }
    if out.len() < 2 {
        return None;
    }
    Some(out)
}

pub fn is_tuple_name(name: &str) -> bool {
    tuple_components(name).is_some()
}

pub fn is_g3_key(s: &str) -> bool {
    s.contains('<') || s.contains('\u{1}')
}

impl GType {
    /// The AST string of this type: the plain name for a legacy type (unchanged from before G3),
    /// `name<k0,k1>` for an application, `\u{1}owner\u{1}index\u{1}name` for a bound parameter.
    pub fn to_key(&self) -> String {
        if let Some(o) = &self.owner {
            return format!("\u{1}{}\u{1}{}\u{1}{}", o, self.index, self.name);
        }
        if self.args.is_empty() {
            return self.name.clone();
        }
        let inner = self
            .args
            .iter()
            .map(|a| a.to_key())
            .collect::<Vec<_>>()
            .join(",");
        format!("{}<{}>", self.name, inner)
    }

    /// Strict inverse of `to_key` (a legacy plain name parses to the legacy type).
    /// Err on trailing input, an unterminated argument list or parameter, and a bad parameter index.
    pub fn try_from_key(s: &str) -> Result<GType, String> {
        let b = s.as_bytes();
        let mut i = 0usize;
        let t = parse_key(b, &mut i, s)?;
        if i != b.len() {
            return Err(format!(
                "malformed type key {:?}: trailing input at byte {}",
                s, i
            ));
        }
        Ok(t)
    }

    /// `try_from_key` for keys produced by `to_key` (the AST only ever holds those); a malformed key is a bug.
    pub fn from_key(s: &str) -> GType {
        match GType::try_from_key(s) {
            Ok(t) => t,
            Err(e) => panic!("{}", e),
        }
    }
}

fn take_until(b: &[u8], i: &mut usize, stop: &dyn Fn(u8) -> bool) -> String {
    let start = *i;
    while *i < b.len() && !stop(b[*i]) {
        *i += 1;
    }
    String::from_utf8_lossy(&b[start..*i]).to_string()
}

/// Consumes the separator byte 1 of a parameter key.
fn expect_sep(b: &[u8], i: &mut usize, whole: &str) -> Result<(), String> {
    if *i < b.len() && b[*i] == 1 {
        *i += 1;
        Ok(())
    } else {
        Err(format!(
            "malformed type key {:?}: unterminated parameter at byte {}",
            whole, *i
        ))
    }
}

fn parse_key(b: &[u8], i: &mut usize, whole: &str) -> Result<GType, String> {
    // Closure signatures remain opaque until the first-order lowering pass.
    if [b"Fn(".as_slice(), b"FnMut(", b"FnOnce("]
        .iter()
        .any(|p| b[*i..].starts_with(p))
    {
        let start = *i;
        let mut depth = 0;
        while *i < b.len() {
            let ch = b[*i];
            *i += 1;
            if ch == b'(' {
                depth += 1;
            }
            if ch == b')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        if !b[*i..].starts_with(b"->") {
            return Err(format!("missing closure result in {whole}"));
        }
        *i += 2;
        parse_key(b, i, whole)?;
        return Ok(GType::new(&whole[start..*i], vec![]));
    }
    if *i < b.len() && b[*i] == 1 {
        *i += 1;
        let owner = take_until(b, i, &|c| c == 1);
        expect_sep(b, i, whole)?;
        let index_text = take_until(b, i, &|c| c == 1);
        let index: usize = match index_text.parse() {
            Ok(n) => n,
            Err(_) => {
                return Err(format!(
                    "malformed type key {:?}: bad parameter index {:?}",
                    whole, index_text
                ))
            }
        };
        expect_sep(b, i, whole)?;
        let name = take_until(b, i, &|c| c == b',' || c == b'>');
        return Ok(GType {
            name,
            args: Vec::new(),
            owner: Some(owner),
            index,
        });
    }
    let name = take_until(b, i, &|c| c == b'<' || c == b',' || c == b'>');
    let mut args = Vec::new();
    if *i < b.len() && b[*i] == b'<' {
        *i += 1;
        loop {
            args.push(parse_key(b, i, whole)?);
            if *i < b.len() && b[*i] == b',' {
                *i += 1;
                continue;
            }
            break;
        }
        if *i < b.len() && b[*i] == b'>' {
            *i += 1;
        } else {
            return Err(format!(
                "malformed type key {:?}: unterminated argument list at byte {}",
                whole, *i
            ));
        }
    }
    Ok(GType {
        name,
        args,
        owner: None,
        index: 0,
    })
}

// ---------- constructors ----------

/// A bound type parameter: identity is (owner, index); the name is for printing.
pub fn mk_param(owner: &str, index: usize, name: &str) -> GType {
    GType {
        name: name.to_string(),
        args: Vec::new(),
        owner: Some(owner.to_string()),
        index,
    }
}

pub fn mk_option(x: GType) -> GType {
    if x == GType::i64() {
        GType::option()
    } else {
        GType::new("option", vec![x])
    }
}

pub fn mk_result(x: GType) -> GType {
    if x == GType::i64() {
        GType::result()
    } else {
        GType::new("result", vec![x])
    }
}

pub fn mk_result_with_error(x: GType, e: GType) -> GType {
    if e == GType::i64() {
        mk_result(x)
    } else {
        GType::new("result", vec![x, e])
    }
}

pub fn mk_array(x: GType) -> GType {
    if x == GType::i64() {
        GType::array()
    } else if x == GType::u8() {
        GType::array_u8()
    } else if x == GType::u16() {
        GType::array_u16()
    } else if x == GType::bool() {
        GType::array_bool()
    } else {
        GType::new("array", vec![x])
    }
}

/// User struct/enum type applied to `args` (empty for a non-generic declaration).
pub fn mk_nominal(name: &str, args: Vec<GType>) -> GType {
    GType::new(name, args)
}

// ---------- owners, identity ----------

/// Wrong number of type arguments (or an undeclared name where a declaration is required).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeArityError(pub String);

impl fmt::Display for TypeArityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TypeArityError {}

/// Identity of a bound parameter: (declaration owner, index).
pub type ParamId = (String, usize);

/// Substitution mapping: parameter identity -> replacement type.
pub type Mapping = HashMap<ParamId, GType>;

/// Declaration lookup: `name -> Some((nparams, flat field types))`, or None when undeclared.
pub type Decls<'a> = &'a dyn Fn(&str) -> Option<(usize, Vec<GType>)>;

pub fn decl_owner(name: &str) -> String {
    format!("type:{}", name)
}

pub fn fn_owner(name: &str) -> String {
    format!("fn:{}", name)
}

/// Identity of a bound parameter; None when `ty` is not a parameter.
pub fn param_id(ty: &GType) -> Option<ParamId> {
    ty.owner.as_ref().map(|o| (o.clone(), ty.index))
}

// ---------- printing ----------

/// Source spelling: "Pair<i64, bool>", "[T]", "Option<bool>". Legacy types print as in the old dumps.
pub fn format_type(ty: &GType) -> String {
    if ty.is_const_arg() {
        return ty.name.trim_start_matches("@const:").to_string();
    }
    if ty.owner.is_some() {
        return ty.name.clone();
    }
    if ty.args.is_empty() {
        if let Some(ks) = tuple_components(&ty.name) {
            let parts: Vec<String> = ks
                .iter()
                .map(|k| format_type(&GType::from_key(k)))
                .collect();
            return format!("({})", parts.join(", "));
        }
        return crate::typeinfo::type_name(&ty.name);
    }
    if let Some((e, n)) = ty.fixed_shape() {
        return format!("[{}; {}]", format_type(e), format_type(&n));
    }
    let inner = ty
        .args
        .iter()
        .map(format_type)
        .collect::<Vec<_>>()
        .join(", ");
    match ty.name.as_str() {
        "@ref" => format!("ref {}", inner),
        "array" => format!("[{}]", inner),
        "option" => format!("Option<{}>", inner),
        "result" => format!("Result<{}>", inner),
        other => match collection_spelling(other) {
            Some(sp) => format!("{}<{}>", sp, inner), // G6
            None => format!("{}<{}>", other, inner),
        },
    }
}

// ---------- substitution, arity ----------

fn is_nominal(ty: &GType) -> bool {
    ty.is_user_type()
}

/// Substitution mapping for a declaration's parameters; TypeArityError on a count mismatch.
pub fn bind_args(owner: &str, nparams: usize, args: &[GType]) -> Result<Mapping, TypeArityError> {
    if args.len() != nparams {
        return Err(TypeArityError(format!(
            "{} expects {} type argument(s), got {}",
            owner,
            nparams,
            args.len()
        )));
    }
    Ok(args
        .iter()
        .enumerate()
        .map(|(i, a)| ((owner.to_string(), i), a.clone()))
        .collect())
}

/// Simultaneous substitution. Parameters carry declaration identity, so equal parameter names of different
/// declarations never collide, and replacements are not re-substituted.
pub fn substitute(ty: &GType, mapping: &Mapping) -> GType {
    if let Some(o) = &ty.owner {
        return match mapping.get(&(o.clone(), ty.index)) {
            Some(r) => r.clone(),
            None => ty.clone(),
        };
    }
    if ty.args.is_empty() {
        return ty.clone();
    }
    let mut args: Vec<GType> = ty.args.iter().map(|a| substitute(a, mapping)).collect();
    match ty.name.as_str() {
        "@fixed:param" => {
            let len = args.pop().unwrap();
            GType::fixed_with_len(args.pop().unwrap(), len)
        }
        "array" => mk_array(args.swap_remove(0)),
        "option" => mk_option(args.swap_remove(0)),
        "result" if args.len() == 2 => {
            let e = args.pop().unwrap();
            mk_result_with_error(args.pop().unwrap(), e)
        }
        "result" if args.len() == 1 => mk_result(args.swap_remove(0)),
        other => mk_nominal(other, args),
    }
}

/// Err if any Option/Result/array/nominal application inside `ty` has the wrong argument count.
/// Nominal names unknown to `decls` are skipped (the checker reports them).
pub fn check_arity(ty: &GType, decls: Decls) -> Result<(), TypeArityError> {
    if ty.owner.is_none()
        && !ty.args.is_empty()
        && matches!(ty.name.as_str(), "option" | "array")
        && ty.args.len() != 1
    {
        return Err(TypeArityError(format!(
            "{} expects 1 type argument, got {}",
            ty.name,
            ty.args.len()
        )));
    }
    if ty.owner.is_none() && ty.name == "result" && ty.args.len() > 2 {
        return Err(TypeArityError(format!(
            "result expects 1 or 2 type arguments, got {}",
            ty.args.len()
        )));
    }
    // G6: Vec<T>, HashMap<K, V>, String
    if ty.owner.is_none() {
        if let Some(want) = collection_arity(&ty.name) {
            if ty.args.len() != want && !ty.is_fx_map() {
                return Err(TypeArityError(format!(
                    "{} expects {} type argument(s), got {}",
                    collection_spelling(&ty.name).unwrap_or(""),
                    want,
                    ty.args.len()
                )));
            }
        }
    }
    if is_nominal(ty) {
        if let Some((n, _)) = decls(&ty.name) {
            if n != ty.args.len() {
                return Err(TypeArityError(format!(
                    "{} expects {} type argument(s), got {}",
                    ty.name,
                    n,
                    ty.args.len()
                )));
            }
        }
    }
    for a in &ty.args[..ty.args.len() - usize::from(ty.is_fx_map())] {
        check_arity(a, decls)?;
    }
    Ok(())
}

/// Field types of a nominal application with its arguments substituted.
/// Err on an arity mismatch, or when the declaration is unknown.
pub fn nominal_fields(ty: &GType, decls: Decls) -> Result<Vec<GType>, TypeArityError> {
    let (nparams, fields) = match decls(&ty.name) {
        Some(d) => d,
        None => return Err(TypeArityError(format!("unknown declaration {}", ty.name))),
    };
    let m = bind_args(&decl_owner(&ty.name), nparams, &ty.args)?;
    Ok(fields.iter().map(|f| substitute(f, &m)).collect())
}

// ---------- admissibility ----------

// D<A..> is a value iff every argument is a value and D is a value declaration. Type parameters range over
// values, so checking the declared fields once with the parameters left abstract is equivalent to checking the
// substituted fields, and it is linear: Box<Box<i64>> passes, Grow<T> { g: Grow<Option<T>> } is a cycle.
fn is_value_seen(ty: &GType, decls: Decls, seen: &[String]) -> bool {
    // f64 is a copied scalar value like i64
    if ty.int_width().is_some()
        || *ty == GType::bool()
        || ty.owner.is_some()
        || (ty.name == "f64" && ty.args.is_empty())
    {
        return true;
    }
    if ty.view_payload().is_some() {
        return true;
    }
    if ty.args.iter().any(|a| {
        a.int_width()
            .is_some_and(|w| crate::intwidth::is_narrow(w.name))
    }) {
        return false;
    }
    if ty.name == "option" || ty.name == "result" {
        return ty.args.iter().all(|a| is_value_seen(a, decls, seen));
    }
    if !is_nominal(ty) {
        return false;
    }
    let fields = match decls(&ty.name) {
        Some((n, fields)) if n == ty.args.len() => fields,
        _ => return false,
    };
    if !ty.args.iter().all(|a| is_value_seen(a, decls, seen)) {
        return false;
    }
    // every declared field of the declaration is a value; reaching it again through its own fields is a cycle
    if seen.contains(&ty.name) {
        return false;
    }
    let mut inner: Vec<String> = seen.to_vec();
    inner.push(ty.name.clone());
    fields.iter().all(|f| is_value_seen(f, decls, &inner))
}

/// Admissible value (G3_SPEC 3.1): scalar integers, bool, Option<V>, Result<V>, D<V..> whose substituted fields are
/// values, or a type parameter (it ranges over values). Not arrays, str or unit.
pub fn is_value(ty: &GType, decls: Decls) -> bool {
    is_value_seen(ty, decls, &[])
}

/// Element (G3_SPEC 3.2): exactly i64, bool, or a parameter whose identity is in `element_params`.
pub fn is_element(ty: &GType, element_params: &[ParamId]) -> bool {
    if *ty == GType::i64() || *ty == GType::bool() {
        return true;
    }
    match param_id(ty) {
        Some(id) => element_params.contains(&id),
        None => false,
    }
}

/// Names of nominal declarations referenced anywhere inside `ty` (nested args included),
/// in first-occurrence (pre-order) order, without duplicates.
pub fn dependencies(ty: &GType) -> Vec<String> {
    fn walk(t: &GType, out: &mut Vec<String>) {
        if is_nominal(t) && !out.contains(&t.name) {
            out.push(t.name.clone());
        }
        for a in &t.args[..t.args.len() - usize::from(t.is_fx_map())] {
            walk(a, out);
        }
    }
    let mut out = Vec::new();
    walk(ty, &mut out);
    out
}

// ---------- canonical encoding, stems ----------

/// Canonical specialization encoding (G3_SPEC 5.2); only concrete value types are encodable (Err otherwise).
pub fn encode(ty: &GType) -> Result<String, String> {
    if let Some(n) = ty.const_value() {
        return Ok(format!("k{}", n));
    }
    if ty.owner.is_none() && ty.name == "boxed_str" && ty.args.is_empty() {
        return Ok(ty.name.clone());
    }
    if *ty == GType::i64() {
        return Ok("i".to_string());
    }
    if *ty == GType::bool() {
        return Ok("b".to_string());
    }
    // f64 as a type argument
    if ty.owner.is_none() && ty.name == "f64" && ty.args.is_empty() {
        return Ok("d".to_string());
    }
    // R-6p-23: a wide integer type argument (`Vec<usize>`, `Option<u64>`): `w` + the width name
    if ty.owner.is_none() && ty.args.is_empty() && crate::intwidth::is_wide_arg(&ty.name) {
        return Ok(format!("w{}", ty.name));
    }
    if ty.owner.is_none() && (ty.name == "option" || ty.name == "result") {
        let prefix = if ty.name == "option" { "o" } else { "r" };
        let inner = match ty.args.first() {
            Some(a) => encode(a)?,
            None => "i".to_string(),
        };
        if let Some(e) = ty.result_error() {
            return Ok(format!("e{}{}", inner, encode(e)?));
        }
        return Ok(format!("{}{}", prefix, inner));
    }
    // R-6e-22b: the row type of `Vec<Vec<T>>` as a catalog type argument (`vec_get::<Vec<String>>`)
    if ty.owner.is_none() && ty.name == "vec" && ty.args.len() == 1 {
        let e = &ty.args[0];
        return Ok(if e.to_key() == "string" {
            "vstring".to_string()
        } else {
            format!("v{}", encode(e)?)
        });
    }
    if is_nominal(ty) {
        let mut s = format!("n{}_{}_{}", ty.name.len(), ty.name, ty.args.len());
        for a in &ty.args {
            s.push('_');
            s.push_str(&encode(a)?);
        }
        return Ok(s);
    }
    Err(format!(
        "type {} has no specialization encoding",
        format_type(ty)
    ))
}

fn stem(kind: &str, name: &str, args: &[GType]) -> Result<String, String> {
    let mut s = format!("pruv_g3_{}_{}_{}_{}", kind, name.len(), name, args.len());
    for a in args {
        s.push('_');
        s.push_str(&encode(a)?);
    }
    Ok(s)
}

/// `pruv_g3_f_<len>_<name>_<arity>_<encoded args>` (no trailing part when the arity is 0).
pub fn spec_fn_stem(name: &str, args: &[GType]) -> Result<String, String> {
    stem("f", name, args)
}

/// `pruv_g3_t_<len>_<name>_<arity>_<encoded args>`.
pub fn spec_type_stem(name: &str, args: &[GType]) -> Result<String, String> {
    stem("t", name, args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // struct Pair<T, U> { a: T, b: U }; enum Choice<T> { Left(T), Right(i64) }; struct Wrap<T> { p: Pair<T, T> }
    // struct Point { x: i64 }; struct Bad { a: [i64] }; struct Cyc<T> { c: Cyc<T> }; struct Arr<T> { xs: [T] }
    fn p(decl: &str, i: usize, name: &str) -> GType {
        mk_param(&decl_owner(decl), i, name)
    }

    fn decls(n: &str) -> Option<(usize, Vec<GType>)> {
        match n {
            "Pair" => Some((2, vec![p("Pair", 0, "T"), p("Pair", 1, "U")])),
            "Choice" => Some((1, vec![p("Choice", 0, "T"), GType::i64()])),
            "Wrap" => {
                let wt = p("Wrap", 0, "T");
                Some((1, vec![mk_nominal("Pair", vec![wt.clone(), wt])]))
            }
            "Point" => Some((0, vec![GType::i64()])),
            "Bad" => Some((0, vec![GType::array()])),
            "Cyc" => Some((1, vec![mk_nominal("Cyc", vec![p("Cyc", 0, "T")])])),
            "Arr" => Some((1, vec![mk_array(p("Arr", 0, "T"))])),
            "Box" => Some((1, vec![p("Box", 0, "T")])),
            "Grow" => Some((
                1,
                vec![mk_nominal("Grow", vec![mk_option(p("Grow", 0, "T"))])],
            )),
            _ => None,
        }
    }

    fn ft() -> GType {
        mk_param(&fn_owner("f"), 0, "T")
    }
    fn gt() -> GType {
        mk_param(&fn_owner("g"), 0, "T")
    }
    fn point() -> GType {
        mk_nominal("Point", vec![])
    }
    fn nom(name: &str, args: Vec<GType>) -> GType {
        mk_nominal(name, args)
    }
    fn map1(k: &GType, v: GType) -> Mapping {
        let mut m = Mapping::new();
        m.insert(param_id(k).unwrap(), v);
        m
    }
    fn hash_of(t: &GType) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        let mut h = DefaultHasher::new();
        t.hash(&mut h);
        h.finish()
    }

    #[test]
    fn legacy_constants_unchanged() {
        assert_eq!(GType::i64().name, "i64");
        assert!(GType::i64().args.is_empty());
        assert_eq!(GType::new("array", vec![]), GType::array());
        assert_eq!(
            hash_of(&GType::new("option", vec![])),
            hash_of(&GType::option())
        );
        assert_eq!(point(), GType::new("Point", vec![]));
    }

    #[test]
    fn option_i64_normalizes() {
        assert_eq!(mk_option(GType::i64()), GType::option());
    }

    #[test]
    fn result_i64_normalizes() {
        assert_eq!(mk_result(GType::i64()), GType::result());
    }

    #[test]
    fn arrays_normalize() {
        assert_eq!(mk_array(GType::i64()), GType::array());
        assert_eq!(mk_array(GType::u8()), GType::array_u8());
        assert_eq!(mk_array(GType::bool()), GType::array_bool());
    }

    #[test]
    fn option_bool_is_structured() {
        let t = mk_option(GType::bool());
        assert_ne!(t, GType::option());
        assert_eq!(t.args, vec![GType::bool()]);
        assert_eq!(t, mk_option(GType::bool()));
        assert_eq!(hash_of(&t), hash_of(&mk_option(GType::bool())));
    }

    #[test]
    fn legacy_dump_strings() {
        let tys = [
            GType::i64(),
            GType::bool(),
            GType::unit(),
            GType::array(),
            GType::option(),
            GType::result(),
            GType::array_u8(),
            GType::array_bool(),
            GType::str(),
            point(),
        ];
        let got: Vec<String> = tys.iter().map(format_type).collect();
        assert_eq!(
            got,
            [
                "i64",
                "bool",
                "()",
                "[i64]",
                "Option<i64>",
                "Result<i64>",
                "[u8]",
                "[bool]",
                "str",
                "Point"
            ]
        );
    }

    #[test]
    fn format_structured() {
        assert_eq!(
            format_type(&nom("Pair", vec![GType::i64(), GType::bool()])),
            "Pair<i64, bool>"
        );
        assert_eq!(format_type(&mk_array(ft())), "[T]");
        assert_eq!(format_type(&mk_option(GType::bool())), "Option<bool>");
        assert_eq!(format_type(&mk_result(p("Pair", 0, "T"))), "Result<T>");
        assert_eq!(
            format_type(&nom("Choice", vec![mk_option(GType::bool())])),
            "Choice<Option<bool>>"
        );
    }

    #[test]
    fn substitute_param_case() {
        assert_eq!(
            substitute(&ft(), &map1(&ft(), GType::bool())),
            GType::bool()
        );
    }

    #[test]
    fn substitute_through_args() {
        let t = nom("Pair", vec![ft(), mk_array(ft())]);
        assert_eq!(
            substitute(&t, &map1(&ft(), GType::i64())),
            nom("Pair", vec![GType::i64(), GType::array()])
        );
    }

    #[test]
    fn substitute_normalizes_legacy() {
        assert_eq!(
            substitute(&mk_option(ft()), &map1(&ft(), GType::i64())),
            GType::option()
        );
        assert_eq!(
            substitute(&mk_result(ft()), &map1(&ft(), GType::i64())),
            GType::result()
        );
        assert_eq!(
            substitute(&mk_array(ft()), &map1(&ft(), GType::u8())),
            GType::array_u8()
        );
    }

    #[test]
    fn capture_avoidance_same_name() {
        // f's T and g's T are both printed "T" but have different identity
        let t = nom("Pair", vec![ft(), gt()]);
        let out = substitute(&t, &map1(&ft(), GType::i64()));
        assert_ne!(ft(), gt());
        assert_eq!(out, nom("Pair", vec![GType::i64(), gt()]));
    }

    #[test]
    fn capture_avoidance_simultaneous() {
        // T := (g's T) is not re-substituted by g's T := bool
        let t = nom("Pair", vec![ft(), gt()]);
        let mut m = Mapping::new();
        m.insert(param_id(&ft()).unwrap(), gt());
        m.insert(param_id(&gt()).unwrap(), GType::bool());
        assert_eq!(substitute(&t, &m), nom("Pair", vec![gt(), GType::bool()]));
    }

    #[test]
    fn unmapped_param_kept() {
        let pt = p("Pair", 0, "T");
        assert_eq!(substitute(&pt, &map1(&p("Pair", 1, "U"), GType::i64())), pt);
    }

    #[test]
    fn same_name_two_declarations_distinct() {
        assert_ne!(p("Pair", 0, "T"), p("Choice", 0, "T"));
        assert_ne!(p("Pair", 0, "T"), p("Pair", 1, "T"));
        let set: HashSet<GType> = [p("Pair", 0, "T"), p("Choice", 0, "T"), p("Pair", 0, "T")]
            .into_iter()
            .collect();
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn repeated_parameter() {
        let pt = p("Pair", 0, "T");
        let m = bind_args(&decl_owner("Pair"), 2, &[GType::bool(), GType::bool()]).unwrap();
        assert_eq!(
            substitute(
                &nom("Pair", vec![pt.clone(), pt.clone()]),
                &map1(&pt, GType::i64())
            ),
            nom("Pair", vec![GType::i64(), GType::i64()])
        );
        assert_eq!(
            nominal_fields(&nom("Pair", vec![GType::bool(), GType::bool()]), &decls).unwrap(),
            vec![GType::bool(), GType::bool()]
        );
        assert_eq!(m[&(decl_owner("Pair"), 1)], GType::bool());
    }

    #[test]
    fn nested_application_fields() {
        let t = nom("Wrap", vec![mk_option(GType::bool())]);
        assert_eq!(
            nominal_fields(&t, &decls).unwrap(),
            vec![nom(
                "Pair",
                vec![mk_option(GType::bool()), mk_option(GType::bool())]
            )]
        );
    }

    #[test]
    fn nested_substitution() {
        let t = nom("Choice", vec![nom("Pair", vec![ft(), mk_option(ft())])]);
        let out = substitute(&t, &map1(&ft(), GType::bool()));
        assert_eq!(
            out,
            nom(
                "Choice",
                vec![nom("Pair", vec![GType::bool(), mk_option(GType::bool())])]
            )
        );
    }

    #[test]
    fn arity_errors() {
        assert!(bind_args(&decl_owner("Pair"), 2, &[GType::i64()]).is_err());
        assert!(check_arity(&nom("Pair", vec![GType::i64()]), &decls).is_err());
        assert!(check_arity(&nom("Point", vec![GType::i64()]), &decls).is_err());
        assert!(check_arity(&mk_option(nom("Choice", vec![])), &decls).is_err());
        assert!(check_arity(
            &GType::new("option", vec![GType::i64(), GType::bool()]),
            &decls
        )
        .is_err());
        assert!(check_arity(&nom("Pair", vec![GType::i64(), GType::bool()]), &decls).is_ok());
        assert_eq!(
            bind_args(&decl_owner("Pair"), 2, &[GType::i64()])
                .unwrap_err()
                .to_string(),
            "type:Pair expects 2 type argument(s), got 1"
        );
    }

    #[test]
    fn admissible_scalars_and_builtins() {
        assert!(is_value(&GType::i64(), &decls));
        assert!(is_value(&GType::u8(), &decls));
        assert!(is_value(&GType::new("u16", Vec::new()), &decls));
        assert!(is_value(&GType::bool(), &decls));
        assert!(is_value(&GType::option(), &decls));
        assert!(is_value(&GType::result(), &decls));
        assert!(is_value(&mk_option(GType::bool()), &decls));
        assert!(is_value(&mk_result(mk_option(GType::bool())), &decls));
    }

    #[test]
    fn inadmissible_types() {
        let tys = [
            GType::array(),
            GType::array_u8(),
            GType::array_bool(),
            GType::str(),
            GType::unit(),
            mk_option(GType::u8()),
            mk_option(GType::array()),
            mk_option(GType::str()),
        ];
        assert!(!tys.iter().any(|t| is_value(t, &decls)));
    }

    #[test]
    fn admissible_nominal() {
        assert!(is_value(&point(), &decls));
        assert!(is_value(
            &nom("Pair", vec![GType::i64(), mk_option(GType::bool())]),
            &decls
        ));
        assert!(is_value(&nom("Wrap", vec![GType::bool()]), &decls));
        assert!(is_value(&ft(), &decls));
    }

    #[test]
    fn inadmissible_nominal() {
        assert!(!is_value(&nom("Bad", vec![]), &decls)); // field is an array
        assert!(!is_value(
            &nom("Pair", vec![GType::i64(), GType::str()]),
            &decls
        )); // array-like argument
        assert!(!is_value(&nom("Arr", vec![GType::i64()]), &decls)); // substituted field is [i64]
        assert!(!is_value(&nom("Pair", vec![GType::i64()]), &decls)); // wrong arity
        assert!(!is_value(&nom("Nope", vec![]), &decls)); // unknown declaration
        assert!(!is_value(&nom("Cyc", vec![GType::i64()]), &decls)); // cycle guard
    }

    #[test]
    fn key_round_trip_and_strict() {
        let tys = [
            GType::i64(),
            GType::array(),
            point(),
            mk_option(GType::bool()),
            nom("Pair", vec![GType::i64(), mk_option(GType::bool())]),
            nom("Choice", vec![nom("Pair", vec![ft(), mk_array(ft())])]),
            p("Pair", 1, "U"),
        ];
        for t in &tys {
            let k = t.to_key();
            let back = GType::try_from_key(&k).unwrap();
            assert_eq!(&back, t);
            assert_eq!(back.to_key(), k);
            assert_eq!(GType::from_key(&k), *t);
        }
        assert_eq!(
            GType::try_from_key(&p("Pair", 1, "U").to_key())
                .unwrap()
                .name,
            "U"
        );
        assert!(GType::try_from_key("Pair<i64>x").is_err()); // trailing input
        assert!(GType::try_from_key("i64,bool").is_err());
        assert!(GType::try_from_key("i64>").is_err());
        assert!(GType::try_from_key("Pair<i64").is_err()); // unterminated list
        assert!(GType::try_from_key("\u{1}type:Pair\u{1}x\u{1}T").is_err()); // bad index
        assert!(GType::try_from_key("\u{1}type:Pair\u{1}-1\u{1}T").is_err());
        assert!(GType::try_from_key("\u{1}type:Pair\u{1}0").is_err()); // unterminated parameter
        assert!(GType::try_from_key("\u{1}type:Pair").is_err());
    }

    #[test]
    fn nested_same_declaration_is_value() {
        // struct Box<T> { value: T }; struct Grow<T> { g: Grow<Option<T>> }
        let b1 = nom("Box", vec![GType::i64()]);
        assert!(is_value(&nom("Box", vec![b1.clone()]), &decls));
        assert!(is_value(
            &nom(
                "Box",
                vec![nom("Box", vec![nom("Box", vec![GType::bool()])])]
            ),
            &decls
        ));
        assert!(!is_value(&nom("Grow", vec![GType::i64()]), &decls)); // grows forever: depth cap
    }

    #[test]
    fn admissible_with_closure_decls() {
        let table: HashMap<String, (usize, Vec<GType>)> = ["Pair"]
            .iter()
            .map(|n| (n.to_string(), decls(n).unwrap()))
            .collect();
        let f = |n: &str| table.get(n).cloned();
        assert!(is_value(
            &nom("Pair", vec![GType::i64(), GType::bool()]),
            &f
        ));
    }

    #[test]
    fn element_check() {
        let ep = vec![param_id(&ft()).unwrap()];
        assert!(is_element(&GType::i64(), &[]));
        assert!(is_element(&GType::bool(), &[]));
        assert!(is_element(&ft(), &ep));
        assert!(!is_element(&ft(), &[]));
        assert!(!is_element(&gt(), &ep));
        assert!(!is_element(&point(), &[]));
        assert!(!is_element(&GType::u8(), &[]));
        assert!(!is_element(&mk_option(GType::i64()), &[]));
        assert!(!is_element(&GType::array(), &[]));
    }

    #[test]
    fn dependencies_nested() {
        let t = nom(
            "Pair",
            vec![
                mk_option(point()),
                nom("Choice", vec![nom("Pair", vec![GType::i64(), point()])]),
            ],
        );
        assert_eq!(dependencies(&t), ["Pair", "Point", "Choice"]);
        assert!(dependencies(&mk_array(GType::i64())).is_empty());
        assert!(dependencies(&mk_array(ft())).is_empty());
        assert_eq!(
            dependencies(&mk_result(nom("Wrap", vec![GType::bool()]))),
            ["Wrap"]
        );
    }

    #[test]
    fn encode_scalars_and_builtins() {
        assert_eq!(encode(&GType::i64()).unwrap(), "i");
        assert_eq!(encode(&GType::bool()).unwrap(), "b");
        assert_eq!(encode(&mk_option(GType::bool())).unwrap(), "ob");
        assert_eq!(encode(&mk_result(mk_option(GType::i64()))).unwrap(), "roi");
        assert_eq!(encode(&GType::option()).unwrap(), "oi");
        assert_eq!(encode(&GType::result()).unwrap(), "ri");
    }

    #[test]
    fn encode_nominal() {
        assert_eq!(encode(&point()).unwrap(), "n5_Point_0");
        assert_eq!(
            encode(&nom("Pair", vec![GType::i64(), GType::bool()])).unwrap(),
            "n4_Pair_2_i_b"
        );
        assert_eq!(
            encode(&nom(
                "Choice",
                vec![nom("Pair", vec![GType::bool(), mk_option(GType::i64())])]
            ))
            .unwrap(),
            "n6_Choice_1_n4_Pair_2_b_oi"
        );
    }

    #[test]
    fn encode_name_with_underscore_and_utf8() {
        assert_eq!(
            encode(&nom("A_b", vec![GType::i64()])).unwrap(),
            "n3_A_b_1_i"
        );
        assert_eq!(encode(&nom("é", vec![])).unwrap(), "n2_é_0");
    }

    #[test]
    fn encode_rejects_non_values() {
        assert!(encode(&ft()).is_err());
        assert!(encode(&GType::array()).is_err());
        assert!(encode(&mk_option(GType::str())).is_err());
    }

    #[test]
    fn stem_examples() {
        assert_eq!(
            spec_fn_stem("identity", &[GType::i64()]).unwrap(),
            "pruv_g3_f_8_identity_1_i"
        );
        assert_eq!(
            spec_type_stem("Pair", &[GType::i64(), GType::bool()]).unwrap(),
            "pruv_g3_t_4_Pair_2_i_b"
        );
        assert_eq!(spec_fn_stem("f", &[]).unwrap(), "pruv_g3_f_1_f_0");
    }

    #[test]
    fn legacy_helpers_still_work() {
        assert!(GType::array_u8().is_array());
        assert_eq!(GType::array().array_elem(), Some(GType::i64()));
        assert_eq!(GType::array_bool().array_elem(), Some(GType::bool()));
        assert_eq!(GType::array_of(&GType::u8()), Some(GType::array_u8()));
        assert!(GType::array_u16().is_array());
        assert_eq!(GType::array_of(&GType::u16()), Some(GType::array_u16()));
        assert_eq!(GType::array_u16().array_elem(), Some(GType::u16()));
        assert_eq!(mk_array(GType::u16()), GType::array_u16());
        assert!(!GType::option().is_user_type());
        assert!(point().is_user_type());
        assert!(!ft().is_user_type());
        assert_eq!(mk_array(ft()).array_elem(), Some(ft()));
        assert!(mk_array(ft()).is_array());
    }
}

/// R-6e-5b: the bare `Fx` hasher marker (no owner, no type arguments).
pub fn is_fx_marker(t: &GType) -> bool {
    t.owner.is_none() && t.name == "Fx" && t.args.is_empty()
}
