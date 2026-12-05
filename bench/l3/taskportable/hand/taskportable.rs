use std::collections::HashSet;

pub struct TriggerPlan { pub needs: i64, pub use_link: bool }
pub struct DefinitionPlan { pub keep: i64, pub needs: i64, pub chat_same: bool }
pub struct ActionPlan { pub needs: i64, pub deliver: i64 }

pub fn need_code(name: &str) -> i64 {
    if name == "projectPath" { return 0; }
    if name == "on.sessionId" { return 1; }
    if name == "on.scheduleId" { return 2; }
    if name == "on.cwd" { return 3; }
    if name == "deliver.sessionId" { return 4; }
    return -1;
}

fn need_name(code: i64) -> &'static str {
    if code == 0 { return "projectPath"; }
    if code == 1 { return "on.sessionId"; }
    if code == 2 { return "on.scheduleId"; }
    if code == 3 { return "on.cwd"; }
    return "deliver.sessionId";
}

fn seen_name(seen: &HashSet<&str>, name: &str) -> bool {
    return seen.contains(name);
}

pub fn needs_list(carried: &Vec<String>, added: i64) -> Vec<i64> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    let mut i: usize = 0;
    while i < carried.len() {
        let fresh = seen.insert(carried[i].as_str());
        if fresh {
            out.push(i as i64);
        }
        i = i + 1;
    }
    let mut code: i64 = 0;
    let mut bit: i64 = 1;
    while code < 5 {
        let name = need_name(code);
        if (added / bit) % 2 == 1 && !seen_name(&seen, name) {
            out.push(-(code + 1));
        }
        code = code + 1;
        bit = bit * 2;
    }
    return out;
}

pub fn portable_trigger(source: i64, has_session: bool, schedule_id: &str, link_found: bool, has_cwd: bool) -> TriggerPlan {
    let use_link = source == 1 && schedule_id.len() > 0 && link_found;
    let needs = if source == 0 && has_session { 2 }
        else if source == 1 && !use_link { 4 }
        else if source == 2 && has_cwd { 8 }
        else { 0 };
    return TriggerPlan { needs: needs, use_link: use_link };
}

pub fn script_mask(url: &str, profile: &str, has_on: bool) -> i64 {
    return (if url.len() > 0 { 1 } else { 0 }) + (if profile.len() > 0 { 2 } else { 0 }) + (if has_on { 4 } else { 0 });
}

pub fn definition_mask(has_effort: bool, has_account: bool, has_project_id: bool, isolation: bool,
                       precheck: bool, local: bool, script: bool, stop: bool, chat: bool, has_notify_parent: bool) -> i64 {
    return (if has_effort { 1 } else { 0 }) + (if has_account { 2 } else { 0 }) + (if has_project_id { 4 } else { 0 })
        + (if isolation { 8 } else { 0 }) + (if precheck { 16 } else { 0 }) + (if local { 32 } else { 0 })
        + (if script { 64 } else { 0 }) + (if stop { 128 } else { 0 }) + (if chat { 256 } else { 0 })
        + (if has_notify_parent { 512 } else { 0 });
}

pub fn portable_definition(keys: i64, project_path: &str, chat_same: bool) -> DefinitionPlan {
    let keep = keys - 4 * ((keys / 4) % 2) - 1024 * ((keys / 1024) % 2);
    let needs = if project_path.len() > 0 { 1 } else { 0 };
    return DefinitionPlan { keep: keep, needs: needs, chat_same: (keys / 256) % 2 == 1 && chat_same };
}

pub fn portable_action(has_deliver: bool, has_prefix: bool) -> ActionPlan {
    if !has_deliver { return ActionPlan { needs: 0, deliver: 0 }; }
    return ActionPlan { needs: 16, deliver: if has_prefix { 2 } else { 1 } };
}
