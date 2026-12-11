// Synthetic canvas metrics shared by all native judge lanes.
use std::cell::RefCell;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricsContext {
    queries: RefCell<Vec<String>>,
}

impl MetricsContext {
    pub fn take_queries(&self) -> Vec<String> {
        self.queries.take()
    }
}

pub fn measure_text(ctx: &MetricsContext, text: &str) -> f64 {
    ctx.queries.borrow_mut().push(text.to_owned());
    let mut width = 0.0;
    let mut previous = None;
    for scalar in text.chars() {
        width += match scalar {
            'A' | 'V' => 6.0,
            ' ' | '\t' => 2.0,
            '\r' | '\u{0301}' | '\u{200d}' | '\u{fe0f}' => 0.0,
            '🦀' | '🙂' | '🚀' => 14.0,
            _ => 4.0,
        };
        if previous == Some('A') && scalar == 'V' {
            width -= 3.0;
        }
        previous = Some(scalar);
    }
    width
}
