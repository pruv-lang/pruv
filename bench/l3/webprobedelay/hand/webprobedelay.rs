pub fn next_probe_delay_ms(failures: u64) -> u64 {
    let exponent = if failures < 3 { failures } else { 3 };
    let base_ms = 4_000_u64;
    let delay_ms = base_ms << exponent;
    if delay_ms > 30_000 { 30_000 } else { delay_ms }
}
