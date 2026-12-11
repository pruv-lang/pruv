#![allow(dead_code, unused_variables)]
#[path = "solution.rs"]
mod solution;

fn main() {
    use solution::LayoutMode::{Grid, List};
    assert_eq!(solution::singleton(0.0, 1, List, None), vec![1]);
    assert_eq!(solution::singleton(4095.0, 32, Grid, Some(31)), vec![32]);
}
