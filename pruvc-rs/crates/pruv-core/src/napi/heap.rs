// R-7-9d: a native state tells V8 how much native memory it keeps. The estimate
// is a trait inside the implementation module, where every field is visible.
use crate::ast::{FieldDecl, Program, TypeDecl};
use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

const HEAP: &str = r#"
// An estimate of the bytes a value owns outside itself. A container reads at
// most eight entries and one estimate at most 256 values, so the cost of an
// estimate does not grow with the state.
#[allow(unused, clippy::all)]
pub mod pruv_heap {
    use ::std::mem::size_of;

    pub trait Heap {
        // Nothing to read: the containing buffer is the whole size.
        const FLAT: bool = false;
        fn heap(&self, budget: &mut u32) -> usize;
    }

    pub fn bytes<T: Heap>(value: &T) -> usize {
        let mut budget = 256;
        value.heap(&mut budget)
    }

    // A buffer whose elements are not read.
    pub fn buffer<T>(v: &::std::vec::Vec<T>) -> usize {
        v.capacity().saturating_mul(size_of::<T>())
    }

    // The elements read, plus their median for each element not read, so that a
    // few big ones do not stand for the others. Each
    // element gets its own share of the budget: a deep one cannot leave the
    // others unread, and nesting does not multiply what little was read.
    fn each<'a, T: Heap + 'a>(len: usize, mut items: impl ::std::iter::Iterator<Item = &'a T>, budget: &mut u32) -> usize {
        if T::FLAT { return 0; }
        let planned = len.min(8).min(*budget as usize);
        let (mut read, mut seen) = ([0usize; 8], 0usize);
        while seen < planned {
            let ::std::option::Option::Some(item) = items.next() else { break };
            let share = *budget / (planned - seen) as u32;
            let mut own = share - 1;
            read[seen] = item.heap(&mut own);
            *budget -= share - own;
            seen += 1;
        }
        let read = &mut read[..seen];
        read.sort_unstable();
        let sum = read.iter().fold(0usize, |all, held| all.saturating_add(*held));
        // One element says nothing about the rest.
        if seen < 2 { return sum; }
        sum.saturating_add(read[(seen - 1) / 2].saturating_mul(len - seen))
    }

    // A field with fields after it takes at most half of what is left, so that
    // they are still read.
    fn half<T: Heap>(value: &T, budget: &mut u32) -> usize {
        let kept = *budget / 2;
        let mut own = *budget - kept;
        let held = value.heap(&mut own);
        *budget = kept + own;
        held
    }

    // Finding the entries of a nearly empty table would walk the whole table.
    fn dense(len: usize, capacity: usize) -> bool {
        capacity <= 64 || len >= capacity / 8
    }

    macro_rules! flat {
        ($($t:ty)*) => { $(impl Heap for $t {
            const FLAT: bool = true;
            fn heap(&self, _: &mut u32) -> usize { 0 }
        })* };
    }
    flat!(() i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char);

