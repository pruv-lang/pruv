use super::*;

// Whether a --napi-state name selects the checked type `key` (`crate::module::Type`).
pub(crate) fn names_type(names: &[String], key: &str) -> bool {
    let path = crate::napi::source_path(key);
    names
        .iter()
        .any(|name| name == path.as_ref() || Some(name.as_str()) == path.strip_prefix("crate::"))
}

impl Checker {
    // R-7-9m: the states with an invariant that some entry takes back. Only a Node state
    // object keeps such a value out of the host's reach between calls.
    pub(super) fn kept_states<'a>(
        &self,
        prog: &'a Program,
        state: impl Fn(&str) -> bool,
    ) -> HashSet<&'a str> {
        // The unsafe lease that seals them is a form of explicit-mode entries without raw forms.
        if !self.explicit || prog.raw_entries.is_some() {
            return HashSet::new();
        }
        prog.functions
            .iter()
            .enumerate()
            .filter(|(i, _)| self.host_entry.get(*i) == Some(&true))
            .filter_map(|(_, f)| f.params.first())
            .filter(|p| state(&p.ty) && self.invariant_owner(&p.ty).is_some())
            .map(|p| p.ty.as_str())
            .collect()
    }

    // A host entry cannot take a struct with an invariant (its callers are not proved),
    // except as the first argument where it is a kept Node state (R-7-9m).
    pub(super) fn entry_invariant_error(
        &self,
        f: &Function,
        kept: &HashSet<&str>,
    ) -> Option<PruvError> {
        // R-7-9m: `Result<S, i64>` does not prove the invariant of its Ok value
        let ret = GType::from_key(&f.ret);
        if ret.name == "result"
            && ret.args.len() == 1
            && kept.contains(ret.args[0].to_key().as_str())
        {
            return Some(terr(
                f.line,
                f.col,
                "entry_signature",
                format!(
                    "host entry {} cannot return Result<{}, i64>: its invariant is not proved",
                    f.name,
                    tn(&ret.args[0])
                ),
                "return Result<S, E> with a plain enum error E",
            ));
        }
        f.params.iter().enumerate().find_map(|(j, p)| {
            let owner = self
                .invariant_owner(&p.ty)
                .filter(|owner| !owner.sealed || p.ty != owner.name)
                .filter(|_| !(j == 0 && kept.contains(p.ty.as_str())))?;
            Some(terr(
                f.line,
                f.col,
                "entry_signature",
                format!(
                    "host entry {} cannot take parameter {} of struct {} with an invariant",
                    f.name, p.name, owner.name
                ),
                "",
            ))
        })
    }
}
