//! `trusted rust struct` and `trusted rust type` items (R-6d-4, R-6d-7).

#![allow(clippy::result_large_err)] // Res, as the rest of the parser

use super::*;

impl Parser<'_> {
    /// The item after `trusted rust`, the current token being `struct` or `type`.
    pub(super) fn host_type(&mut self) -> R<StructDecl> {
        let opaque = self.at("type", 0);
        let mut sd = if opaque {
            self.bump();
            let n = self.ident()?;
            StructDecl {
                sealed: true,
                drop_effects: None,
                line: n.line,
                col: n.col,
                name: n.val,
                fields: vec![],
                tparams: vec![],
                invariants: vec![],
                invariant_lines: vec![],
                host: None,
                ghost_fields: vec![],
            }
        } else {
            self.struct_decl()?
        };
        if !self.at("=", 0) {
            let t = self.peek(0).clone();
            return Err(self.foreign_syntax(
                &t,
                "missing Rust path",
                "write `= \"::crate::Name\";` after the fields",
            ));
        }
        self.bump();
        let pt = self.peek(0).clone();
        if pt.kind != Kind::Str {
            return Err(self.foreign_syntax(
                &pt,
                "missing Rust path",
                "write the path as a string, e.g. \"::host::Seed\"",
            ));
        }
        self.bump();
        if self.at_ident("drop", 0) {
            let marker = self.next();
            if !sd.sealed {
                return Err(self.foreign_syntax(
                    &marker,
                    "drop requires an opaque Rust type",
                    "use the marker only on a trusted rust type",
                ));
            }
            sd.drop_effects = Some(self.effect_list().map_err(|e| *e)?);
        }
        if self.at_ident("ghost", 0) {
            let marker = self.next();
            if !opaque {
                return Err(self.foreign_syntax(
                    &marker,
                    "ghost fields require an opaque Rust type",
                    "use `ghost { .. }` only on a trusted rust type",
                ));
            }
            self.expect("{")?;
            sd.ghost_fields = self.field_list("}")?;
            self.expect("}")?;
        }
        self.expect(";")?;
        sd.host = Some(String::from_utf8_lossy(&decode_str_lit(&pt.val)).into_owned());
        Ok(sd)
    }
}
