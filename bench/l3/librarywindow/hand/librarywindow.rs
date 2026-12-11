#[derive(Clone, Copy)]
pub enum LayoutMode {
    List,
    Grid,
}

// The host resolves focus to an item index and handles empty-list DOM cleanup.
pub fn wanted(
    top: f64,
    host_top: f64,
    height: f64,
    stride: f64,
    n: usize,
    cols: usize,
    mode: LayoutMode,
    focus: Option<usize>,
) -> Vec<usize> {
    if n == 0 {
        return Vec::new();
    }

    let overscan = match mode {
        LayoutMode::List => 4.0,
        LayoutMode::Grid => 1.0,
    };
    let view_top = top - host_top;
    let final_row = n.div_ceil(cols) - 1;
    let first_row = ((view_top / stride).floor() - overscan).max(0.0);
    let last_row = (((view_top + height) / stride).floor() + overscan).min(final_row as f64);

    let from = if first_row > final_row as f64 {
        n - 1
    } else {
        first_row as usize * cols
    };
    let to = if last_row < 0.0 {
        None
    } else if last_row == final_row as f64 {
        Some(n - 1)
    } else {
        Some((last_row as usize + 1) * cols - 1)
    };

    let mut wanted = Vec::new();
    if let Some(to) = to {
        for index in from..=to {
            wanted.push(index);
        }
    }
    if let Some(index) = focus {
        if index < from {
            wanted.insert(0, index);
        } else if to.is_none_or(|to| index > to) {
            wanted.push(index);
        }
    }
    wanted
}
