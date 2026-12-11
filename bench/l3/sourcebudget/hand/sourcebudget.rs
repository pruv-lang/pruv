// The locale adapter renders the selected note from these owned values.
#[derive(Clone, Copy)]
pub struct Context {
    pub max: f64,
    pub tokens: f64,
}

pub struct Execution {
    pub engine: String,
    pub account: Option<String>,
}

pub struct Turn {
    pub execution: Option<Execution>,
    pub context: Option<Context>,
}

pub struct Binding {
    pub slot: String,
    pub thread_id: Option<String>,
}

pub enum Note {
    Unknown,
    Known(f64, f64),
}

pub enum Wire {
    Unknown,
    Known(f64, f64),
}

pub struct Budget {
    pub chars: f64,
    pub known: bool,
    pub note: Note,
    pub wire: Wire,
}

pub fn thread_slot(engine: &str, account: &Option<String>) -> String {
    let mut slot = String::from(engine);
    if let Some(id) = account {
        if !id.is_empty() {
            slot.push_str(":");
            slot.push_str(id);
        }
    }
    slot
}

fn has_thread(bindings: &Vec<Binding>, slot: &str) -> bool {
    for index in 0..bindings.len() {
        let binding = &bindings[index];
        if binding.slot == slot {
            if let Some(id) = &binding.thread_id {
                return !id.is_empty();
            }
            return false;
        }
    }
    false
}

fn last_context(prior: &Vec<Turn>, slot: &str) -> Option<Context> {
    let mut index = prior.len();
    while index > 0 {
        index -= 1;
        let turn = &prior[index];
        if let Some(context) = turn.context {
            if let Some(exec) = &turn.execution {
                if thread_slot(&exec.engine, &exec.account) == slot {
                    return Some(context);
                }
            }
        }
    }
    None
}

pub fn source_budget(
    temporary: bool,
    bindings: &Vec<Binding>,
    slot: &str,
    prior: &Vec<Turn>,
) -> Budget {
    let mut context = None;
    if !temporary && has_thread(bindings, slot) {
        context = last_context(prior, slot);
    }
    budget_for_context(context)
}

fn budget_for_context(context: Option<Context>) -> Budget {
    if let Some(context) = context {
        if context.max > 0.0 && context.tokens >= 0.0 {
            let room = (context.max - context.tokens - context.max * 0.25).floor();
            let chars = if room <= 0.0 {
                0.0
            } else if room > 80000.0 {
                80000.0
            } else {
                room
            };
            let display_room = if room <= 0.0 { 0.0 } else { room };
            return Budget {
                chars,
                known: true,
                note: Note::Known(display_room, chars),
                wire: Wire::Known(display_room, chars),
            };
        }
    }
    Budget { chars: 40000.0, known: false, note: Note::Unknown, wire: Wire::Unknown }
}
