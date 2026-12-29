//! The structural well-formedness walk over struct, enum and buffer values.
use super::*;

impl FnVerifier<'_> {
    /// verify.py `_wf_step`: one structural step of well_formed for a struct/enum type (the fields are checked with `wf_field`).
    pub(crate) fn wf_step(&self, ty: &Ty, v: &Ast) -> R<Option<Ast>> {
        let z = &self.z;
        let m = self.model;
        Ok(match m.nominal_kind(ty) {
            Some(NomKind::Struct) if m.is_ghost(ty) => self.ghost_wf(ty, v)?,
            Some(NomKind::Struct) => {
                let accs = m.struct_info(ty)?.accs;
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for ((_, ft), acc) in m.fields_of(ty, None)?.iter().zip(accs.iter()) {
                    parts.push(self.wf_field(ft, &acc.apply1(v))?);
                }
                conj(z, parts)
            }
            Some(NomKind::Enum) => {
                let mut parts: Vec<Option<Ast>> = Vec::new();
                for vn in m.variant_names(ty) {
                    let vf = m.variant_fns(ty, &vn)?;
                    let mut ws: Vec<Option<Ast>> = Vec::new();
                    for ((_, ft), acc) in m.fields_of(ty, Some(&vn))?.iter().zip(vf.accs.iter()) {
                        ws.push(self.wf_field(ft, &acc.apply1(v))?);
                    }
                    if let Some(w) = conj(z, ws) {
                        parts.push(Some(vf.rec.apply1(v).implies(&w)));
                    }
                }
                conj(z, parts)
            }
            None => None,
        })
    }

    /// `_wf_of(m, ft, m.field_get(ft, acc(v), name))`: a stored buffer field is viewed as an Arr (`Model::buf_parts`),
    /// every other field is checked as is.
    pub(super) fn wf_field(&self, ft: &Ty, term: &Ast) -> R<Option<Ast>> {
        if Model::is_buf(ft) {
            let (a, n) = self.model.buf_parts(ft, term)?;
            return Ok(Some(self.wf_buf(ft, &n, &a)?));
        }
        if matches!(ft.coll(), Some(Coll::Map(..))) {
            let value = self.field_val(ft, term.clone(), "")?;
            return self.wf_map(value.try_map()?).map(Some);
        }
        self.try_wf(ft, term)
    }

    /// The active view payload keeps the same length, byte and UTF-8 facts as a view result.
    pub(super) fn wf_payload(&self, wrapper: &GType, term: &Ast) -> R<Option<Ast>> {
        let payload = Ty::from_gtype(&wrapper.args[0]);
        if wrapper.view_payload().is_some() && self.utf8_aware && payload == Ty::Str {
            let (a, n) = self.model.buf_parts(&payload, term)?;
            return Ok(Some(self.z.and(&[
                self.wf_buf(&payload, &n, &a)?,
                self.model.utf8_valid(&n, &a),
            ])));
        }
        self.wf_field(&payload, term)
    }

    /// The Arr branch of verify.py `_wf_of` for a buffer field: `0 <= len <= 2^40` and, for narrow integers, the element domain.
    pub(super) fn wf_buf(&self, ty: &Ty, n: &Ast, a: &Ast) -> R<Ast> {
        if let Ty::Inst(g) = ty {
            if let Some((e, len)) = g.fixed_shape() {
                // A stored fixed array has the declared length and element range.
                let ln = n.eq(&self.length_term(&len));
                return Ok(match self.fixed_cell_domain(e, a, n)? {
                    Some(domain) => self.z.and(&[ln, domain]),
                    None => ln,
                });
            }
        }
        let ln = self.z.and(&[n.ge_i(0), n.le_i(MAX_LEN)]);
        // R-6p-23: a `Vec<u64|usize|u32|i32>` keeps its elements in the width range (inputs, fields, results)
        if let Some(Coll::Vec(e)) = ty.coll() {
            if e.owner.is_none() && e.args.is_empty() && intwidth::is_wide_arg(&e.name) {
                if let Some(width) = intwidth::of(&e.name) {
                    return Ok(self.z.and(&[ln, self.narrow_elem_domain(a, n, width)]));
                }
            }
        }
        Ok(if let Some(width) = Model::buf_elem(ty).narrow_width() {
            self.z.and(&[ln, self.narrow_elem_domain(a, n, width)])
        } else {
            ln
        })
    }
}
