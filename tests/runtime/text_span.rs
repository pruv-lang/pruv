fn main() {
    for s in ["", "a\nb\n", "é\n한𐐀\n\0", "🙂🙂"] {
        let mut offsets: Vec<_> = s.char_indices().map(|x| x.0).collect();
        offsets.push(s.len());
        let offset = |n: i64| offsets.get(n as usize).copied().unwrap_or(s.len()) as i64;
        for a in 0..=offsets.len() as i64 {
            for b in (a..=offsets.len() as i64).chain([i64::MAX]) {
                let (lo, hi) = (offset(a), offset(b));
                assert_eq!(sol::span(s, a, b), (lo, hi));
                let hit = s[lo as usize..hi as usize].rfind('\n');
                assert_eq!(sol::window(s, a, b), hit.map_or(hi, |i| lo + i as i64));
            }
        }
        for lo in 0..=s.len() {
            for hi in lo..=s.len() {
                for b in [0, 10, 128, 169, 240, 255] {
                    let want = (lo..hi).rev().find(|&i| s.as_bytes()[i] == b).unwrap_or(hi);
                    assert_eq!(sol::last(s, b as i64, lo as i64, hi as i64), want as i64);
                }
            }
        }
    }
    println!("text span ok");
}
