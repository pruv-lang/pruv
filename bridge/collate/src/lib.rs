#![forbid(unsafe_code)]
use icu_collator::{
    options::{CollatorOptions, Strength},
    preferences::CollationNumericOrdering,
    Collator, CollatorBorrowed, CollatorPreferences,
};
use icu_locale_core::{LanguageIdentifier, Locale};
use std::cell::RefCell;
use std::sync::LazyLock;

static PLAIN: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    Collator::try_new(CollatorPreferences::default(), CollatorOptions::default())
        .expect("compiled root collation data")
});
static NUMERIC: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut prefs = CollatorPreferences::default();
    prefs.numeric_ordering = Some(CollationNumericOrdering::True);
    Collator::try_new(prefs, CollatorOptions::default()).expect("compiled root collation data")
});

static BASE: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    Collator::try_new(CollatorPreferences::default(), options)
        .expect("compiled root collation data")
});
static NUMERIC_BASE: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut prefs = CollatorPreferences::default();
    prefs.numeric_ordering = Some(CollationNumericOrdering::True);
    let mut options = CollatorOptions::default();
    options.strength = Some(Strength::Primary);
    Collator::try_new(prefs, options).expect("compiled root collation data")
});

#[inline]
pub fn root(a: &str, b: &str) -> i64 {
    PLAIN.compare(a, b) as i64
}
#[inline]
pub fn root_numeric(a: &str, b: &str) -> i64 {
    NUMERIC.compare(a, b) as i64
}

#[inline]
pub fn root_base(a: &str, b: &str) -> i64 {
    BASE.compare(a, b) as i64
}
#[inline]
pub fn root_numeric_base(a: &str, b: &str) -> i64 {
    NUMERIC_BASE.compare(a, b) as i64
}

thread_local! {
    // One collator per thread and mode, rebuilt only when the caller's locale changes.
    static LOCALE: [RefCell<Option<(String, CollatorBorrowed<'static>)>>; 4] = Default::default();
}

fn open(locale: &str, numeric: bool, base: bool) -> CollatorBorrowed<'static> {
    // An unparsable tag falls back to the root preferences, as an empty one does.
    let mut prefs = Locale::try_from_str(locale)
        .map(|l| CollatorPreferences::from(&l))
        .unwrap_or_default();
    if numeric {
        prefs.numeric_ordering = Some(CollationNumericOrdering::True);
    }
    let mut options = CollatorOptions::default();
    if base {
        options.strength = Some(Strength::Primary);
    }
    Collator::try_new(prefs, options).expect("compiled collation data")
}

fn with_locale<T>(locale: &str, numeric: bool, base: bool, f: impl FnOnce(&CollatorBorrowed<'static>) -> T) -> T {
    LOCALE.with(|slots| {
        let mut slot = slots[numeric as usize * 2 + base as usize].borrow_mut();
        match &*slot {
            Some((tag, c)) if tag == locale => f(c),
            _ => {
                let c = open(locale, numeric, base);
                let out = f(&c);
                *slot = Some((locale.to_owned(), c));
                out
            }
        }
    })
}

/// Sign-carrying comparison in the collation of `locale` (a BCP 47 tag; empty or invalid means root).
#[inline]
pub fn locale_compare(locale: &str, a: &str, b: &str, numeric: bool, base: bool) -> i64 {
    with_locale(locale, numeric, base, |c| c.compare(a, b) as i64)
}

/// Full lowercase of `text` in the language of `locale` (a BCP 47 tag; empty or invalid means root), the same
/// mapping as JS `toLocaleLowerCase(locale)`: Turkic and Lithuanian i rules, final sigma and other contexts included.
pub fn locale_lower(locale: &str, text: &str) -> String {
    let id = Locale::try_from_str(locale).map(|l| l.id).unwrap_or(LanguageIdentifier::UNKNOWN);
    icu_casemap::CaseMapper::new().lowercase_to_string(text, &id).into_owned()
}

/// Upper bound for `workers` in `locale_keys`, including the calling thread.
pub const MAX_KEY_WORKERS: i64 = 16;

/// ICU sort keys of every NUL-terminated name in `names`, concatenated in input order on up to
/// `workers` threads (the caller included; out of range means one). `ends` is replaced with the end
/// offset of each key. Byte order of two keys (then length) is the sign of `locale_compare`.
pub fn locale_keys(locale: &str, names: &str, numeric: bool, base: bool, workers: i64, ends: &mut Vec<i64>) -> Vec<u8> {
    ends.clear();
    let Some(body) = names.strip_suffix('\0') else { return Vec::new() };
    let workers = if (1..=MAX_KEY_WORKERS).contains(&workers) { workers as usize } else { 1 };
    // Cut the list into `workers` byte ranges at name boundaries.
    let bytes = body.as_bytes();
    let mut ranges = Vec::with_capacity(workers);
    let mut from = 0;
    for w in 1..=workers {
        let mut to = if w == workers { bytes.len() } else { (bytes.len() * w / workers).max(from) };
        while to < bytes.len() && bytes[to] != 0 {
            to += 1;
        }
        // Every range holds at least one (possibly empty) name.
        ranges.push(&body[from..to]);
        if to >= bytes.len() {
            break;
        }
        from = to + 1;
    }
    let keys = |part: &str| -> (Vec<u8>, Vec<i64>) {
        with_locale(locale, numeric, base, |c| {
            let mut out = Vec::with_capacity(part.len() + part.len() / 2);
            let mut cut = Vec::new();
            for s in part.split('\0') {
                let _ = c.write_sort_key_to(s, &mut out);
                cut.push(out.len() as i64);
            }
            (out, cut)
        })
    };
    let mut parts = if ranges.len() == 1 {
        vec![keys(ranges[0])]
    } else {
        std::thread::scope(|scope| {
            let helpers: Vec<_> = ranges[1..].iter().map(|&part| scope.spawn(move || keys(part))).collect();
            let mut parts = vec![keys(ranges[0])];
            parts.extend(helpers.into_iter().map(|h| h.join().unwrap_or_default()));
            parts
        })
    };
    let (mut out, first) = std::mem::take(&mut parts[0]);
    *ends = first;
    out.reserve_exact(parts[1..].iter().map(|p| p.0.len()).sum());
    for (bytes, cut) in parts.into_iter().skip(1) {
        let from = out.len() as i64;
        out.extend_from_slice(&bytes);
        ends.extend(cut.into_iter().map(|e| from + e));
    }
    out
}
