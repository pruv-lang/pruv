//! The catalog entries of the Socket and Listener operations (G10 net).

use super::*;

pub(super) fn catalog(name: &str) -> Option<CatFn> {
    let alloc = || vec!["alloc".to_string()];
    let net_alloc = || vec!["net".to_string(), "alloc".to_string()];
    Some(match name {
        "net_listen" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("host", GType::str(), false),
                p("port", GType::i64(), false),
            ],
            ret: listener_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_accept" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("l", listener_t(), false)],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_accept_for" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("l", listener_t(), false),
                p("timeout_ms", GType::i64(), false),
                p("flag", GType::new("Cancel", vec![]), false),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_connect_for" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("host", GType::str(), false),
                p("port", GType::i64(), false),
                p("timeout_ms", GType::i64(), false),
                p("flag", GType::new("Cancel", vec![]), false),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_listener_close" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("l", listener_t(), true)],
            ret: GType::result(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_connect" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("host", GType::str(), false),
                p("port", GType::i64(), false),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_write_str" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true), p("text", GType::str(), false)],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_write_bytes" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("s", socket_t(), true),
                p("data", GType::array_u8(), false),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_write_some" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("s", socket_t(), true),
                p("data", GType::array_u8(), false),
                inout("n", GType::i64()),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_read_into" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![
                p("s", socket_t(), true),
                inout("dst", GType::array_u8()),
                inout("n", GType::i64()),
            ],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_shutdown_write" | "net_read_all" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true)],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_set_timeout" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true), p("ms", GType::i64(), false)],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_read" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true), p("max", GType::i64(), false)],
            ret: socket_t(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_bytes" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), false)],
            ret: GType::array_u8(),
            effects: alloc(),
            tparams: vec![],
        },
        "net_close" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true)],
            ret: GType::result(),
            effects: net_alloc(),
            tparams: vec![],
        },
        "net_ok" | "net_write_open" | "net_eof" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), false)],
            ret: GType::bool(),
            effects: vec![],
            tparams: vec![],
        },
        // R-6m-7: a socket at rest. Their contracts are in pruv-proof symbolic/net.rs.
        "net_keep" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), true)],
            ret: kept_socket_t(),
            effects: vec!["net".to_string()],
            tparams: vec![],
        },
        "net_resume" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("k", kept_socket_t(), true)],
            ret: socket_t(),
            effects: vec!["net".to_string()],
            tparams: vec![],
        },
        // it asks the OS, so unlike the observers above it is an effect and no contract may call it
        "net_readable" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), false)],
            ret: GType::bool(),
            effects: vec!["net".to_string()],
            tparams: vec![],
        },
        "net_error" | "net_size" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), false)],
            ret: GType::i64(),
            effects: vec![],
            tparams: vec![],
        },
        "net_byte" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("s", socket_t(), false), p("i", GType::i64(), false)],
            ret: GType::i64(),
            effects: vec![],
            tparams: vec![],
        },
        "net_listener_ok" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("l", listener_t(), false)],
            ret: GType::bool(),
            effects: vec![],
            tparams: vec![],
        },
        "net_listener_error" | "net_listener_port" => CatFn {
            requires: vec![],
            ensures: vec![],
            params: vec![p("l", listener_t(), false)],
            ret: GType::i64(),
            effects: vec![],
            tparams: vec![],
        },
        _ => return None,
    })
}

/// A call of net_connect_for / net_accept_for, which need the Stop runtime.
pub fn uses_net_stop(prog: &Program) -> bool {
    calls_any(prog, &["net_connect_for", "net_accept_for"])
}

/// A call of one of these operations anywhere in the program.
pub fn calls_any(prog: &Program, names: &[&str]) -> bool {
    let mut found = false;
    for f in &prog.functions {
        crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
            if let crate::foreign_shim::Node::Expr(Expr::Call(c)) = node {
                found |= names.contains(&c.name.as_str());
            }
        });
    }
    found
}
