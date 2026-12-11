pub enum RequestDecision { InvalidPort, Off, Reserved, On }

pub fn request_decision(on: bool, requested: Option<i64>) -> RequestDecision {
    if let Some(port) = requested {
        if port < 1 || port > 65535 { return RequestDecision::InvalidPort; }
    }
    if !on { return RequestDecision::Off; }
    if let Some(port) = requested {
        if port == 8448 { return RequestDecision::Reserved; }
    }
    return RequestDecision::On;
}

pub fn serve_gate(running: bool, same_on: bool, same_port: bool) -> i64 {
    if !running { return 0; }
    if same_on && same_port { return 1; }
    return 2;
}

pub fn off_save(origin_present: bool, phase_ready: bool, listed: bool) -> i64 {
    if origin_present && phase_ready && listed { return 1; }
    return 0;
}

pub fn moving_stage(port_given: bool, mark_present: bool, mark_port_differs: bool) -> i64 {
    if port_given && mark_present && mark_port_differs { return 1; }
    return 0;
}

pub fn moving_verdict(old_phase: i64, old_owned: bool) -> i64 {
    if old_phase == 6 && old_owned { return 1; }
    if old_phase != 7 && old_phase != 6 && old_phase != 5 { return 2; }
    return 3;
}

pub fn peek_verdict(moving: bool, peek_phase: i64, peek_origin_present: bool, in_addresses: bool, replacing: bool, count: i64, max: i64) -> i64 {
    if moving && peek_phase != 7 { return 1; }
    if peek_phase == 7 && peek_origin_present && !in_addresses && !replacing && count >= max { return 2; }
    return 0;
}

pub fn close_verdict(closed_phase: i64) -> i64 {
    if closed_phase == 7 { return 0; }
    if closed_phase == 1 { return 1; }
    return 2;
}

pub fn reopen_needed(moved: bool, served_phase: i64) -> i64 {
    if moved && served_phase != 6 { return 1; }
    return 0;
}

pub fn reopen_verdict(back_phase: i64, old_origin_listed: bool) -> i64 {
    if back_phase != 6 && old_origin_listed { return 2; }
    return 1;
}

pub fn open_ok(served_phase: i64, origin_present: bool) -> i64 {
    if served_phase == 6 && origin_present { return 1; }
    return 0;
}

pub fn patch_plan(old_origin_listed: bool, has_new: bool, count: i64, max: i64, enabled: bool, serve_port_differs: bool, binding_hits: bool) -> i64 {
    let mut plan: i64 = 0;
    if old_origin_listed {
        plan = 1;
    } else if !has_new {
        if count < max { plan = 2; }
        else { plan = 4; }
    }
    if !enabled { plan = plan + 8; }
    if serve_port_differs { plan = plan + 16; }
    if binding_hits { plan = plan + 32; }
    if old_origin_listed || (!has_new && count < max) || !enabled || serve_port_differs || binding_hits {
        plan = plan + 64;
    }
    return plan;
}

pub fn replace_origin(list: &[i64], from: i64, to: i64) -> Vec<i64> {
    let n: usize = list.len();
    let mut out: Vec<i64> = Vec::with_capacity(n);
    let mut i: usize = 0;
    while i < n {
        let mut value: i64 = list[i];
        if value == from { value = to; }
        let mut seen: bool = false;
        let mut j: usize = 0;
        let size: usize = out.len();
        while !seen && j < size {
            if out[j] == value { seen = true; }
            j = j + 1;
        }
        if !seen { out.push(value); }
        i = i + 1;
    }
    return out;
}

pub fn bindings_rebind(tailscale_flags: &[i64], origin_ids: &[i64], old: i64, new_id: i64) -> Vec<i64> {
    let n: usize = tailscale_flags.len();
    let mut out: Vec<i64> = Vec::with_capacity(n);
    let mut i: usize = 0;
    while i < n {
        let mut code: i64 = 1;
        if tailscale_flags[i] != 0 {
            let mut value: i64 = origin_ids[i];
            if value == old {
                value = new_id;
                code = 2;
            }
            let mut j: usize = 0;
            while code != 0 && j < i {
                let mut earlier: i64 = origin_ids[j];
                if earlier == old { earlier = new_id; }
                if tailscale_flags[j] != 0 && earlier == value { code = 0; }
                j = j + 1;
            }
        }
        out.push(code);
        i = i + 1;
    }
    return out;
}
