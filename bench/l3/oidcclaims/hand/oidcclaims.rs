pub fn token_shape(token_len: i64, dots: i64, alg: i64, kid: i64, kid_len: i64) -> i64 {
    if dots != 2 || token_len > 16384 { return 1; }
    if alg != 1 && alg != 2 { return 2; }
    if kid != 0 && (kid != 1 || kid_len > 200) { return 3; }
    return 0;
}

fn alphabet_byte(b: u8) -> bool {
    return (65 <= b && b <= 90) || (97 <= b && b <= 122)
        || (48 <= b && b <= 57) || b == 45 || b == 95;
}

pub fn segment_alphabet_ok(segment: &str) -> bool {
    let n: usize = segment.len();
    let mut i: usize = 0;
    while i < n {
        if !alphabet_byte(segment.as_bytes()[i]) { return false; }
        i = i + 1;
    }
    return true;
}

fn email_space(email: &str, i: usize, n: usize) -> bool {
    let b: u8 = email.as_bytes()[i];
    if b <= 32 || b == 127 { return true; }
    if n - i < 2 { return false; }
    let second: u8 = email.as_bytes()[i + 1];
    if b == 194 && second == 160 { return true; }
    if n - i < 3 { return false; }
    let third: u8 = email.as_bytes()[i + 2];
    return (b == 225 && second == 154 && third == 128)
        || (b == 226 && second == 128 && ((128 <= third && third <= 138)
            || third == 168 || third == 169 || third == 175))
        || (b == 226 && second == 129 && third == 159)
        || (b == 227 && second == 128 && third == 128)
        || (b == 239 && second == 187 && third == 191);
}

pub fn email_clean(email: &str) -> bool {
    let n: usize = email.len();
    let mut i: usize = 0;
    while i < n {
        if email_space(email, i, n) { return false; }
        i = i + 1;
    }
    return true;
}

fn fold(b: u8) -> u8 {
    if 65 <= b && b <= 90 { return b + 32; }
    return b;
}

fn domain_equal(email: &str, start: usize, end: usize, domains: &str, lo: usize, hi: usize) -> bool {
    if end - start != hi - lo { return false; }
    let mut i: usize = 0;
    while i < end - start {
        if fold(email.as_bytes()[start + i]) != domains.as_bytes()[lo + i] { return false; }
        i = i + 1;
    }
    return true;
}

pub fn email_domain_ok(email: &str, domains: &str) -> bool {
    let n: usize = email.len();
    let limit: usize = domains.len();
    let mut start: usize = 0;
    let mut i: usize = n;
    while i > 0 {
        if email.as_bytes()[i - 1] == 64 {
            start = i;
            break;
        }
        i = i - 1;
    }
    if start == n { return false; }
    let mut lo: usize = 0;
    while lo < limit {
        let mut hi: usize = lo;
        while hi < limit && domains.as_bytes()[hi] != 10 {
            hi = hi + 1;
        }
        if domain_equal(email, start, n, domains, lo, hi) { return true; }
        if hi == limit { return false; }
        lo = hi + 1;
    }
    return false;
}

pub fn claims_verdict(iss_eq: bool, aud_count: i64, aud_has_client: bool, azp_present: bool,
    azp_eq: bool, exp_kind: i64, exp_s: i64, iat_kind: i64, iat_s: i64, now_ms: i64,
    nonce_ok: bool, sub_string: bool, sub_len: i64, email_string: bool, email_len: i64,
    clean: bool, verified: bool, restricted: bool, listed: bool) -> i64 {
    if !iss_eq { return 4; }
    if !aud_has_client { return 5; }
    if (aud_count > 1 || azp_present) && !azp_eq { return 6; }
    if exp_kind != 1 || exp_s * 1000 <= now_ms - 300000 { return 7; }
    if iat_kind != 1 || iat_s * 1000 >= now_ms + 300000 { return 8; }
    if !nonce_ok { return 9; }
    if !sub_string || sub_len == 0 || sub_len > 255 { return 10; }
    if restricted && (!email_string || email_len > 254 || !clean || !verified || !listed) { return 11; }
    return 0;
}

pub fn url_policy(scheme: i64, host: &str, has_credentials: bool, allow_http: bool) -> i64 {
    if has_credentials { return 12; }
    if scheme == 1 { return 0; }
    if scheme == 2 && allow_http
        && (host == "127.0.0.1" || host == "localhost" || host == "[::1]") { return 0; }
    return 13;
}
