use super::*;

// R-6l-13: the largest stderr tail of a live process.
pub const LIVE_STDERR_MAX: i64 = 1 << 20;
// The catalog call and argument index of an inout buffer that the call resizes.
pub const LIVE_TAIL: (&str, usize) = ("proc_live_end", 2);

pub(super) fn has_signature(name: &str) -> bool {
    matches!(
        name,
        "proc_args_new" | "proc_args_push" | "proc_args_len" | "proc_run"
    ) || is_capture(name)
}

pub(super) fn signature(name: &str) -> CatFn {
    let alloc = || vec!["alloc".to_string()];
    let proc_alloc = || vec!["proc".to_string(), "alloc".to_string()];
    match name {
        "proc_args_new" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![],
            ret: process_args_t(),
            effects: alloc(),
            tparams: vec![],
        },
        "proc_args_push" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("a", process_args_t(), true),
                p("arg", GType::str(), false),
            ],
            ret: process_args_t(),
            effects: alloc(),
            tparams: vec![],
        },
        "proc_args_len" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("a", process_args_t(), false)],
            ret: GType::i64(),
            effects: vec![],
            tparams: vec![],
        },
        "proc_live_pid" => CatFn {
            requires: vec![],
            ensures: vec![],
            tparams: vec![],
            params: vec![p("p", GType::new("LiveProcess", vec![]), false)],
            ret: GType::i64(),
            effects: vec!["proc".into()],
        },
        "proc_live_read" => CatFn {
            requires: vec![],
            ensures: vec![],
            tparams: vec![],
            params: vec![
                inout("p", GType::new("LiveProcess", vec![])),
                inout("buf", GType::array_u8()),
                p("start", GType::i64(), false),
                p("flag", GType::new("Cancel", vec![]), false),
            ],
            ret: GType::i64(),
            effects: vec!["proc".into()],
        },
        "proc_live_write" => CatFn {
            requires: vec![],
            ensures: vec![],
            tparams: vec![],
            params: vec![
                inout("p", GType::new("LiveProcess", vec![])),
                p("data", GType::array_u8(), false),
                p("start", GType::i64(), false),
            ],
            ret: GType::i64(),
            effects: vec!["proc".into()],
        },
        "proc_live_close_stdin" => CatFn {
            requires: vec![],
            ensures: vec![],
            tparams: vec![],
            params: vec![inout("p", GType::new("LiveProcess", vec![]))],
            ret: GType::unit(),
            effects: vec!["proc".into()],
        },
        "proc_live_end" => CatFn {
            requires: vec![],
            ensures: vec![],
            tparams: vec![],
            params: vec![
                p("p", GType::new("LiveProcess", vec![]), true),
                p("kill_after_ms", GType::i64(), false),
                inout("tail", GType::array_u8()),
            ],
            ret: crate::gtype::mk_result(GType::i64()),
            effects: proc_alloc(),
        },
        "proc_exec" | "proc_exec_tail" | "proc_live_spawn" => {
            let byte_views = || vec_of(GType::new("@ref", vec![GType::array_u8()]));
            let tail = name != "proc_exec";
            let mut params = vec![
                p("program", GType::str(), false),
                p("args", byte_views(), false),
            ];
            if tail {
                params.push(p("raw_args", GType::bool(), false));
            }
            params.extend([
                p("cwd", GType::str(), false),
                p("env_names", process_args_t(), false),
                p("env_values", process_args_t(), false),
                p("inherit_env", GType::bool(), false),
            ]);
            if name == "proc_live_spawn" {
                params.extend([
                    p("keep_stdin_open", GType::bool(), false),
                    p("stderr_cap", GType::i64(), false),
                    inout("err", GType::i64()),
                ]);
                return CatFn {
                    requires: vec![],
                    ensures: vec![],
                    tparams: vec![],
                    params,
                    ret: mk_option(GType::new("LiveProcess", vec![])),
                    effects: proc_alloc(),
                };
            }
            if !tail {
                params.extend([
                    p("stdin", byte_views(), false),
                    p("stdin_sep", GType::i64(), false),
                ]);
            }
            params.extend([
                inout("out", GType::array_u8()),
                p("out_cap", GType::i64(), false),
            ]);
            if tail {
                params.push(p("out_tail", GType::i64(), false));
            }
            params.extend([
                inout("err", GType::array_u8()),
                p("err_cap", GType::i64(), false),
            ]);
            if !tail {
                params.push(p("err_tail", GType::bool(), false));
            }
            params.extend([
                p("timeout_ms", GType::i64(), false),
                p("grace_ms", GType::i64(), false),
                p("kill_after_ms", GType::i64(), false),
                p("flag", GType::new("Cancel", vec![]), false),
            ]);
            CatFn {
                requires: vec![],
                ensures: vec![],
                params,
                ret: GType::new("ExecStatus", vec![]),
                effects: proc_alloc(),
                tparams: vec![],
            }
        }
        "proc_run" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("program", GType::str(), false),
                p("args", vec_of(string_t()), false),
                p("cwd", GType::str(), false),
                p("env_names", process_args_t(), false),
                p("env_values", process_args_t(), false),
                p("timeout_ms", GType::i64(), false),
                p("cap", GType::i64(), false),
                p("keep_stdin_open", GType::bool(), false),
                p("no_console", GType::bool(), false),
            ],
            ret: crate::gtype::mk_result(string_t()),
            effects: proc_alloc(),
            tparams: vec![],
        },
        _ => unreachable!(),
    }
}

