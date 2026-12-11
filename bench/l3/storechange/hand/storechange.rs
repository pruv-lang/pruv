pub fn same_store(kind: u8, changed_key: &str, key: &str, mode: u8) -> bool {
    if kind == 4 {
        return true;
    }
    if kind == 0 {
        return changed_key == key;
    }
    changed_key == key || mode == 2
}
