pub fn kdf_verdict(object: bool, n_integer: bool, n: i64, r: i64, p: i64, salt_string: bool, salt_units: i64) -> i64
{
    if !object || !n_integer || n < 32768 || n > 262144 { return -3; }
    if (n & (n - 1)) != 0 || r != 8 || p != 1 { return -3; }
    if !salt_string || salt_units < 16 || salt_units > 256 { return -3; }
    return 0;
}

pub fn scrypt_maxmem(n: i64, r: i64) -> i64
{
    let needed: i64 = 256 * n * r;
    let base: i64 = 256 * 1024 * 1024;
    let cap: i64 = 576 * 1024 * 1024;
    if needed < base { return base; }
    if needed > cap { return cap; }
    return needed;
}

pub fn vault_aad(id: &str) -> String
{
    let mut out = String::new();
    out.push_str("lair-sync-vault|");
    out.push_str(id);
    return out;
}

pub fn file_aad(vault: &str, kind: &str, file: &str) -> String
{
    let mut out = String::new();
    out.push_str("lair-sync|");
    out.push_str(vault);
    out.push_str("|");
    out.push_str(kind);
    out.push_str("|");
    out.push_str(file);
    return out;
}

pub fn item_name_text(kind: &str, id: &str) -> String
{
    let mut out = String::new();
    out.push_str(kind);
    out.push_str(":");
    out.push_str(id);
    return out;
}

// Host event: 0 success, 1 authentication failure, 2 gunzip failure.
pub fn file_layout(bytes: i64, event: i64) -> i64
{
    if bytes < 28 || event == 1 { return -2; }
    if event == 2 { return -4; }
    return bytes - 28;
}

pub fn reason_code(reason: &str) -> i64
{
    if reason == "passphrase" { return -1; }
    if reason == "format" { return -2; }
    if reason == "params" { return -3; }
    if reason == "size" { return -4; }
    return 0;
}
