#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Codex, Claude, Grok, Agy, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLimit { Stop, Wait, Fallback }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note { NoTarget, SingleEngine }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub engine: Engine,
    pub model: String,
    pub account: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub engine: Engine,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub auto_resume: bool,
    pub on_limit: OnLimit,
    pub overload_fallback: bool,
    pub start_fallback: Option<bool>,
    pub chat_account_switch: Option<bool>,
    pub order: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    pub settings: Settings,
    pub start_fallback_note: Option<Note>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub auto_resume: Option<bool>,
    pub on_limit: Option<OnLimit>,
    pub overload_fallback: Option<bool>,
    pub start_fallback: Option<bool>,
    pub chat_account_switch: Option<bool>,
    pub order: Option<Vec<Step>>,
    pub order_add: Option<Vec<Step>>,
    pub order_remove: Option<Vec<Target>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineProblem { InvalidLine }

fn same_account(left: &Option<String>, right: &Option<String>) -> bool {
    match left {
        Some(account) => match right {
            Some(other) => account == other,
            None => false,
        },
        None => match right {
            Some(_) => false,
            None => true,
        },
    }
}

pub fn removal_index(order: &Vec<Step>, target: &Target) -> Option<usize> {
    let n = order.len();
    let mut first: Option<usize> = None;
    let mut i = 0;
    while i < n {
        let step = &order[i];
        if step.engine == target.engine && step.model == target.model {
            if let Some(at) = first {
                if !same_account(&step.account, &order[at].account) {
                    return None;
                }
            } else {
                first = Some(i);
            }
        }
        i += 1;
    }
    first
}

pub fn apply_recovery_patch(current: &Current, patch: &Patch) -> Result<Settings, LineProblem> {
    if patch.order.is_some() && (patch.order_add.is_some() || patch.order_remove.is_some()) {
        return Err(LineProblem::InvalidLine);
    }

    let mut order = patch.order.as_ref().unwrap_or(&current.settings.order).clone();
    if let Some(removals) = &patch.order_remove {
        for target in removals {
            let index = removal_index(&order, target).ok_or(LineProblem::InvalidLine)?;
            order.remove(index);
        }
    }
    if let Some(additions) = &patch.order_add {
        order.extend_from_slice(additions);
    }

    Ok(Settings {
        auto_resume: patch.auto_resume.unwrap_or(current.settings.auto_resume),
        on_limit: patch.on_limit.unwrap_or(current.settings.on_limit),
        overload_fallback: patch.overload_fallback.unwrap_or(current.settings.overload_fallback),
        start_fallback: patch.start_fallback.or(current.settings.start_fallback),
        chat_account_switch: patch.chat_account_switch.or(current.settings.chat_account_switch),
        order,
    })
}
