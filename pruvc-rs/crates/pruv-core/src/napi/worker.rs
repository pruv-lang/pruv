use super::*;

impl Emitter<'_> {
    pub(super) fn return_mapping(
        &mut self,
        ret: &str,
        worker: bool,
        serial: bool,
        sync_fs: bool,
        proc_state: bool,
    ) -> Result<(Mapping, &'static str), String> {
        let ret = normalize(ret);
        let (ty, unwrap) = match ret
            .strip_prefix("Result<")
            .and_then(|s| s.strip_suffix('>'))
        {
            Some(parts) => (
                split_params(parts)[0],
                r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#,
            ),
            None => (ret.as_str(), ""),
        };
        let optional = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>'));
        if self.cancel(optional.unwrap_or(ty)) {
            return Err("Cancel is an input signal only".into());
        }
        let state = self.state(ty).filter(|(_, access)| *access == Access::Take);
        let m = if let Some((class, _)) = state {
            Mapping {
                expr: format!("{class} {{ slot: pruv_state::new(answer) }}"),
                js: class,
            }
        } else if let Some(class) = optional.and_then(|t| self.handle(t)) {
            if !(worker || sync_fs) || !unwrap.is_empty() {
                return Err(ty.into());
            }
            Mapping {
                expr: format!(
                    r#"{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer.ok_or_else(|| napi::Error::from_reason("handle creation failed"))?))) }}"#
                ),
                js: class,
            }
        } else if let Some(class) = self.handle(ty) {
            if !(worker || sync_fs) || !unwrap.is_empty() {
                return Err(ty.into());
            }
            Mapping {
                expr: format!(
                    "{class} {{ value: std::sync::Arc::new(std::sync::Mutex::new(Some(answer))) }}"
                ),
                js: class,
            }
        } else if ty == "pruv_Process" && serial {
            // Even a handle returned synchronously has async wait and close.
            if self.emitted.insert("#process".into()) {
                self.records.push_str(PROCESS);
            }
            Mapping {
                js: "ProcessHandle".into(),
                expr: r#"ProcessHandle { child: Some(answer.node_transfer().map_err(|e| napi::Error::from_reason(format!("Process spawn error: {e}")))?) }"#.into(),
            }
        } else if worker && proc_state && unwrap.is_empty() {
            match self.table(ty)? {
                Some(m) => m,
                None if self.llvm => return Err(ty.into()),
                None => self.map(ty, "answer", Site::Return)?,
            }
        } else {
            self.view_output = !worker;
            let m = self.map(ty, "answer", Site::Return)?;
            self.view_output = false;
            m
        };
        Ok((m, unwrap))
    }

    // R-7-9a/b: one independent libuv task per call, without a FIFO or handle lane.
    // Borrowed byte slices arrive as PruvBytes. Each task holds an Arc clone.
    pub(super) fn async_wrapper(&mut self, h: &Header, js: &str) -> Result<String, String> {
        let mut params = vec!["env: napi::Env".to_string()];
        let mut args = Vec::new();
        let mut bindings = String::new();
        let mut lease = None;
        for (i, (_, raw)) in h.params.iter().enumerate() {
            let ty = normalize(raw);
            let n = format!("a{i}");
            if let Some((class, access, arg)) = self.state_param(&ty) {
                if i != 0 {
                    return Err(format!("{ty} (a native state must be the first parameter)"));
                }
                params.push(format!("a0: &{class}"));
                args.push(arg.into());
                lease = Some(access);
                continue;
            }
            if ty == "&[u8]" {
                self.emitted.insert("#bytes".into());
                params.push(format!(
                    "#[napi(ts_arg_type = \"PruvBytes\")] {n}: &pruv_async::PruvBytes"
                ));
                writeln!(bindings, "        let {n} = {n}.bytes.clone();").unwrap();
                args.push(format!("{n}.as_slice()"));
                continue;
            }
            let inner = ty.trim_start_matches('&');
            match inner {
                "mut [u8]" => return Err("inout [u8] (unsupported by --napi-async)".into()),
                "Vec<u8>" => return Err("take [u8] (unsupported by --napi-async)".into()),
                _ if ty == STRINGS || self.handle(inner).is_some() => {
                    return Err(format!("{ty} (unsupported by --napi-async)"))
                }
                _ if self.has_bytes(inner, &mut HashSet::new()) => {
                    return Err(format!(
                        "{inner} (nested byte input unsupported by --napi-async)"
                    ))
                }
                _ => {}
            }
            if self.numbers(&ty, &n, true, &mut params, &mut bindings, &mut args)? {
                continue;
            }
            let m = self.map(inner, &n, Site::Input)?;
            params.push(format!("{n}: {}", m.js));
            if m.expr != n {
                writeln!(bindings, "        let {n} = {};", m.expr).unwrap();
            }
            args.push(if ty.starts_with('&') {
                format!("&{n}")
            } else {
                n
            });
        }
        params.push("#[napi(ts_arg_type = \"AbortSignal\")] signal: Option<napi::bindgen_prelude::Object<'_>>".into());
        let ret = normalize(&h.ret);
        let (ty, unwrap) = match ret
            .strip_prefix("Result<")
            .and_then(|s| s.strip_suffix('>'))
        {
            Some(parts) => (
                split_params(parts)[0],
                r#".map_err(|e| napi::Error::new(napi::Status::GenericFailure, format!("Pruv Err: {:?}", e)))?"#,
            ),
            None => (ret.as_str(), ""),
        };
        let inner = ty
            .strip_prefix("Option<")
            .and_then(|t| t.strip_suffix('>'))
            .unwrap_or(ty);
        if self.handle(inner).is_some() || ty == "pruv_Process" {
            return Err(ty.into());
        }
        let m = match self.state(ty).filter(|(_, access)| *access == Access::Take) {
            Some((class, _)) => Mapping {
                expr: format!("{class} {{ slot: pruv_state::new(answer) }}"),
                js: class,
            },
            None => self.map(ty, "answer", Site::Return)?,
        };
        // The task holds the lease and drops it on the JS thread after settling. A
        // borrowed state returns to its class only when the result is delivered;
        // otherwise the dropped lease marks an inout state failed.
        let (hold, deliver, result) = match lease {
            Some(access) => {
                writeln!(bindings, "        let a0 = pruv_state::lease(&a0.slot, pruv_state::Access::{access:?})?;").unwrap();
                if access == Access::Take {
                    ("a0", "pruv_async::keep", m.js.as_str())
                } else {
                    (
                        "a0",
                        "pruv_state::settle",
                        "napi::bindgen_prelude::Unknown<'static>",
                    )
                }
            }
            None => ("()", "pruv_async::keep", m.js.as_str()),
        };
        let name = &h.name;
        let call = self.entry_call(name, &args, false);
        // The pool owns the result before dropping inputs. JS handles are
        // created only after the JS thread checks cancellation.
        let ts = m.promise_ts();
        Ok(format!(
            r#"    #[napi(js_name = {js:?}{ts})]
    pub fn export_{name}({}) -> napi::Result<napi::bindgen_prelude::PromiseRaw<'static, {}>> {{
{bindings}        pruv_async::start(env, signal, {hold}, move |{}| {{
            let answer = checked(|| {call})?{unwrap};
            Ok({})
        }}, {deliver})
    }}
"#,
            params.join(", "),
            result,
            if lease.is_some() { "a0" } else { "_" },
            m.expr
        ))
    }
}
