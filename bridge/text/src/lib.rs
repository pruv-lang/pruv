//! Trusted text calls: canonical composition, compatibility decomposition, full
//! lowercase mapping, JavaScript number formatting and WHATWG URL parsing.

use unicode_normalization::{is_nfc, UnicodeNormalization};
use url::{Position, Url};

/// Whether `text` is already in Normalization Form C.
pub fn nfc_same(text: &str) -> bool {
    is_nfc(text)
}

/// Normalization Form C, as JavaScript `normalize('NFC')`.
pub fn nfc(text: &str) -> String {
    text.nfc().collect()
}

/// Normalization Form KD, as JavaScript `normalize('NFKD')`.
pub fn nfkd(text: &str) -> String {
    text.nfkd().collect()
}

/// The text of JavaScript `String(x)` (ECMAScript Number::toString, radix 10).
/// At most 25 bytes.
pub fn js_number_to_string(x: f64) -> String {
    ryu_js::Buffer::new().format(x).to_owned()
}

/// The text of `js_number_to_string` written into `out` at `at`, with no allocation. Returns its length (at
/// most 25); `out` has to hold that many bytes there.
pub fn js_number_write(out: &mut [u8], at: i64, x: f64) -> i64 {
    let mut buffer = ryu_js::Buffer::new();
    let text = buffer.format(x).as_bytes();
    let at = at as usize;
    out[at..at + text.len()].copy_from_slice(text);
    text.len() as i64
}

/// Default full lowercase mapping with the final-sigma rule, as JavaScript `toLowerCase()`.
pub fn lowercase(text: &str) -> String {
    text.to_lowercase()
}

/// WHATWG URL parse, as JavaScript `new URL(text)`. Empty when it does not parse.
/// Otherwise six fields joined by '\n' (a parsed URL never holds a raw newline):
/// scheme, host with a non-default port (`URL.host`), hostname (`URL.hostname`), path, query, fragment.
/// Query and fragment are without '?' and '#', empty when absent.
pub fn url_parts(text: &str) -> String {
    let Ok(url) = Url::parse(text) else { return String::new() };
    let hostname = url.host_str().unwrap_or("");
    let host = match url.port() {
        Some(port) => format!("{hostname}:{port}"),
        None => hostname.to_owned(),
    };
    [url.scheme(), &host, hostname, url.path(), url.query().unwrap_or(""), url.fragment().unwrap_or("")].join("\n")
}

/// A parsed URL: `href` is the serialised URL (always ASCII) and the other
/// fields are byte offsets into it. SPEC.md tells how to read the parts.
#[derive(Debug, Clone, PartialEq)]
pub struct UrlSpans {
    pub href: String,
    pub scheme_end: i64,
    pub user_start: i64,
    pub user_end: i64,
    pub host_start: i64,
    pub host_end: i64,
    pub path_start: i64,
    pub path_end: i64,
    pub query_end: i64,
}

