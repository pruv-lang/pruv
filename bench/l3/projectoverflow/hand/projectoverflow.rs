#[repr(C)]
pub struct Visibility {
    pub tail_folded: bool,
    pub more_hidden: bool,
}

fn decide(total: f64, active_width: f64, width: f64, gap: f64, more: f64, tail: f64) -> Visibility {
    let remaining = width - tail;
    let tail_folded = total > remaining && active_width + gap + more > remaining;
    let mut available = remaining;
    if tail_folded {
        available = width;
    }
    Visibility {
        tail_folded,
        more_hidden: total <= available && !tail_folded,
    }
}

pub fn visibility(
    widths: &[f64], active: Option<usize>, width: f64, gap: f64, more: f64, tail: f64,
) -> Visibility {
    let mut total = 0.0;
    for (i, &button) in widths.iter().enumerate() {
        let mut step_gap = 0.0;
        if i != 0 {
            step_gap = gap;
        }
        total = total + button + step_gap;
    }
    let active_width = match active {
        Some(index) => widths[index],
        None => 0.0,
    };
    decide(total, active_width, width, gap, more, tail)
}
