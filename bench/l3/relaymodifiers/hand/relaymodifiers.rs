#[derive(Clone, Copy)]
pub enum Modifier {
    Shift,
    Control,
    Alt,
    Meta,
}

pub fn modifiers_of(
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
    local_mac: bool,
    host_mac: bool,
) -> Vec<Modifier> {
    let mut modifiers = Vec::new();
    if shift {
        modifiers.push(Modifier::Shift);
    }
    let swap = local_mac != host_mac;
    if ctrl {
        modifiers.push(if swap {
            Modifier::Meta
        } else {
            Modifier::Control
        });
    }
    if alt {
        modifiers.push(Modifier::Alt);
    }
    if meta {
        modifiers.push(if swap {
            Modifier::Control
        } else {
            Modifier::Meta
        });
    }
    modifiers
}
