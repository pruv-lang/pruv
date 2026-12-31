// R-7-9d / R-7-9m: the Rust forms of an entry whose first argument is a native state.
use super::*;

impl Gen<'_> {
    // R-7-9d / R-7-9m: the native states that entries of a Node addon take first. A state with an invariant (`sealed`)
    // leaves the file only as an unsafe lease, so all its entries go through `entry`, which leaves out their safe
    // form: a named body, and the length guard path for one without `requires`.
    pub(super) fn node_states(
        &mut self,
        states: &[String],
        sealed: &[String],
    ) -> Result<(), Box<crate::diagnostic::PruvError>> {
        let prog = self.prog;
        let leased = crate::napi::select_states(prog, if self.leases() { states } else { &[] })?;
        self.napi_states = leased.into_keys().collect();
        let types = crate::napi::select_states(prog, sealed)?;
        for (i, _) in crate::napi::exported(prog) {
            let f = &prog.functions[i];
            if f.params.first().is_some_and(|p| types.contains_key(&p.ty)) {
                self.body_named.insert(f.name.clone());
                if f.requires.is_empty() {
                    self.lg.insert(f.name.clone());
                }
            }
        }
        self.sealed = types.into_keys().collect();
        Ok(())
    }

    // The opaque Node state is created and mutated only by verified entries. Keep the ordinary Rust boundary fully
    // checked; the sibling adapter alone can vouch for the first argument's representation on reentry.
    // None: the entry has no safe form. Else (this is the unsafe lease, it skips the walk of the first argument).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lease(
        &mut self,
        f: &Function,
        ps: &str,
        param_types: &[String],
        ret: &str,
        body_name: &str,
        name: &str,
        is_pub: bool,
        checked: bool,
    ) -> R<Option<(bool, bool)>> {
        let first = f.params.first().map(|p| &p.ty);
        let kept = first.is_some_and(|ty| self.napi_states.contains(ty));
        let sealed = first.is_some_and(|ty| self.sealed.contains(ty));
        let state = is_pub && self.explicit && (kept || sealed);
        let alias = format!("pruv_napi_lease_{}", f.name);
        if state && name == f.name {
            self.entry(
                f,
                ps,
                param_types,
                ret,
                body_name,
                Some(&alias),
                Some(true),
                Some(checked),
            )?;
            if sealed {
                return Ok(None);
            }
        }
        let leased = state && name == alias;
        if leased {
            self.emit(0, "/// # Safety");
            self.emit(0, "/// The first argument must be opaque state produced and maintained by verified entries.");
        }
        Ok(Some((leased, leased && kept)))
    }
}
