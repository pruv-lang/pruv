//! Runs probe.pruv over the cases check.py wrote, built with foreign checks on and off.
//! Arguments: the case file, and the file this writes the results to.
mod checked;
mod generated;

fn word(blob: &[u8], at: &mut usize, width: usize) -> u64 {
    let mut value = [0u8; 8];
    value[..width].copy_from_slice(&blob[*at..*at + width]);
    *at += width;
    u64::from_le_bytes(value)
}

fn plain_limit(_out: &mut [u8], data: &[u8], entries: i64, _piece: i64) -> i64 {
    generated::tar_limit(data, entries)
}

fn strict_limit(_out: &mut [u8], data: &[u8], entries: i64, _piece: i64) -> i64 {
    checked::tar_limit(data, entries)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let blob = std::fs::read(&args[1]).unwrap();
    let mut results = Vec::new();
    let mut out = vec![0u8; 1 << 24];
    let mut again = vec![0u8; 1 << 24];
    let mut at = 0;
    let mut cases = 0;
    while at < blob.len() {
        let kind = word(&blob, &mut at, 1);
        let budget = word(&blob, &mut at, 8) as i64;
        let piece = word(&blob, &mut at, 4) as i64;
        let len = word(&blob, &mut at, 8) as usize;
        let data = &blob[at..at + len];
        at += len;
        // Kind 2 asks only whether the archive fits `budget` entries.
        let (plain, strict): (fn(&mut [u8], &[u8], i64, i64) -> i64, fn(&mut [u8], &[u8], i64, i64) -> i64) =
            match kind {
                0 => (generated::zip_dump, checked::zip_dump),
                1 => (generated::tar_dump, checked::tar_dump),
                3 => (generated::link_dump, checked::link_dump),
                _ => (plain_limit, strict_limit),
            };
        let code = plain(&mut out, data, budget, piece);
        assert_eq!(strict(&mut again, data, budget, piece), code, "case {cases}");
        let made = code.max(0) as usize;
        assert_eq!(out[..made], again[..made], "case {cases}");
        // An output one byte short is refused, not overrun.
        if code > 0 {
            assert_eq!(plain(&mut again[..made - 1], data, budget, piece), -11, "case {cases}");
        }
        results.extend_from_slice(&code.to_le_bytes());
        results.extend_from_slice(&out[..made]);
        cases += 1;
    }
    std::fs::write(&args[2], &results).unwrap();
}
