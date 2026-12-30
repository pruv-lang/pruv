use super::*;

impl Emitter<'_> {
    // R-7-9d: the class owns a Pruv value between calls. A lease moves it out for one call.
    pub(super) fn state(&mut self, ty: &str) -> Option<(String, Access)> {
        let (access, inner) = match ty.strip_prefix("&mut ") {
            Some(inner) => (Access::Write, inner),
            None => match ty.strip_prefix('&') {
                Some(inner) => (Access::Read, inner),
                None => (Access::Take, ty),
            },
        };
        let js = self.states.get(inner)?.clone();
        let class = format!("PruvState_{inner}");
        if self.emitted.insert(class.clone()) {
            if self.emitted.insert("#state".into()) {
                self.records.push_str(STATE);
                if !self.seal.tag.is_empty() {
                    self.records.push_str(invariant::NAPI8);
                }
            }
            writeln!(
                self.records,
                r#"
    #[napi(js_name = {js:?}{tag})]
    pub struct {class} {{
        slot: pruv_state::Shared<super::pruv_impl::{inner}>,
    }}"#,
                tag = self.seal.tag
            )
            .unwrap();
        }
        Some((class, access))
    }

    // A state parameter: its class, the lease access and the argument expression.
    pub(super) fn state_param(&mut self, ty: &str) -> Option<(String, Access, &'static str)> {
        let (class, access) = self.state(ty)?;
        Some(match access {
            Access::Take if self.taking => (class, access, "a0.take()"),
            Access::Take => {
                // Extended records, including resources, are passed by reference unless taken.
                debug_assert!(!self.program.contains_resource(ty));
                (class, Access::Read, "a0.get().clone()")
            }
            _ => (class, access, "a0.get()"),
        })
    }
}
