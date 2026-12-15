// The runner makes the existing hand parser's private tape accessors visible
// inside this crate. It does not change the parser or its limits.
mod bound;
mod catalog;
#[path = "../claudehead/hand/claudehead.rs"]
mod claudehead;
mod data;
mod exports;
#[path = "work/json.rs"]
mod json;
mod messages;
mod plan;
#[path = "../tailtext/hand/tailtext.rs"]
mod tailtext;
mod turns;
mod window;
use bound::index as bindings;
use catalog::{directory, inspect};
mod policy;
use policy::policy as policies;
// The caller's eight read limits (pkgs/engineimport root.pruv Limits).
#[derive(Clone, Copy)]
pub struct Limits {
    pub window: i64,
    pub line: i64,
    pub turns: i64,
    pub reply: i64,
    pub total: i64,
    pub head: i64,
    pub items: i64,
    pub text: i64,
}

struct Ranges {
    prefix: i64,
    suffix: i64,
}
fn ranges(engine: &str, size: i64, lim: Limits) -> Ranges {
    let tail = lim.window.max(lim.head);
    if matches!(engine, "claude" | "qwen" | "grok") && size > tail + lim.head {
        return Ranges {
            prefix: lim.head,
            suffix: tail,
        };
    }
    if engine == "opencode" && size > 33554432 {
        return Ranges {
            prefix: 33554433,
            suffix: 0,
        };
    }
    Ranges {
        prefix: size,
        suffix: 0,
    }
}
fn window_read(b: &[u8], engine: &str, initial: &str, initial_model: &str, lim: Limits) -> data::Record {
    window::read(b, engine, initial.to_string(), initial_model.to_string(), lim)
}
fn window_edge(b: &[u8], engine: &str, tail: bool, lim: Limits) -> window::Edge {
    window::edge(b, engine == "qwen", tail, lim.head as usize)
}
