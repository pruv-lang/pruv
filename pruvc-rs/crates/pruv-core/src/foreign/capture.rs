use super::*;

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
        "proc_exec" => {
            let byte_views = || vec_of(GType::new("@ref", vec![GType::array_u8()]));
            CatFn {
                requires: vec![],
                ensures: vec![],
                params: vec![
                    p("program", GType::str(), false),
                    p("args", byte_views(), false),
                    p("cwd", GType::str(), false),
                    p("env_names", process_args_t(), false),
                    p("env_values", process_args_t(), false),
                    p("inherit_env", GType::bool(), false),
                    p("stdin", byte_views(), false),
                    p("stdin_sep", GType::i64(), false),
                    inout("out", GType::array_u8()),
                    p("out_cap", GType::i64(), false),
                    inout("err", GType::array_u8()),
                    p("err_cap", GType::i64(), false),
                    p("err_tail", GType::bool(), false),
                    p("timeout_ms", GType::i64(), false),
                    p("grace_ms", GType::i64(), false),
                    p("kill_after_ms", GType::i64(), false),
                    p("flag", GType::new("Cancel", vec![]), false),
                ],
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
