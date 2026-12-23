//! Single synchronous search slot per thread. Tokens never cross an await.
use regress::{Flags, Regex, Scratch, Searched};
use std::cell::RefCell;

#[derive(Default)]
struct Slot {
    compiled: Option<(Vec<u16>, i64, bool, Regex)>,
    generation: i64,
    /// Whether `scratch` holds the match of token `generation`.
    found: bool,
    scratch: Scratch,
    names: Vec<Vec<u16>>,
}
thread_local! { static SLOT: RefCell<Slot> = RefCell::default(); }

impl Slot {
    fn compile(&mut self, pat: &[u16], bits: i64, unicode: bool) -> Result<&Regex, i64> {
        self.found = false;
        if !self
            .compiled
            .as_ref()
            .is_some_and(|(p, b, u, _)| p == pat && *b == bits && *u == unicode)
        {
            let flags = Flags {
                icase: bits & 1 != 0,
                multiline: bits & 2 != 0,
                dot_all: bits & 4 != 0,
                unicode: bits & 8 != 0,
                unicode_sets: bits & 16 != 0,
                ..Flags::default()
            };
            let units = pat.iter().copied();
            let regex = if unicode {
                Regex::from_unicode(
                    char::decode_utf16(units).map(|c| {
                        c.map(u32::from)
                            .unwrap_or_else(|e| u32::from(e.unpaired_surrogate()))
                    }),
                    flags,
                )
            } else {
                Regex::from_unicode(units.map(u32::from), flags)
            }
            .map_err(|_| -3i64)?;
            self.names = regex
                .group_names()
                .iter()
                .map(|n| n.encode_utf16().collect())
                .collect();
            self.compiled = Some((pat.to_vec(), bits, unicode, regex));
        }
        Ok(&self.compiled.as_ref().unwrap().3)
    }
}

pub fn re_check(pat: &[u16], flags: i64, unicode: bool) -> i64 {
    SLOT.with_borrow_mut(|s| s.compile(pat, flags, unicode).map_or_else(|e| e, |_| 0))
}

type Search = fn(&Regex, &[u16], usize, u64, bool, &mut Scratch) -> Searched;
fn find(
    pat: &[u16],
    flags: i64,
    text: &[u16],
    (start, budget): (i64, i64),
    (unicode, anchored): (bool, bool),
    search: Search,
) -> i64 {
    SLOT.with_borrow_mut(|s| {
        if let Err(e) = s.compile(pat, flags, unicode) {
            return e;
        }
        let Some(next) = s.generation.checked_add(1) else {
            return -4;
        };
        let re = &s.compiled.as_ref().unwrap().3;
        match search(re, text, start as usize, budget as u64, anchored, &mut s.scratch) {
            Searched::NoMatch => -1,
            Searched::BudgetExhausted => -2,
            Searched::Match => {
                s.generation = next;
                s.found = true;
                next
            }
        }
    })
}
pub fn re_find_utf16(pat: &[u16], flags: i64, text: &[u16], start: i64, budget: i64) -> i64 {
    find(pat, flags, text, (start, budget), (true, false), Regex::search_utf16)
}
pub fn re_find_ucs2(pat: &[u16], flags: i64, text: &[u16], start: i64, budget: i64) -> i64 {
    find(pat, flags, text, (start, budget), (false, false), Regex::search_ucs2)
}
pub fn re_at_utf16(pat: &[u16], flags: i64, text: &[u16], start: i64, budget: i64) -> i64 {
    find(pat, flags, text, (start, budget), (true, true), Regex::search_utf16)
}
pub fn re_at_ucs2(pat: &[u16], flags: i64, text: &[u16], start: i64, budget: i64) -> i64 {
    find(pat, flags, text, (start, budget), (false, true), Regex::search_ucs2)
}
fn read(tok: i64, f: impl FnOnce(&Slot) -> i64) -> i64 {
    SLOT.with_borrow(|s| {
        if s.found && s.generation == tok {
            f(s)
        } else {
            -2
        }
    })
}
pub fn re_groups(tok: i64) -> i64 {
    read(tok, |s| s.scratch.spans().len() as i64 - 1)
}
pub fn re_span(tok: i64, g: i64, end: bool) -> i64 {
    read(tok, |s| {
        s.scratch
            .spans()
            .get(g as usize)
            .cloned()
            .flatten()
            .map_or(-1, |r| if end { r.end } else { r.start } as i64)
    })
}
pub fn re_name_unit(tok: i64, g: i64, k: i64) -> i64 {
    read(tok, |s| {
        s.names
            .get((g as usize).wrapping_sub(1))
            .and_then(|n| n.get(k as usize))
            .copied()
            .map_or(-1, i64::from)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_names_and_stale_tokens() {
        let p: Vec<_> = "(?<name>.)".encode_utf16().collect();
        let t: Vec<_> = "😀".encode_utf16().collect();
        let a = re_find_ucs2(&p, 0, &t, 0, 100);
        assert!(a >= 0);
        assert_eq!(re_span(a, 1, true), 1);
        assert_eq!(re_name_unit(a, 1, 0), 110);
        let b = re_find_utf16(&p, 8, &t, 0, 100);
        assert!(b > a);
        assert_eq!(re_groups(a), -2);
        assert_eq!(re_span(b, 0, true), 2);
        assert_eq!(re_find_utf16(&p, 8, &t, 2, 100), -1);
        assert_eq!(re_span(b, 0, false), -2);
    }
    #[test]
    fn budget_is_distinct_from_no_match() {
        let p: Vec<_> = "(a+)+$".encode_utf16().collect();
        let t: Vec<_> = ("a".repeat(50) + "b").encode_utf16().collect();
        assert_eq!(re_find_ucs2(&p, 0, &t, 0, 100), -2);
        assert_eq!(re_find_utf16(&p, 8, &t, 0, 100), -2);
    }
}