/// WHATWG URL parse; SPEC.md lists where it differs from JavaScript. `None` when it does not parse.
/// The parser's buffer moves into `href`, so nothing is copied.
pub fn url_parse(text: &str) -> Option<UrlSpans> {
    let url = Url::parse(text).ok()?;
    let at = |position: Position| url[..position].len() as i64;
    let scheme_end = at(Position::AfterScheme);
    let user_start = at(Position::BeforeUsername);
    let user_end = at(Position::AfterUsername);
    let host_start = at(Position::BeforeHost);
    let host_end = at(Position::AfterHost);
    let path_start = at(Position::BeforePath);
    let path_end = at(Position::AfterPath);
    let query_end = at(Position::AfterQuery);
    Some(UrlSpans {
        href: url.into(),
        scheme_end,
        user_start,
        user_end,
        host_start,
        host_end,
        path_start,
        path_end,
        query_end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_like_javascript() {
        assert_eq!(lowercase("ΑΣ Σ İ ǅ Ⅷ Ａ"), "ας σ i\u{307} ǆ ⅷ ａ");
        assert!(!nfc_same("\u{1112}\u{1161}\u{11ab}"));
        assert_eq!(nfc("\u{1112}\u{1161}\u{11ab}"), "\u{d55c}");
    }

    /// The expected strings are what `normalize('NFKD')` gives in Node.
    #[test]
    fn decomposes_like_javascript() {
        for (text, out) in [
            ("", ""),
            ("plain-name.1", "plain-name.1"),
            ("\u{d55c}", "\u{1112}\u{1161}\u{11ab}"),
            ("caf\u{e9}", "cafe\u{301}"),
            ("\u{fb01}\u{2460}\u{ff21}\u{b2}\u{2122}", "fi1A2TM"),
            ("\u{212b}\u{a0}\u{bd}", "A\u{30a} 1\u{2044}2"),
            // Canonical order: the dot below (class 220) comes before the acute (230).
            ("a\u{301}\u{323}", "a\u{323}\u{301}"),
        ] {
            assert_eq!(nfkd(text), out, "{text}");
        }
    }

    /// The expected strings are what `String(x)` gives in Node.
    #[test]
    fn numbers_like_javascript() {
        for (x, out) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (-1e21, "-1e+21"),
            (1.2345e25, "1.2345e+25"),
            (1e-6, "0.000001"),
            (1e-7, "1e-7"),
            (-1.5e-7, "-1.5e-7"),
            (9_007_199_254_740_992.0, "9007199254740992"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
            (f64::from_bits(1), "5e-324"),
            // The largest subnormal.
            (
                f64::from_bits(0x000f_ffff_ffff_ffff),
                "2.225073858507201e-308",
            ),
            // The longest form.
            (-0.000001234567890123456_7, "-0.0000012345678901234567"),
            (f64::NAN, "NaN"),
            (f64::INFINITY, "Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            let text = js_number_to_string(x);
            assert_eq!(text, out);
            assert!(text.len() <= 25, "{text}");
        }
    }

    #[test]
    fn parses_like_javascript() {
        assert_eq!(url_parts("HTTPS://Ex.COM:443/a/?utm_x=1&b#/r"), "https\nex.com\nex.com\n/a/\nutm_x=1&b\n/r");
        assert_eq!(url_parts("http://[::1]:8080"), "http\n[::1]:8080\n[::1]\n/\n\n");
        assert_eq!(url_parts("http://한국.kr/"), "http\nxn--3e0b707e.kr\nxn--3e0b707e.kr\n/\n\n");
        assert_eq!(url_parts("not a url"), "");
    }

    /// The expected strings are what `new URL(text).href` gives in Node; `None` where it throws.
    /// The vendored parser carries the fixes (NOTICE.md).
    #[test]
    fn keeps_what_javascript_keeps() {
        for (text, href) in [
            ("file:////foo", Some("file:////foo")),
            ("file://localhost//a//../..", Some("file:////")),
            ("file:.//p", Some("file:////p")),
            ("file://host//x", Some("file://host//x")),
            ("file:///a:\t x", Some("file:///a:%20x")),
            ("data:a ?x", Some("data:a%20?x")),
            ("data:a  #x", Some("data:a %20#x")),
            ("data:a \t?x", Some("data:a%20?x")),
            ("data:a b ", Some("data:a b")),
            ("a://:@/x", None),
            ("a://@", None),
            ("a://:@?q", None),
            ("a://@h/x", Some("a://h/x")),
            // The bidi rule reaches only a label that holds a right-to-left character.
            ("https://3com.xn--4dbc.com/", Some("https://3com.xn--4dbc.com/")),
            ("https://_dmarc.xn--4dbc.com/", Some("https://_dmarc.xn--4dbc.com/")),
            ("https://1.xn--4dbc.com/", Some("https://1.xn--4dbc.com/")),
            ("https://3com.\u{5d0}.com/", Some("https://3com.xn--4db.com/")),
            ("https://a-.\u{5d0}/", Some("https://a-.xn--4db/")),
            // Such a label may start with a digit, '_' or '-', and end a left-to-right label.
            ("https://_\u{5d0}.com/", Some("https://xn--_-0hc.com/")),
            ("https://1\u{5d0}.com/", Some("https://xn--1-0hc.com/")),
            ("https://-\u{5d0}.com/", Some("https://xn----0hc.com/")),
            ("https://a\u{5d0}.com/", Some("https://xn--a-0hc.com/")),
            ("https://xn--a-0hc.com/", Some("https://xn--a-0hc.com/")),
            ("https://xn--_-0hc.com/", Some("https://xn--_-0hc.com/")),
            ("https://\u{660}.com/", Some("https://xn--8hb.com/")),
            // A label with a joiner skips the rule.
            ("https://\u{628}\u{200c}\u{628}_.com/", Some("https://xn--_-0mca526x.com/")),
            ("https://\u{627}\u{628}_.com/", None),
            ("https://\u{5d0}_.com/", None),
            ("https://\u{5d0}a.com/", None),
            ("https://\u{5d0}1\u{661}.com/", None),
            ("https://1\u{5d0}\u{661}.com/", None),
            ("https://a\u{5d0}b.com/", None),
        ] {
            assert_eq!(url_parse(text).map(|u| u.href).as_deref(), href, "{text}");
            assert_eq!(url_parts(text).is_empty(), href.is_none(), "{text}");
        }
    }

    #[test]
    fn differs_from_javascript_where_spec_says() {
        for (text, href) in [
            ("http://a/C:/..", Some("http://a/C:/")),
            ("http://a/C:/../x", Some("http://a/C:/x")),
            ("file:////C:/..", Some("file:////C:/")),
            ("file:///a:b/..", Some("file:///")),
            // Node's joiner check is shorter: only the first joiner of a label, and
            // for U+200C a joining letter anywhere on both sides of it.
            ("http://a\u{94d}\u{200c}\u{200c}", None),
            ("http://\u{628}a\u{200c}\u{628}", None),
            // Node's bidi and joining tables lack these code points, so it throws.
            ("http://\u{c5c}\u{5d0}", Some("http://xn--4db564a/")),
            ("http://\u{7ca}\u{200c}\u{7ca}", Some("http://xn--lsba347p/")),
            ("http://xn--xn--http", Some("http://xn--xn--http/")),
        ] {
            assert_eq!(url_parse(text).map(|u| u.href).as_deref(), href, "{text}");
        }
        // A label over the Punycode length limit is refused.
        assert!(url_parse(&format!("http://{}", "\u{e9}".repeat(1001))).is_none());
    }

    /// Each input keeps the offset contract that SPEC.md promises.
    #[test]
    fn spans_keep_their_contract() {
        for text in [
            "https://u:p@a/?#",
            "https://u@a",
            "https://:p@a/",
            "https://@a/",
            "http://a?",
            "http://a#",
            "http://a:80/x?q=1#f",
            "http://a:8080",
            "http://[::1]:1/",
            "http://한국.kr/길?값=1#끝",
            "file:///",
            "file://host/x",
            "mailto:a@b",
            "data:,x",
            "web+demo:/.//x",
            "non-spec://h ost",
            "ssh://ü:ñ@h/",
            "a:",
            "file:////foo",
            "file:////C:/a",
            "data:a ?x",
            "a://:@/x",
            "a://u:@h/",
            "web+demo:/a/..//x",
        ] {
            let Some(u) = url_parse(text) else {
                assert!(Url::parse(text).is_err(), "{text}");
                continue;
            };
            let url = Url::parse(text).unwrap();
            let ends = [
                u.scheme_end,
                u.user_start,
                u.user_end,
                u.host_start,
                u.host_end,
                u.path_start,
                u.path_end,
                u.query_end,
                u.href.len() as i64,
            ];
            assert!(u.href.is_ascii(), "{text}");
            assert_eq!(u.href, url.as_str());
            assert!(ends[0] > 0 && ends[0] < ends[1], "{text} {ends:?}");
            assert!(ends.windows(2).all(|w| w[0] <= w[1]), "{text} {ends:?}");
            let h = u.href.as_bytes();
            let cut = |a: i64, b: i64| &u.href[a as usize..b as usize];
            assert_eq!(h[u.scheme_end as usize], b':');
            assert_eq!(cut(0, u.scheme_end), url.scheme());
            assert_eq!(cut(u.user_start, u.user_end), url.username());
            let password = u.user_end < u.host_start && h[u.user_end as usize] == b':';
            assert_eq!(
                password.then(|| cut(u.user_end + 1, u.host_start - 1)),
                url.password(),
                "{text}"
            );
            assert_eq!(cut(u.host_start, u.host_end), url.host_str().unwrap_or(""));
            assert_eq!(cut(u.path_start, u.path_end), url.path());
            let query = u.path_end < u.query_end;
            assert!(!query || h[u.path_end as usize] == b'?', "{text}");
            assert_eq!(query.then(|| cut(u.path_end + 1, u.query_end)), url.query());
            let fragment = u.query_end < u.href.len() as i64;
            assert!(!fragment || h[u.query_end as usize] == b'#', "{text}");
            assert_eq!(
                fragment.then(|| cut(u.query_end + 1, u.href.len() as i64)),
                url.fragment()
            );
        }
        assert_eq!(url_parse("not a url"), None);
    }
}