    impl<'a, T: ?::std::marker::Sized> Heap for &'a T {
        const FLAT: bool = true;
        fn heap(&self, _: &mut u32) -> usize { 0 }
    }
    impl Heap for ::std::string::String {
        fn heap(&self, _: &mut u32) -> usize { self.capacity() }
    }
    impl Heap for ::std::boxed::Box<str> {
        fn heap(&self, _: &mut u32) -> usize { self.len() }
    }
    impl<T: Heap> Heap for ::std::boxed::Box<T> {
        fn heap(&self, budget: &mut u32) -> usize {
            if *budget == 0 { return size_of::<T>(); }
            *budget -= 1;
            size_of::<T>().saturating_add((**self).heap(budget))
        }
    }
    impl<T: Heap> Heap for ::std::vec::Vec<T> {
        fn heap(&self, budget: &mut u32) -> usize {
            let step = (self.len() / 8).max(1);
            buffer(self).saturating_add(each(self.len(), self.iter().step_by(step), budget))
        }
    }
    impl<T: Heap> Heap for ::std::collections::VecDeque<T> {
        fn heap(&self, budget: &mut u32) -> usize {
            let step = (self.len() / 8).max(1);
            self.capacity().saturating_mul(size_of::<T>())
                .saturating_add(each(self.len(), self.iter().step_by(step), budget))
        }
    }
    // A hash table keeps one control byte per slot and fills at most 7/8. Its
    // capacity leaves out slots of removed entries, so after many removals the
    // figure is low.
    fn table(capacity: usize, slot: usize) -> usize {
        (capacity + capacity / 7).saturating_mul(slot + 1)
    }
    impl<K: Heap, V: Heap, S> Heap for ::std::collections::HashMap<K, V, S> {
        fn heap(&self, budget: &mut u32) -> usize {
            let mut held = table(self.capacity(), size_of::<(K, V)>());
            if dense(self.len(), self.capacity()) {
                held = held.saturating_add(each(self.len(), self.keys(), budget));
                held = held.saturating_add(each(self.len(), self.values(), budget));
            }
            held
        }
    }
    impl<T: Heap, S> Heap for ::std::collections::HashSet<T, S> {
        fn heap(&self, budget: &mut u32) -> usize {
            let mut held = table(self.capacity(), size_of::<T>());
            if dense(self.len(), self.capacity()) {
                held = held.saturating_add(each(self.len(), self.iter(), budget));
            }
            held
        }
    }
    impl<T: Heap> Heap for ::std::option::Option<T> {
        const FLAT: bool = T::FLAT;
        fn heap(&self, budget: &mut u32) -> usize {
            self.as_ref().map_or(0, |value| value.heap(budget))
        }
    }
    impl<T: Heap, E: Heap> Heap for ::std::result::Result<T, E> {
        const FLAT: bool = T::FLAT && E::FLAT;
        fn heap(&self, budget: &mut u32) -> usize {
            match self { Ok(value) => value.heap(budget), Err(error) => error.heap(budget) }
        }
    }
    impl<T: Heap, const N: usize> Heap for [T; N] {
        const FLAT: bool = T::FLAT;
        fn heap(&self, budget: &mut u32) -> usize { each(N, self.iter(), budget) }
    }
    macro_rules! tuple {
        ($($t:ident $i:tt),+) => {
            impl<$($t: Heap),+> Heap for ($($t,)+) {
                const FLAT: bool = $($t::FLAT)&&+;
                fn heap(&self, budget: &mut u32) -> usize { 0usize$(.saturating_add(self.$i.heap(budget)))+ }
            }
        };
    }
    tuple!(A 0);
    tuple!(A 0, B 1);
    tuple!(A 0, B 1, C 2);
    tuple!(A 0, B 1, C 2, D 3);
    tuple!(A 0, B 1, C 2, D 3, E 4);
    tuple!(A 0, B 1, C 2, D 3, E 4, F 5);
    tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
    tuple!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
"#;

// The words a Rust type of owned Pruv data is spelled with, apart from the
// program's own types.
const STD: &[&str] = &[
    "std",
    "vec",
    "Vec",
    "collections",
    "VecDeque",
    "HashMap",
    "HashSet",
    "hash",
    "BuildHasherDefault",
    "pruv_FxHasher",
    "option",
    "Option",
    "result",
    "Result",
    "boxed",
    "Box",
    "string",
    "String",
    "str",
    "static",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "isize",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "usize",
    "f32",
    "f64",
    "bool",
    "char",
];

// A declaration the estimate can read: owned Pruv data. A host type, a handle
// and a borrowing type are counted by the buffer that holds them, if any.
fn readable<'a>(program: &'a Program, name: &str) -> Option<&'a TypeDecl> {
    let decl = program.types.iter().find(|d| d.name() == name)?;
    let owned = match decl {
        TypeDecl::Struct(s) => s.host.is_none() && !s.is_handle(),
        TypeDecl::Enum(_) => true,
    };
    (owned && !crate::borrowed::borrowing_decl(decl)).then_some(decl)
}

