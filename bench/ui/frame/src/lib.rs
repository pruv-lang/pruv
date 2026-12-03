//! UI2 hand-Rust frame. `core` and `layout` are the parts Pruv will own (plain data, section 3 shape);
//! the binary (`main.rs`, `text.rs`) is the platform glue (winit, wgpu, vello, parley).
pub mod core;
pub mod layout;
