//! Trusted text calls: canonical composition, full lowercase mapping and WHATWG URL parsing.

use unicode_normalization::{is_nfc, UnicodeNormalization};
use url::Url;

/// Whether `text` is already in Normalization Form C.
pub fn nfc_same(text: &str) -> bool {
    is_nfc(text)
}

/// Normalization Form C, as JavaScript `normalize('NFC')`.
pub fn nfc(text: &str) -> String {
    text.nfc().collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_like_javascript() {
        assert_eq!(lowercase("ΑΣ Σ İ ǅ Ⅷ Ａ"), "ας σ i\u{307} ǆ ⅷ ａ");
        assert!(!nfc_same("\u{1112}\u{1161}\u{11ab}"));
        assert_eq!(nfc("\u{1112}\u{1161}\u{11ab}"), "\u{d55c}");
    }

    #[test]
    fn parses_like_javascript() {
        assert_eq!(url_parts("HTTPS://Ex.COM:443/a/?utm_x=1&b#/r"), "https\nex.com\nex.com\n/a/\nutm_x=1&b\n/r");
        assert_eq!(url_parts("http://[::1]:8080"), "http\n[::1]:8080\n[::1]\n/\n\n");
        assert_eq!(url_parts("http://한국.kr/"), "http\nxn--3e0b707e.kr\nxn--3e0b707e.kr\n/\n\n");
        assert_eq!(url_parts("not a url"), "");
    }
}