// The estimate of one field, and the program types it reads.
fn field_bytes<'a>(
    program: &'a Program,
    field: &FieldDecl,
    value: &str,
    reads: &mut Vec<&'a str>,
) -> Option<String> {
    let spelled = crate::emit_common::rty(&field.ty, false);
    let mut used = Vec::new();
    let known = spelled
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| word.starts_with(|c: char| !c.is_ascii_digit()))
        // A declaration of the program may reuse a standard name.
        .all(|word| match program.types.iter().any(|d| d.name() == word) {
            true => readable(program, word)
                .map(|decl| used.push(decl.name()))
                .is_some(),
            false => STD.contains(&word),
        })
        // The tuple impls stop at eight components.
        && !(spelled.contains('(') && spelled.matches(',').count() > 7);
    if known {
        reads.extend(used);
        Some(format!("Heap::heap({value}, budget)"))
    } else if spelled.starts_with("::std::vec::Vec<") {
        Some(format!("buffer({value})"))
    } else {
        None
    }
}

fn sum(parts: &[String]) -> String {
    parts
        .iter()
        .enumerate()
        .fold("0usize".into(), |all, (i, part)| {
            let part = match part.strip_prefix("Heap::heap(") {
                Some(rest) if i + 1 < parts.len() => format!("half({rest}"),
                _ => part.clone(),
            };
            format!("{all}.saturating_add({part})")
        })
}

/// Adds the module the state runtime measures with, beside the types, which may
/// be private to the implementation module.
pub(crate) fn append<A, B>(
    text: String,
    program: &Program,
    napi: Option<(A, &[String], B)>,
) -> String {
    match napi {
        Some((_, states, _)) => text + &module(program, states),
        None => text,
    }
}

// An impl for each state and every type it owns.
fn module(program: &Program, states: &[String]) -> String {
    // An unknown --napi-state name is reported by the glue.
    let roots = super::select_states(program, states).unwrap_or_default();
    if roots.is_empty() {
        return String::new();
    }
    let mut impls = std::collections::BTreeMap::new();
    let mut queue: BTreeSet<&str> = program
        .types
        .iter()
        .map(|d| d.name())
        .filter(|name| roots.contains_key(*name))
        .collect();
    let mut seen: HashSet<&str> = queue.iter().copied().collect();
    while let Some(name) = queue.pop_first() {
        let Some(decl) = readable(program, name) else {
            continue;
        };
        let mut reads = Vec::new();
        let body = match decl {
            TypeDecl::Struct(s) => {
                let parts: Vec<_> = s
                    .fields
                    .iter()
                    .filter_map(|f| {
                        field_bytes(program, f, &format!("&self.{}", f.name), &mut reads)
                    })
                    .collect();
                sum(&parts)
            }
            TypeDecl::Enum(e) => {
                let mut arms = String::new();
                for v in &e.variants {
                    let mut parts = Vec::new();
                    let binds: Vec<_> = v
                        .fields
                        .iter()
                        .enumerate()
                        .map(|(i, f)| {
                            let bind = format!("pruv_{i}");
                            match field_bytes(program, f, &bind, &mut reads) {
                                Some(part) => {
                                    parts.push(part);
                                    bind
                                }
                                None => "_".into(),
                            }
                        })
                        .collect();
                    let pattern = if binds.is_empty() {
                        String::new()
                    } else {
                        format!("({})", binds.join(", "))
                    };
                    write!(
                        arms,
                        "super::{name}::{}{pattern} => {}, ",
                        v.name,
                        sum(&parts)
                    )
                    .unwrap();
                }
                format!("match self {{ {arms}}}")
            }
        };
        impls.insert(name, body);
        for next in reads {
            if seen.insert(next) {
                queue.insert(next);
            }
        }
    }
    let mut out = HEAP.to_owned();
    for (name, body) in impls {
        writeln!(
            out,
            "    impl Heap for super::{name} {{\n        fn heap(&self, budget: &mut u32) -> usize {{ {body} }}\n    }}"
        )
        .unwrap();
    }
    out.push_str("}\n");
    out
}
