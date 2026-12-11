#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Down,
    Up,
    Other,
}

pub struct Modifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
}

pub fn should_observe(key: Key, modifiers: Modifiers) -> bool {
    if key == Key::Other {
        return false;
    }
    !(modifiers.alt || modifiers.ctrl || modifiers.meta || modifiers.shift)
}

pub fn destination(key: Key, eligible: bool, count: usize, current: Option<usize>) -> Option<usize> {
    if !eligible || count == 0 {
        return None;
    }
    match key {
        Key::Down => match current {
            None => Some(0),
            Some(i) => Some(if i < count - 1 { i + 1 } else { i }),
        },
        Key::Up => match current {
            None => Some(count - 1),
            Some(i) => Some(if i > 0 { i - 1 } else { i }),
        },
        Key::Other => None,
    }
}
