pub fn address_submit_mode(
    has_tab: bool,
    lock: &str,
    has_owner: bool,
    owner: &str,
    takeover: u8,
) -> u8 {
    if !lock.is_empty() {
        return 0;
    }
    if has_tab && (!(has_owner && !owner.is_empty()) || takeover == 2) {
        return 1;
    }
    2
}
