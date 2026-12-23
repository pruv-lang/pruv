//! Hand-Rust UI frame. `core` and `layout` hold the parts written as plain data, the shape a Pruv port keeps;
//! the binary (`main.rs`, `text.rs`) is the platform glue (winit, wgpu, vello, parley).
pub mod core;
pub mod layout;