pub fn is_live(name: &str) -> bool {
    matches!(
        name,
        "proc_live_spawn"
            | "proc_live_pid"
            | "proc_live_read"
            | "proc_live_write"
            | "proc_live_close_stdin"
            | "proc_live_end"
    )
}

pub fn is_capture(name: &str) -> bool {
    is_live(name) || exec_shape(name).is_some()
}

pub fn byte_views(name: &str) -> &'static [usize] {
    if name == "proc_live_spawn" {
        &[1]
    } else {
        exec_shape(name).map_or(&[], |s| s.byte_views)
    }
}

pub fn cancel_arg(name: &str) -> Option<usize> {
    if name == "proc_live_read" || name == "net_connect_for" {
        Some(3)
    } else if name == "net_accept_for" {
        Some(2)
    } else if name == "ev_add_stop" {
        Some(1)
    } else {
        exec_shape(name).map(|s| s.flag)
    }
}

pub struct ExecShape {
    pub byte_views: &'static [usize],
    pub out: usize,
    pub tail: Option<usize>,
    pub err: usize,
    pub flag: usize,
}

pub fn exec_shape(name: &str) -> Option<ExecShape> {
    match name {
        "proc_exec" => Some(ExecShape {
            byte_views: &[1, 6],
            out: 8,
            tail: None,
            err: 10,
            flag: 16,
        }),
        "proc_exec_tail" => Some(ExecShape {
            byte_views: &[1],
            out: 7,
            tail: Some(9),
            err: 10,
            flag: 15,
        }),
        _ => None,
    }
}

pub(crate) fn exec_status_decl() -> TypeDecl {
    let fields = [
        ("spawned", "bool"),
        ("error", "i64"),
        ("exited", "bool"),
        ("code", "i64"),
        ("timed_out", "bool"),
        ("cancelled", "bool"),
        ("overflow", "bool"),
        ("out_len", "i64"),
        ("err_total", "i64"),
        ("out_total", "i64"),
    ];
    TypeDecl::Struct(crate::ast::StructDecl {
        sealed: false,
        drop_effects: None,
        line: 0,
        col: 0,
        name: "ExecStatus".into(),
        fields: fields
            .into_iter()
            .map(|(name, ty)| crate::ast::FieldDecl {
                borrowed: false,
                line: 0,
                col: 0,
                name: name.into(),
                ty: ty.into(),
            })
            .collect(),
        tparams: vec![],
        invariants: vec![],
        invariant_lines: vec![],
        host: None,
        ghost_fields: Vec::new(),
    })
}
