struct WheelState {
    pixels: f64,
    direction: i64,
    at: f64,
    pending: Option<f64>,
}

enum Action {
    None,
    ZoomIn,
    ZoomOut,
    Set(f64),
}

fn modifier_held(ctrl: bool, meta: bool, mac: bool) -> bool {
    ctrl || (mac && meta)
}

fn next_factor(current: f64, direction: i64) -> Option<f64> {
    let steps = [
        0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
    ];
    if direction > 0 {
        for &step in steps.iter() {
            if step > current + 0.000001 {
                return Some(step);
            }
        }
    } else {
        for &step in steps.iter().rev() {
            if step < current - 0.000001 {
                return Some(step);
            }
        }
    }
    None
}

fn step_once(state: &mut WheelState, reported: Option<f64>, in_browser: bool) -> Action {
    if in_browser {
        return if state.direction > 0 {
            Action::ZoomIn
        } else {
            Action::ZoomOut
        };
    }
    let current = match state.pending {
        Some(pending) => Some(pending),
        None => reported,
    };
    match current {
        Some(value) => match next_factor(value, state.direction) {
            Some(next) => {
                state.pending = Some(next);
                Action::Set(next)
            }
            None => Action::None,
        },
        None => Action::None,
    }
}

#[derive(Clone, Copy)]
pub struct Event {
    pub delta: f64,
    pub mode: i64,
    pub at: f64,
    pub ctrl: bool,
    pub meta: bool,
    pub mac: bool,
    pub excluded: bool,
    pub prevented: bool,
    pub has_view: bool,
    pub view_is_main: bool,
    pub browser_panel: bool,
}

fn on_wheel(state: &mut WheelState, reported: Option<f64>, event: Event) -> (bool, Action) {
    if !modifier_held(event.ctrl, event.meta, event.mac) {
        return (false, Action::None);
    }
    if event.excluded {
        state.pixels = 0.0;
        return (false, Action::None);
    }
    if event.prevented || event.delta == 0.0 {
        return (false, Action::None);
    }
    let direction = if event.delta < 0.0 { 1 } else { -1 };
    if direction != state.direction || event.at - state.at > 250.0 {
        state.pixels = 0.0;
    }
    state.direction = direction;
    state.at = event.at;
    let auxiliary = event.has_view && !event.view_is_main;
    let scale = if auxiliary {
        1.0
    } else {
        match reported {
            Some(value) => value,
            None => 1.0,
        }
    };
    let size = event.delta.abs() * scale;
    let in_browser = auxiliary || event.browser_panel;
    if event.mode != 0 || size >= 50.0 {
        state.pixels = 0.0;
        return (true, step_once(state, reported, in_browser));
    }
    state.pixels += size;
    if state.pixels < 50.0 {
        return (true, Action::None);
    }
    state.pixels -= 50.0;
    (true, step_once(state, reported, in_browser))
}

#[derive(Clone, Copy)]
pub struct ScalarState {
    pub pixels: f64,
    pub direction: i64,
    pub at: f64,
    pub has_pending: bool,
    pub pending: f64,
}

pub struct Outcome {
    pub state: ScalarState,
    pub prevent: bool,
    pub action: i64,
    pub factor: f64,
}

pub fn observe(input: ScalarState, has_reported: bool, reported: f64, event: Event) -> Outcome {
    let reported = if has_reported { Some(reported) } else { None };
    let mut state = WheelState {
        pixels: input.pixels,
        direction: input.direction,
        at: input.at,
        pending: if input.has_pending {
            Some(input.pending)
        } else {
            None
        },
    };
    let (prevent, action) = on_wheel(&mut state, reported, event);
    let (action, factor) = match action {
        Action::None => (0, 0.0),
        Action::ZoomIn => (1, 0.0),
        Action::ZoomOut => (-1, 0.0),
        Action::Set(next) => (2, next),
    };
    let (has_pending, pending) = match state.pending {
        Some(value) => (true, value),
        None => (false, 0.0),
    };
    Outcome {
        state: ScalarState {
            pixels: state.pixels,
            direction: state.direction,
            at: state.at,
            has_pending,
            pending,
        },
        prevent,
        action,
        factor,
    }
}
