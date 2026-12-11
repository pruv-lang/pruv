#[derive(Clone, Copy)]
enum Settlement {
    Pending,
    Responded(f64),
    Fallback,
}

enum Event {
    Answer,
    Cancel,
    Failure,
    LoadFailure,
    Ignored,
}

pub struct Choices {
    pub count: usize,
    pub default_id: f64,
    pub cancel_id: f64,
}

pub struct Verdict {
    pub kind: i64,
    pub response: f64,
    pub checkbox_checked: bool,
}

fn valid_index(numeric: bool, value: f64, count: usize) -> Option<f64> {
    if numeric && value.fract() == 0.0 && value >= 0.0 && value < count as f64 {
        Some(value)
    } else {
        None
    }
}

#[inline(never)]
pub fn choices(button_count: usize, default_numeric: bool, default_value: f64,
               cancel_numeric: bool, cancel_value: f64) -> Choices {
    let count = if button_count == 0 { 1 } else { button_count };
    let default_id = match valid_index(default_numeric, default_value, count) {
        Some(id) => id,
        None => 0.0,
    };
    let cancel_id = match valid_index(cancel_numeric, cancel_value, count) {
        Some(id) => id,
        None => if count == 1 || default_id != 0.0 { 0.0 } else { 1.0 },
    };
    Choices { count, default_id, cancel_id }
}

fn decide(previous: Settlement, event: Event, count: usize, cancel_id: f64,
          numeric: bool, value: f64, main_frame: bool) -> Settlement {
    match previous {
        Settlement::Pending => {}
        _ => return previous,
    }
    match event {
        Event::Answer => match valid_index(numeric, value, count) {
            Some(id) => Settlement::Responded(id),
            None => Settlement::Pending,
        },
        Event::Cancel => Settlement::Responded(cancel_id),
        Event::Failure => Settlement::Fallback,
        Event::LoadFailure => if main_frame { Settlement::Fallback } else { Settlement::Pending },
        Event::Ignored => Settlement::Pending,
    }
}

fn verdict(state: Settlement) -> Verdict {
    match state {
        Settlement::Pending => Verdict { kind: 0, response: 0.0, checkbox_checked: false },
        Settlement::Responded(id) => Verdict { kind: 1, response: id, checkbox_checked: false },
        Settlement::Fallback => Verdict { kind: 2, response: 0.0, checkbox_checked: false },
    }
}

#[inline(never)]
pub fn start(preaborted: bool, cancel_id: f64) -> Verdict {
    verdict(if preaborted { Settlement::Responded(cancel_id) } else { Settlement::Pending })
}

#[inline(never)]
pub fn step(previous_kind: i64, previous_value: f64, event_kind: i64, count: usize,
            cancel_id: f64, numeric: bool, value: f64, main_frame: bool) -> Verdict {
    let previous = match previous_kind {
        1 => Settlement::Responded(previous_value),
        2 => Settlement::Fallback,
        _ => Settlement::Pending,
    };
    let event = match event_kind {
        1 => Event::Answer,
        2 => Event::Cancel,
        3 => Event::Failure,
        4 => Event::LoadFailure,
        _ => Event::Ignored,
    };
    verdict(decide(previous, event, count, cancel_id, numeric, value, main_frame))
}
