//! Runtime objects built by build.rs from pruvc/runtime.c and embedded here.
//! They are compiled for the cargo TARGET; on macOS the malloc variant also
//! exists for the other macOS architecture (static libraries for a universal
//! build). Other targets are `target_runtime_missing`. Empty objects mean
//! "variant not built" (MSVC count, non-macOS sibling).

use crate::target::Target;
use crate::{Error, Result};

static RT_MALLOC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rt_malloc.o"));
static RT_MALLOC_COUNT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rt_malloc_count.o"));
static RT_RUST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rt_rust.o"));
static RT_RUST_COUNT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rt_rust_count.o"));
static RT_MAC_SIBLING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rt_mac_sibling.o"));

/// Cargo TARGET the embedded objects were compiled for.
pub const EMBEDDED_TARGET: &str = env!("PRUVC_RT_TARGET");
/// Other macOS architecture with an embedded malloc runtime ("" if none).
pub const SIBLING_TARGET: &str = env!("PRUVC_RT_SIBLING");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Malloc,
    Rust,
}

impl Variant {
    pub fn parse(s: &str) -> Option<Variant> {
        match s {
            "malloc" => Some(Variant::Malloc),
            "rust" => Some(Variant::Rust),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Variant::Malloc => "malloc",
            Variant::Rust => "rust",
        }
    }
}

/// Targets whose runtime is embedded (public names). The sibling has the
/// malloc variant only.
pub fn available_targets() -> Vec<&'static str> {
    let mut targets: Vec<&'static str> = crate::target::host_public()
        .into_iter()
        .filter(|t| *t == EMBEDDED_TARGET)
        .collect();
    if !SIBLING_TARGET.is_empty() && !RT_MAC_SIBLING.is_empty() {
        targets.push(SIBLING_TARGET);
    }
    targets
}

/// Embedded object bytes for (target, variant, count-allocs).
pub fn object(target: &Target, variant: Variant, count: bool) -> Result<&'static [u8]> {
    let sibling = !SIBLING_TARGET.is_empty() && target.public == SIBLING_TARGET;
    let have = target.public == EMBEDDED_TARGET || sibling;
    let bytes: &'static [u8] = match (sibling, variant, count) {
        (true, Variant::Malloc, false) => RT_MAC_SIBLING,
        (true, _, _) => &[],
        (false, Variant::Malloc, false) => RT_MALLOC,
        (false, Variant::Malloc, true) => RT_MALLOC_COUNT,
        (false, Variant::Rust, false) => RT_RUST,
        (false, Variant::Rust, true) => RT_RUST_COUNT,
    };
    if !have || bytes.is_empty() {
        return Err(Error::new(
            "target_runtime_missing",
            format!(
                "no embedded runtime for target {} variant {}{} (embedded: {})",
                target.public,
                variant.name(),
                if count { "+count" } else { "" },
                EMBEDDED_TARGET
            ),
        ));
    }
    Ok(bytes)
}
