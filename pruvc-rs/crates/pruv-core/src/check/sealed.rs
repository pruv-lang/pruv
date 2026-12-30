use super::*;

/// Check R-6f-20 after catalog types and nominal identities have been resolved.
pub(super) fn check_sealed(prog: &Program, host: impl Fn(usize) -> bool) -> Res<()> {
    let mut sealed = HashSet::new();
    for d in &prog.types {
        let TypeDecl::Struct(s) = d else { continue };
        if !s.sealed || s.is_handle() {
            continue;
        }
        sealed.insert(s.name.clone());
        if !s.tparams.is_empty() {
            return Err(terr(
                s.line,
                s.col,
                "sealed_field",
                "sealed structs cannot be generic",
                "",
            ));
        }
        for f in &s.fields {
            if f.borrowed
                || !(GType::from_key(&f.ty).int_width().is_some()
                    || matches!(
                        f.ty.as_str(),
                        "bool"
                            | "f64"
                            | "string"
                            | "option<string>"
                            | "array"
                            | "array_bool"
                            | "array_u8"
                            | "vec<i64>"
                            | "vec<bool>"
                            | "vec<string>"
                    ))
            {
                return Err(terr(
                    f.line,
                    f.col,
                    "sealed_field",
                    format!("unsupported sealed field {}", f.name),
                    "",
                ));
            }
        }
    }
    if sealed.is_empty() {
        return Ok(());
    }
    let mut nested = sealed.clone();
    loop {
        let size = nested.len();
        for d in &prog.types {
            if d.all_fields().iter().any(|f| {
                dependencies(&GType::from_key(&f.ty))
                    .iter()
                    .any(|n| nested.contains(n))
            }) {
                nested.insert(d.name().to_string());
            }
        }
        if nested.len() == size {
            break;
        }
    }
    let contains = |t: &GType| dependencies(t).iter().any(|n| nested.contains(n));
    for (_, f) in prog.functions.iter().enumerate().filter(|(i, _)| host(*i)) {
        let ret = GType::from_key(&f.ret);
        if f.params.iter().any(|p| {
            contains(&GType::from_key(&p.ty)) && (p.mode_pos.is_some() || !sealed.contains(&p.ty))
        }) || contains(&ret)
            && !sealed.contains(&f.ret)
            && !(ret.name == "option"
                && ret
                    .args
                    .first()
                    .is_some_and(|v| sealed.contains(&v.to_key())))
        {
            return Err(terr(
                f.line,
                f.col,
                "entry_signature",
                format!("unsupported sealed type in host entry {}", f.name),
                "",
            ));
        }
    }
    Ok(())
}
