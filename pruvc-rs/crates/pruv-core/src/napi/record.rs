use super::*;
use crate::ast::StructDecl;

impl Emitter<'_> {
    /// The `#[napi(object)]` struct of a plain record in one direction, with its conversion.
    /// Returns the struct's name.
    pub(super) fn record(&mut self, record: &StructDecl, input: bool) -> Result<String, String> {
        let ty = record.name.as_str();
        let dir = if input { "In" } else { "Out" };
        let name = format!("Pruv{dir}_{ty}");
        if self.emitted.insert(name.clone()) {
            let mut fields = String::new();
            let mut init = String::new();
            let mut names = HashSet::new();
            let mut nullable = false;
            for f in &record.fields {
                let key = &f.name;
                let js = js_name(key);
                if js.is_empty() || !names.insert(js.clone()) {
                    return Err(format!("{ty}.{key} (ambiguous JS field)"));
                }
                let field_ty = normalize(&crate::emit_common::rty(&f.ty, false));
                // A returned None is a null property, so an input takes null as well as
                // undefined and a missing property: the outer Option reads the property,
                // the inner one reads null.
                let optional = field_ty.starts_with("Option<");
                let wrapped = input && optional;
                nullable |= !input && optional;
                let flatten = if wrapped { ".flatten()" } else { "" };
                let m = self.map(
                    &field_ty,
                    &format!("v.{key}{flatten}"),
                    if input { Site::Input } else { Site::Field },
                )?;
                let ts = if text::node_bytes(&m.js) {
                    // With use_nullable napi-rs appends " | null" to an Option field itself.
                    let shown =
                        m.js.strip_prefix("Option<")
                            .and_then(|t| t.strip_suffix('>'));
                    let shown = shown.unwrap_or(&m.js);
                    format!(", ts_type = {:?}", ts_return_type(shown, false))
                } else {
                    String::new()
                };
                let declared = if wrapped {
                    format!("Option<{}>", m.js)
                } else {
                    m.js
                };
                writeln!(
                    fields,
                    "        #[napi(js_name = {js:?}{ts})]\n        pub {key}: {declared},"
                )
                .unwrap();
                writeln!(init, "            {key}: {},", m.expr).unwrap();
            }
            let native = format!("super::pruv_impl::{ty}");
            let (from, to) = if input {
                (&name, &native)
            } else {
                (&native, &name)
            };
            // A byte input has no conversion back to JS.
            let object = if input && self.has_bytes(ty, &mut HashSet::new()) {
                "object, object_to_js = false"
            } else if nullable {
                "object, use_nullable = true"
            } else {
                "object"
            };
            writeln!(self.records, "    #[napi({object})]\n    pub struct {name} {{\n{fields}    }}\n    fn convert_{name}(v: {from}) -> napi::Result<{to}> {{\n        Ok({to} {{\n{init}        }})\n    }}").unwrap();
        }
        Ok(name)
    }
}
