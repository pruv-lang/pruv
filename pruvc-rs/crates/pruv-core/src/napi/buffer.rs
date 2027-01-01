//! R-7-9h: a cooperative worker fills a JS-allocated buffer and delivers the proven prefix.
use super::*;

/// The selected output parameter of one entry.
pub(super) struct Out {
    pub(super) index: usize,
    used: String,
    key: String,
}

impl Emitter<'_> {
    /// Rejects every worker `inout [u8]` that is not the entry's proven output buffer.
    pub(super) fn output(
        &self,
        name: &str,
        worker: bool,
        types: &[String],
    ) -> Result<Option<Out>, String> {
        let output = if worker {
            let f = self.program.functions.iter().find(|f| f.name == name);
            f.and_then(|f| {
                let (index, used) = f.output.clone().or_else(|| output_buffer(f))?;
                Some((
                    f,
                    Out {
                        index,
                        used,
                        key: js_name(&f.params[index].name),
                    },
                ))
            })
        } else {
            None
        };
        // The delivered buffer is set as a property of the result record, so no field may share its JS name.
        if let Some((f, out)) = &output {
            let record = self.program.types.iter().find_map(|d| match d {
                TypeDecl::Struct(r) if r.name == f.ret => Some(r),
                _ => None,
            });
            if record.is_some_and(|r| r.fields.iter().any(|field| js_name(&field.name) == out.key))
            {
                return Err(format!(
                    "{}.{} (result field has the output buffer's JS name)",
                    f.ret, out.key
                ));
            }
        }
        let output = output.map(|(_, out)| out);
        let rest = |(i, ty): (usize, &String)| {
            ty == "&mut [u8]" && output.as_ref().is_none_or(|o| o.index != i)
        };
        if worker && types.iter().enumerate().any(rest) {
            return Err(
                "inout [u8] (requires a synchronous Node call or R-7-9h output contract)".into(),
            );
        }
        Ok(output)
    }

    /// The JS argument is the capacity. The buffer exists before the lease.
    pub(super) fn bind_output(
        &mut self,
        out: &Out,
        params: &mut Vec<String>,
        bindings: &mut String,
        args: &mut Vec<String>,
    ) {
        let (n, key) = (format!("a{}", out.index), &out.key);
        self.emitted.insert("#output".into());
        params.push(format!(r#"#[napi(ts_arg_type = "number")] {n}: f64"#));
        writeln!(bindings, "        let {n} = pruv_async::Output::new(&env, integer({n}, 0.0, 4294967295.0)? as usize, c{key:?})?;").unwrap();
        args.push(format!("{n}.bytes()"));
    }
}

/// A cooperative worker's hold tuple, delivery closure, Rust result type and TS return type.
pub(super) fn deliver(
    output: Option<&Out>,
    lease: Option<Access>,
    m: &Mapping,
    ts: String,
) -> (String, String, String, String) {
    if let Some(out) = output {
        return out.deliver(lease.is_some(), m);
    }
    let hold = if lease.is_some() {
        "(a0, watch)"
    } else {
        "watch"
    };
    let (deliver, result) = match lease {
        Some(Access::Write | Access::Read) => (
            "|env, value, hold| pruv_state::settle(env, value, &mut hold.0)",
            "napi::bindgen_prelude::Unknown<'static>",
        ),
        _ => ("pruv_async::keep", m.js.as_str()),
    };
    (
        hold.to_string(),
        deliver.to_string(),
        result.to_string(),
        ts,
    )
}

impl Out {
    /// Returns the hold tuple, the delivery closure, the Rust result type and the TS return type.
    /// Convert first, then attach the proven prefix to the delivered object.
    fn deliver(&self, lease: bool, m: &Mapping) -> (String, String, String, String) {
        let n = format!("a{}", self.index);
        let convert = "unsafe { <napi::bindgen_prelude::Unknown<'static> as napi::bindgen_prelude::FromNapiValue>::from_napi_value(env.raw(), napi::bindgen_prelude::ToNapiValue::to_napi_value(env.raw(), value)?)? }";
        // Under a lease, restore only after attach: a failed delivery drops a lent writer as Failed.
        let (hold, slot, restore) = if lease {
            (
                format!("(a0, watch, {n})"),
                2,
                "hold.0.restore(Some(env)); ",
            )
        } else {
            (format!("(watch, {n})"), 1, "")
        };
        let used = &self.used;
        let deliver = format!(
            "|env, value, hold| {{ let used = value.{used} as i64; let value = {convert}; let value = hold.{slot}.attach(env, value, used)?; {restore}Ok(value) }}"
        );
        let ts = format!(
            ", ts_return_type = \"Promise<{} & {{ {}: Buffer }}>\"",
            m.declared_ts()
                .unwrap_or_else(|| ts_return_type(&m.js, false)),
            self.key
        );
        (
            hold,
            deliver,
            "napi::bindgen_prelude::Unknown<'static>".into(),
            ts,
        )
    }
}

/// R-7-9h: the one decision for every backend. An `inout [u8]` parameter is a
/// worker output buffer only when the entry proves `0 <= result.F && result.F <= len(P)`.
/// Returns the parameter index and the length field F.
pub(crate) fn output_buffer(f: &crate::ast::Function) -> Option<(usize, String)> {
    use crate::ast::Expr;
    use crate::small::conjuncts;
    let field = |e: &Expr| match e {
        Expr::FieldAccess(a) if matches!(&*a.base, Expr::Var(v) if v.name == "result") => {
            Some(a.field.clone())
        }
        _ => None,
    };
    let mut all = Vec::new();
    f.ensures.iter().for_each(|e| conjuncts(e, &mut all));
    fn le(e: &Expr) -> Option<(&Expr, &Expr)> {
        match e {
            Expr::Binary(b) if b.op == "<=" => Some((&*b.left, &*b.right)),
            _ => None,
        }
    }
    all.iter().filter_map(|e| le(e)).find_map(|(left, right)| {
        let used = field(left)?;
        let Expr::Call(c) = right else { return None };
        let [Expr::Var(p)] = c.args.as_slice() else {
            return None;
        };
        if c.name != "len" {
            return None;
        }
        let i = f
            .params
            .iter()
            .position(|q| q.name == p.name && q.mode_pos.is_some() && q.ty == "array_u8")?;
        let floor = all.iter().filter_map(|e| le(e)).any(|(l, r)| {
            matches!(l, Expr::IntLit(n) if n.value == "0") && field(r).as_deref() == Some(&used)
        });
        floor.then_some((i, used))
    })
}

// R-7-9h. JS never sees the buffer before delivery, so the worker has the only
// access. The task's hold drops the reference on the JS thread, like Watch.
pub(super) const OUTPUT: &str = r#"
        pub(super) struct Output {
            env: sys::napi_env,
            reference: sys::napi_ref,
            data: *mut u8,
            len: usize,
            name: &'static std::ffi::CStr,
        }
        unsafe impl Send for Output {}
        impl Drop for Output {
            fn drop(&mut self) { unsafe { sys::napi_delete_reference(self.env, self.reference); } }
        }

        impl Output {
            pub(super) fn new(env: &Env, len: usize, name: &'static std::ffi::CStr) -> napi::Result<Self> {
                let raw = env.raw();
                let mut data = std::ptr::null_mut();
                let mut value = std::ptr::null_mut();
                let mut reference = std::ptr::null_mut();
                check_status!(unsafe { sys::napi_create_buffer(raw, len, &mut data, &mut value) })?;
                check_status!(unsafe { sys::napi_create_reference(raw, value, 1, &mut reference) })?;
                Ok(Self { env: raw, reference, data: data.cast(), len, name })
            }

            // napi_create_buffer does not initialize. Zero it once on the worker, so
            // the slice is initialized and no unwritten byte below `used` reaches JS.
            pub(super) fn bytes(&mut self) -> &mut [u8] {
                if self.len == 0 { return &mut []; }
                unsafe {
                    std::ptr::write_bytes(self.data, 0, self.len);
                    std::slice::from_raw_parts_mut(self.data, self.len)
                }
            }

            // The entry proved `used <= len`. Buffer#subarray shares the storage.
            pub(super) fn attach(&self, env: &Env, target: Unknown<'static>, used: i64) -> napi::Result<Unknown<'static>> {
                let raw = env.raw();
                let mut buffer = std::ptr::null_mut();
                let mut method = std::ptr::null_mut();
                let mut view = std::ptr::null_mut();
                let mut args = [std::ptr::null_mut(); 2];
                unsafe {
                    check_status!(sys::napi_get_reference_value(raw, self.reference, &mut buffer))?;
                    check_status!(sys::napi_get_named_property(raw, buffer, c"subarray".as_ptr(), &mut method))?;
                    check_status!(sys::napi_create_int64(raw, 0, &mut args[0]))?;
                    check_status!(sys::napi_create_int64(raw, used, &mut args[1]))?;
                    check_status!(sys::napi_call_function(raw, buffer, method, 2, args.as_ptr(), &mut view))?;
                    check_status!(sys::napi_set_named_property(raw, target.raw(), self.name.as_ptr(), view))?;
                }
                Ok(target)
            }
        }
"#;
