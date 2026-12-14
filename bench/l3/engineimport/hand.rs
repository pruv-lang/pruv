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
struct Ranges {
    prefix: i64,
    suffix: i64,
}
fn ranges(engine: &str, size: i64) -> Ranges {
    if matches!(engine, "claude" | "qwen" | "grok") && size > 8454144 {
        return Ranges {
            prefix: 65536,
            suffix: 8388608,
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
