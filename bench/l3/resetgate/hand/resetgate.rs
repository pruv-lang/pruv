pub fn consume_gate(has_sender: bool, is_default: bool, default_kind: i64, found: bool, found_engine_ok: bool,
                    provider: bool, provider_invalid: bool, blocked: bool, closing: bool, locked: bool,
                    count_known: bool, count: i64, busy: bool) -> i64 {
    if !has_sender { return 5; }
    if is_default {
        if default_kind != 0 { return 5; }
    } else {
        if !found || !found_engine_ok { return 7; }
        if provider || provider_invalid { return 5; }
    }
    if blocked || closing || locked { return 7; }
    if !count_known { return 7; }
    if count <= 0 { return 2; }
    if busy { return 6; }
    -1
}

pub fn limits_read(closing: bool, count_known: bool) -> bool {
    !closing && count_known
}

pub fn after_send(threw: bool, outcome: i64, closing: bool, count_known: bool) -> i64 {
    let mut code = outcome;
    if threw { code = 4; }
    if code == 5 { return 15; }
    if limits_read(closing, count_known) { return code * 3 + 2; }
    code * 3 + 1
}
