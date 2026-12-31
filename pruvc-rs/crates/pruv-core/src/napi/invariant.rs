// R-7-9m: a native state with a struct invariant. The generated file has no safe entry that takes it (codegen/lease.rs),
// so the glue reads such an entry from its unsafe lease and calls that.
use super::*;
use crate::check::{effective_invariant_structs, names_type};
use crate::gtype::GType;

/// The --napi-state names whose struct carries an invariant. `checked` still has the invariants; the concrete program
/// that the backend and the glue read has none.
pub fn sealed_states(checked: &Program, states: &[String]) -> Vec<String> {
    let lookup = |name: &str| checked.types.iter().find(|d| d.name() == name);
    let invariant = |state: &&String| {
        checked.types.iter().any(|d| {
            names_type(std::slice::from_ref(*state), d.name())
                && !effective_invariant_structs(&GType::from_key(d.name()), &lookup).is_empty()
        })
    };
    states.iter().filter(invariant).cloned().collect()
}

#[derive(Default)]
pub(super) struct Seal {
    /// Exported entries that exist only as an unsafe lease.
    entries: HashSet<String>,
    /// The `type_tag` argument of the state classes: empty without a sealed state.
    pub(super) tag: String,
}

impl Seal {
    // The class tag napi-rs derives names the package, module and class only, so another build of the package could
    // hand its object to this one. Salt it with the generated program: equal text is the same proved behaviour.
    pub(super) fn new(
        program: &Program,
        states: &[String],
        rs: &str,
    ) -> Result<Self, Box<PruvError>> {
        let types = select_states(program, states)?;
        if types.is_empty() {
            return Ok(Self::default());
        }
        let takes = |i: usize| {
            let first = program.functions[i].params.first();
            first.is_some_and(|p| types.contains_key(&p.ty))
        };
        let entries = exported(program)
            .into_iter()
            .filter(|(i, _)| takes(*i))
            .map(|(i, _)| program.functions[i].name.clone())
            .collect();
        let hash = crate::modules::sha256_hex(rs.as_bytes());
        Ok(Self {
            entries,
            tag: format!(", type_tag = \"{}\"", &hash[..32]),
        })
    }
}

// Object type tags exist from Node-API 8. Without them napi-rs accepts an object of another loaded copy.
pub(super) const NAPI8: &str = "    const _: () = { let _ = napi::sys::napi_type_tag_object; };\n";

// The Rust header of an entry, also from its unsafe lease: a sealed entry has no other form.
pub(super) fn entry_header(line: &str) -> Option<Header> {
    match line.strip_prefix("pub(super) unsafe fn pruv_napi_lease_") {
        Some(rest) => parse_header(&format!("pub fn {rest}")),
        None => parse_header(line),
    }
}

impl Emitter<'_> {
    // The glue's call of an entry. `leased`: its first argument is a lease of the opaque Pruv-owned state.
    pub(super) fn entry_call(&self, name: &str, args: &[String], leased: bool) -> String {
        let args = args.join(", ");
        if leased || self.seal.entries.contains(name) {
            // SAFETY: a0 is the opaque Pruv-owned state, never a decoded JS record.
            format!("unsafe {{ super::pruv_impl::pruv_napi_lease_{name}({args}) }}")
        } else {
            format!("super::pruv_impl::{name}({args})")
        }
    }
}
