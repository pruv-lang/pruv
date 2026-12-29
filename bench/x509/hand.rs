//! pkgs/x509 as hand Rust: the same types, borrowed slices, loops, limits and allocation sites, and the same
//! signature library. The comments of the package explain the rules; this file is only the baseline of run.py.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Ok,
    BadEncoding,
    UnsupportedVersion,
    SignatureAlgorithmMismatch,
    UnsupportedCriticalExtension,
    NotYetValid,
    Expired,
    UnknownIssuer,
    BadSignature,
    UnsupportedSignatureAlgorithm,
    CaUsedAsEndEntity,
    EndEntityUsedAsCa,
    PathLenExceeded,
    NameConstraintViolation,
    BadKeyUsage,
    BadPurpose,
    BudgetExceeded,
    BadName,
    NameMismatch,
    Distrusted,
}

use Verdict::BadEncoding;
type Result<T> = std::result::Result<T, Verdict>;

pub struct Der {
    pub bytes: Vec<u8>,
}

pub struct Anchor {
    pub subject: Vec<u8>,
    pub spki: Vec<u8>,
    pub name_constraints: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub enum NameKind {
    Dns,
    Ip,
}

// ---- DER

#[derive(Clone, Copy)]
struct Span {
    lo: usize,
    hi: usize,
}

impl Span {
    fn of<'a>(&self, b: &'a [u8]) -> &'a [u8] {
        &b[self.lo..self.hi]
    }
}

struct Tlv {
    tag: u8,
    lo: usize,
    hi: usize,
}

impl Tlv {
    fn span(&self) -> Span {
        Span { lo: self.lo, hi: self.hi }
    }
}

fn read_tlv(buf: &[u8], at: usize, end: usize) -> Result<Tlv> {
    if end - at < 2 {
        return Err(BadEncoding);
    }
    let tag = buf[at];
    if tag % 32 == 31 {
        return Err(BadEncoding);
    }
    let first = buf[at + 1];
    let mut lo = at + 2;
    let mut n = first as usize;
    if first == 129 {
        if end - at < 3 {
            return Err(BadEncoding);
        }
        n = buf[at + 2] as usize;
        if n < 128 {
            return Err(BadEncoding);
        }
        lo = at + 3;
    } else if first == 130 {
        if end - at < 4 {
            return Err(BadEncoding);
        }
        n = buf[at + 2] as usize * 256 + buf[at + 3] as usize;
        if n < 256 {
            return Err(BadEncoding);
        }
        lo = at + 4;
    } else if first >= 128 {
        return Err(BadEncoding);
    }
    if n > end - lo {
        return Err(BadEncoding);
    }
    Ok(Tlv { tag, lo, hi: lo + n })
}

fn expect(buf: &[u8], at: usize, end: usize, tag: u8) -> Result<Tlv> {
    let t = read_tlv(buf, at, end)?;
    if t.tag != tag {
        return Err(BadEncoding);
    }
    Ok(t)
}

fn only(buf: &[u8], at: usize, end: usize, tag: u8) -> Result<Tlv> {
    let t = expect(buf, at, end, tag)?;
    if t.hi != end {
        return Err(BadEncoding);
    }
    Ok(t)
}

fn next_is(buf: &[u8], at: usize, end: usize, tag: u8) -> bool {
    at < end && buf[at] == tag
}

fn integer_ok(v: &[u8]) -> bool {
    match v {
        [] => false,
        [_] => true,
        [a, b, ..] => !(*a == 0 && *b < 128) && !(*a == 255 && *b >= 128),
    }
}

fn oid_ok(v: &[u8]) -> bool {
    if v.last().is_none_or(|&b| b >= 128) {
        return false;
    }
    let mut start = true;
    for &b in v {
        if start && b == 128 {
            return false;
        }
        start = b < 128;
    }
    true
}

fn two_digits(buf: &[u8], at: usize) -> i64 {
    let a = buf[at] as i64 - 48;
    let b = buf[at + 1] as i64 - 48;
    if !(0..=9).contains(&a) || !(0..=9).contains(&b) {
        return -1;
    }
    a * 10 + b
}

fn days_in_month(month: i64, leap: bool) -> i64 {
    match month {
        2 => if leap { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_before_month(month: i64, leap: bool) -> i64 {
    const BEFORE: [i64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    BEFORE[month as usize - 1] + (leap && month > 2) as i64
}

fn time_value(buf: &[u8], tag: u8, lo: usize, hi: usize) -> Result<i64> {
    let (year, at) = if tag == 23 && hi - lo == 13 {
        let yy = two_digits(buf, lo);
        if yy < 0 {
            return Err(BadEncoding);
        }
        (if yy >= 50 { 1900 + yy } else { 2000 + yy }, lo + 2)
    } else if tag == 24 && hi - lo == 15 {
        let century = two_digits(buf, lo);
        let yy = two_digits(buf, lo + 2);
        if century < 0 || yy < 0 {
            return Err(BadEncoding);
        }
        (century * 100 + yy, lo + 4)
    } else {
        return Err(BadEncoding);
    };
    let month = two_digits(buf, at);
    let day = two_digits(buf, at + 2);
    let hour = two_digits(buf, at + 4);
    let minute = two_digits(buf, at + 6);
    let second = two_digits(buf, at + 8);
    if buf[at + 10] != b'Z' || year < 1970 || !(1..=12).contains(&month) {
        return Err(BadEncoding);
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    if day < 1 || day > days_in_month(month, leap) || !(0..=23).contains(&hour) || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        return Err(BadEncoding);
    }
    let before = year - 1;
    let leaps = before / 4 - before / 100 + before / 400 - 477;
    let days = (year - 1970) * 365 + leaps + days_before_month(month, leap) + day - 1;
    Ok(days * 86400 + hour * 3600 + minute * 60 + second)
}

// ---- certificates

#[derive(Clone, Copy)]
struct Cert {
    tbs: Span,
    sig_alg: Span,
    signature: Span,
    issuer: Span,
    subject: Span,
    spki: Span,
    san: Span,
    eku: Span,
    constraints: Span,
    not_before: i64,
    not_after: i64,
    path_len: Option<u8>,
    key_usage: Option<u8>,
    is_ca: bool,
    unknown_critical: bool,
}

fn set_ordered(a: &[u8], b: &[u8]) -> bool {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
        i += 1;
    }
    while i < a.len() {
        if a[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

fn attribute_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    let Ok(oid) = expect(buf, lo, hi, 6) else { return false };
    if !oid_ok(oid.span().of(buf)) {
        return false;
    }
    match read_tlv(buf, oid.hi, hi) {
        Ok(v) => v.hi == hi && (v.tag < 32 || v.tag >= 64 || v.tag == 48 || v.tag == 49),
        Err(_) => false,
    }
}

fn name_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    let mut at = lo;
    while at < hi {
        let Ok(set) = expect(buf, at, hi, 49) else { return false };
        if set.lo == set.hi {
            return false;
        }
        let mut item = set.lo;
        let mut previous = set.lo;
        while item < set.hi {
            let Ok(attribute) = expect(buf, item, set.hi, 48) else { return false };
            if !attribute_ok(buf, attribute.lo, attribute.hi) {
                return false;
            }
            if item > set.lo && !set_ordered(&buf[previous..item], &buf[item..attribute.hi]) {
                return false;
            }
            previous = item;
            item = attribute.hi;
        }
        at = set.hi;
    }
    true
}

fn general_name_tag(tag: u8) -> bool {
    matches!(tag, 160 | 129 | 130 | 163 | 164 | 165 | 134 | 135 | 136)
}

fn general_names_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    let mut at = lo;
    while at < hi {
        match read_tlv(buf, at, hi) {
            Ok(name) if general_name_tag(name.tag) => at = name.hi,
            _ => return false,
        }
    }
    true
}

fn subtrees_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    if lo == hi {
        return false;
    }
    let mut at = lo;
    while at < hi {
        let Ok(subtree) = expect(buf, at, hi, 48) else { return false };
        match read_tlv(buf, subtree.lo, subtree.hi) {
            Ok(base) if base.hi == subtree.hi && general_name_tag(base.tag) => {}
            _ => return false,
        }
        at = subtree.hi;
    }
    true
}

fn constraints_ok(buf: &[u8], lo: usize, hi: usize) -> Result<bool> {
    if lo == hi {
        return Ok(false);
    }
    let mut at = lo;
    for tag in [160, 161] {
        if next_is(buf, at, hi, tag) {
            let list = expect(buf, at, hi, tag)?;
            if !subtrees_ok(buf, list.lo, list.hi) {
                return Ok(false);
            }
            at = list.hi;
        }
    }
    Ok(at == hi)
}

fn purposes_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    if lo == hi {
        return false;
    }
    let mut at = lo;
    while at < hi {
        match expect(buf, at, hi, 6) {
            Ok(oid) if oid_ok(oid.span().of(buf)) => at = oid.hi,
            _ => return false,
        }
    }
    true
}

fn key_usage_bits(v: &[u8]) -> Result<u8> {
    let Some((&unused, bits)) = v.split_first() else { return Err(BadEncoding) };
    if unused > 7 {
        return Err(BadEncoding);
    }
    let Some(&last) = bits.last() else {
        return if unused == 0 { Ok(0) } else { Err(BadEncoding) };
    };
    let step = 1u32 << unused;
    if last as u32 % step != 0 || last as u32 / step % 2 != 1 {
        return Err(BadEncoding);
    }
    Ok(bits[0])
}

fn basic_constraints(buf: &[u8], lo: usize, hi: usize, c: &mut Cert) -> Result<bool> {
    let mut at = lo;
    if next_is(buf, at, hi, 1) {
        let flag = expect(buf, at, hi, 1)?;
        if flag.span().of(buf) != [255] {
            return Ok(false);
        }
        c.is_ca = true;
        at = flag.hi;
    }
    if at < hi {
        let number = only(buf, at, hi, 2)?;
        let value = number.span().of(buf);
        if !integer_ok(value) || value[0] >= 128 {
            return Ok(false);
        }
        c.path_len = match *value {
            [n] | [0, n] => Some(n),
            _ => return Ok(false),
        };
    }
    Ok(true)
}

fn extension_kind(oid: &[u8]) -> usize {
    if let [85, 29, arc] = *oid {
        return match arc {
            15 => 1,
            17 => 2,
            19 => 3,
            30 => 4,
            31 => 5,
            37 => 6,
            _ => 0,
        };
    }
    if oid == [43, 6, 1, 4, 1, 214, 121, 2, 4, 2] {
        return 7;
    }
    0
}

fn extension(buf: &[u8], lo: usize, hi: usize, anchor: bool, c: &mut Cert, seen: &mut [bool; 8]) -> Result<bool> {
    let oid = expect(buf, lo, hi, 6)?;
    if !oid_ok(oid.span().of(buf)) {
        return Ok(false);
    }
    let mut at = oid.hi;
    let mut critical = false;
    if next_is(buf, at, hi, 1) {
        let flag = expect(buf, at, hi, 1)?;
        if flag.span().of(buf) != [255] {
            return Ok(false);
        }
        critical = true;
        at = flag.hi;
    }
    let value = only(buf, at, hi, 4)?;
    let kind = extension_kind(oid.span().of(buf));
    if kind == 0 {
        if critical {
            c.unknown_critical = true;
        }
        return Ok(true);
    }
    if seen[kind] {
        return Ok(false);
    }
    seen[kind] = true;
    match kind {
        5 => {
            only(buf, value.lo, value.hi, 48)?;
        }
        7 => {
            only(buf, value.lo, value.hi, 4)?;
        }
        1 => {
            let bits = only(buf, value.lo, value.hi, 3)?;
            if !anchor {
                c.key_usage = Some(key_usage_bits(bits.span().of(buf))?);
            }
        }
        _ => {
            let inner = only(buf, value.lo, value.hi, 48)?;
            match kind {
                2 => {
                    if inner.lo == inner.hi || !general_names_ok(buf, inner.lo, inner.hi) {
                        return Ok(false);
                    }
                    c.san = inner.span();
                }
                3 => return basic_constraints(buf, inner.lo, inner.hi, c),
                4 => {
                    if !constraints_ok(buf, inner.lo, inner.hi)? {
                        return Ok(false);
                    }
                    c.constraints = inner.span();
                }
                _ => {
                    if !purposes_ok(buf, inner.lo, inner.hi) {
                        return Ok(false);
                    }
                    c.eku = inner.span();
                }
            }
        }
    }
    Ok(true)
}

fn algorithm_ok(buf: &[u8], lo: usize, hi: usize) -> bool {
    let Ok(oid) = expect(buf, lo, hi, 6) else { return false };
    if !oid_ok(oid.span().of(buf)) {
        return false;
    }
    oid.hi == hi || matches!(read_tlv(buf, oid.hi, hi), Ok(parameter) if parameter.hi == hi)
}

fn parse(buf: &[u8], anchor: bool) -> Result<Cert> {
    let outer = only(buf, 0, buf.len(), 48)?;
    let tbs = expect(buf, outer.lo, outer.hi, 48)?;
    let alg = expect(buf, tbs.hi, outer.hi, 48)?;
    let sig = only(buf, alg.hi, outer.hi, 3)?;
    if sig.lo == sig.hi || buf[sig.lo] != 0 {
        return Err(BadEncoding);
    }
    if !algorithm_ok(buf, alg.lo, alg.hi) {
        return Err(BadEncoding);
    }

    let mut at = tbs.lo;
    let mut v1 = true;
    if next_is(buf, at, tbs.hi, 160) {
        let wrap = expect(buf, at, tbs.hi, 160)?;
        let version = only(buf, wrap.lo, wrap.hi, 2)?;
        if version.span().of(buf) != [2] {
            return Err(Verdict::UnsupportedVersion);
        }
        at = wrap.hi;
        v1 = false;
    }
    if v1 && !anchor {
        return Err(Verdict::UnsupportedVersion);
    }
    let serial = expect(buf, at, tbs.hi, 2)?;
    if !integer_ok(serial.span().of(buf)) {
        return Err(BadEncoding);
    }
    let inner = expect(buf, serial.hi, tbs.hi, 48)?;
    if inner.span().of(buf) != alg.span().of(buf) {
        return Err(Verdict::SignatureAlgorithmMismatch);
    }
    let issuer = expect(buf, inner.hi, tbs.hi, 48)?;
    if !name_ok(buf, issuer.lo, issuer.hi) {
        return Err(BadEncoding);
    }
    let validity = expect(buf, issuer.hi, tbs.hi, 48)?;
    let from = read_tlv(buf, validity.lo, validity.hi)?;
    let until = read_tlv(buf, from.hi, validity.hi)?;
    if until.hi != validity.hi {
        return Err(BadEncoding);
    }
    let not_before = time_value(buf, from.tag, from.lo, from.hi)?;
    let not_after = time_value(buf, until.tag, until.lo, until.hi)?;
    let subject = expect(buf, validity.hi, tbs.hi, 48)?;
    if !name_ok(buf, subject.lo, subject.hi) {
        return Err(BadEncoding);
    }
    let spki = expect(buf, subject.hi, tbs.hi, 48)?;
    let key_alg = expect(buf, spki.lo, spki.hi, 48)?;
    if !algorithm_ok(buf, key_alg.lo, key_alg.hi) {
        return Err(BadEncoding);
    }
    let key = only(buf, key_alg.hi, spki.hi, 3)?;
    if key.lo == key.hi || buf[key.lo] != 0 {
        return Err(BadEncoding);
    }

    let none = Span { lo: 0, hi: 0 };
    let mut c = Cert {
        tbs: Span { lo: outer.lo, hi: tbs.hi },
        sig_alg: alg.span(),
        signature: Span { lo: sig.lo + 1, hi: sig.hi },
        issuer: issuer.span(),
        subject: subject.span(),
        spki: spki.span(),
        san: none,
        eku: none,
        constraints: none,
        not_before,
        not_after,
        path_len: None,
        key_usage: None,
        is_ca: false,
        unknown_critical: false,
    };

    if spki.hi < tbs.hi {
        if v1 {
            return Err(BadEncoding);
        }
        let wrap = only(buf, spki.hi, tbs.hi, 163)?;
        let list = only(buf, wrap.lo, wrap.hi, 48)?;
        if list.lo == list.hi {
            return Err(BadEncoding);
        }
        let mut seen = [false; 8];
        let mut item = list.lo;
        while item < list.hi {
            let one = expect(buf, item, list.hi, 48)?;
            if !extension(buf, one.lo, one.hi, anchor, &mut c, &mut seen)? {
                return Err(BadEncoding);
            }
            item = one.hi;
        }
    }
    Ok(c)
}

// ---- names

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Asked,
    Permitted,
    Excluded,
}

enum DnsMatch {
    Yes,
    No,
    BadPresented,
    BadReference,
}

// A last label of "0x" and hex digits reads like a number.
fn hex_last_label(id: &[u8]) -> bool {
    let id = id.strip_suffix(b".").unwrap_or(id);
    let label = id.rsplit(|&b| b == b'.').next().unwrap_or(id);
    matches!(label, [b'0', b'x' | b'X', rest @ ..] if rest.iter().all(u8::is_ascii_hexdigit))
}

fn dns_id_ok(id: &[u8], asked: bool, constraint: bool, wildcard: bool) -> bool {
    let n = id.len();
    if n > 253 {
        return false;
    }
    if constraint && n == 0 {
        return true;
    }
    let star = wildcard && n > 0 && id[0] == b'*';
    let mut i = 0;
    let mut dots = 0;
    if star {
        if n < 2 || id[1] != b'.' {
            return false;
        }
        dots = 1;
        i = 2;
    }
    if i >= n {
        return false;
    }
    let mut label = 0;
    let mut numeric = false;
    let mut hyphen = false;
    while i < n {
        match id[i] {
            b'.' => {
                dots += 1;
                if label == 0 && (!constraint || i != 0 || star) {
                    return false;
                }
                if hyphen {
                    return false;
                }
                label = 0;
            }
            b => {
                if b == b'-' {
                    if label == 0 {
                        return false;
                    }
                    numeric = false;
                    hyphen = true;
                } else if b.is_ascii_digit() {
                    if label == 0 {
                        numeric = true;
                    }
                    hyphen = false;
                } else if b.is_ascii_alphabetic() || b == b'_' {
                    numeric = false;
                    hyphen = false;
                } else {
                    return false;
                }
                if label == 63 {
                    return false;
                }
                label += 1;
            }
        }
        i += 1;
    }
    if label == 0 && !asked {
        return false;
    }
    if hyphen || numeric {
        return false;
    }
    if star {
        let labels = if label != 0 { dots + 1 } else { dots };
        if labels < 3 {
            return false;
        }
    }
    true
}

fn dns_matches(presented: &[u8], role: Role, reference: &[u8]) -> DnsMatch {
    use DnsMatch::{No, Yes};
    if !dns_id_ok(presented, false, false, true) {
        return DnsMatch::BadPresented;
    }
    let asked = role == Role::Asked;
    if !dns_id_ok(reference, asked, !asked, false) {
        return DnsMatch::BadReference;
    }
    let p = presented.len();
    let r = reference.len();
    let mut i = 0;
    let mut j = 0;
    if !asked && p > r {
        if r == 0 {
            return Yes;
        }
        if reference[0] == b'.' {
            i = p - r;
        } else {
            i = p - r - 1;
            if presented[i] != b'.' {
                return No;
            }
            i += 1;
        }
    }
    if i < p && presented[i] == b'*' && role != Role::Permitted {
        i += 1;
        loop {
            if j >= r {
                return No;
            }
            j += 1;
            if j < r && reference[j] == b'.' {
                break;
            }
        }
    }
    loop {
        if i >= p || j >= r || !presented[i].eq_ignore_ascii_case(&reference[j]) {
            return No;
        }
        i += 1;
        j += 1;
        if i == p {
            if presented[p - 1] == b'.' {
                return DnsMatch::BadPresented;
            }
            break;
        }
    }
    if j < r {
        if asked {
            if reference[j] != b'.' {
                return No;
            }
            j += 1;
        }
        if j < r {
            return No;
        }
    }
    Yes
}

fn find_dns(san: &[u8], name: &[u8]) -> Option<Span> {
    let mut at = 0;
    while at < san.len() {
        let entry = read_tlv(san, at, san.len()).ok()?;
        if entry.tag == 130 && matches!(dns_matches(entry.span().of(san), Role::Asked, name), DnsMatch::Yes) {
            return Some(entry.span());
        }
        at = entry.hi;
    }
    None
}

fn find_ip(san: &[u8], ip: &[u8]) -> Option<usize> {
    let mut at = 0;
    while at < san.len() {
        let entry = read_tlv(san, at, san.len()).ok()?;
        if entry.tag == 135 && entry.span().of(san) == ip {
            return Some(entry.lo);
        }
        at = entry.hi;
    }
    None
}

fn mask_byte_ok(m: u8) -> bool {
    matches!(m, 0 | 128 | 192 | 224 | 240 | 248 | 252 | 254 | 255)
}

// None when either is malformed.
fn ip_in_subtree(address: &[u8], base: &[u8]) -> Option<bool> {
    let n = address.len();
    if n != 4 && n != 16 {
        return None;
    }
    if (n == 4 && base.len() == 32) || (n == 16 && base.len() == 8) {
        return Some(false);
    }
    if (n == 4 && base.len() != 8) || (n == 16 && base.len() != 32) {
        return None;
    }
    let (net, masks) = base.split_at(n);
    let mut zero_seen = false;
    for ((&a, &b), &mask) in address.iter().zip(net).zip(masks) {
        if !mask_byte_ok(mask) || (zero_seen && mask != 0) {
            return None;
        }
        if mask != 255 {
            zero_seen = true;
        }
        if (a ^ b) & mask != 0 {
            return Some(false);
        }
    }
    Some(true)
}

fn name_allowed(constraints: &[u8], list: Span, excluded: bool, tag: u8, value: &[u8], left: &mut u32) -> Result<()> {
    let mut at = list.lo;
    let mut matched = false;
    let mut missed = false;
    while at < list.hi {
        if *left == 0 {
            return Err(Verdict::BudgetExceeded);
        }
        *left -= 1;
        let subtree = expect(constraints, at, list.hi, 48)?;
        let base = read_tlv(constraints, subtree.lo, subtree.hi)?;
        if base.hi != subtree.hi || !general_name_tag(base.tag) {
            return Err(BadEncoding);
        }
        let inside = match (tag, base.tag) {
            (130, 130) => {
                let role = if excluded { Role::Excluded } else { Role::Permitted };
                match dns_matches(value, role, base.span().of(constraints)) {
                    DnsMatch::Yes => Some(true),
                    DnsMatch::No => Some(false),
                    _ => return Err(BadEncoding),
                }
            }
            (135, 135) => Some(ip_in_subtree(value, base.span().of(constraints)).ok_or(BadEncoding)?),
            (164, 164) | (134, 134) => Some(excluded),
            (a, b) if a == b => return Err(Verdict::NameConstraintViolation),
            _ => None,
        };
        match inside {
            Some(true) => {
                if excluded {
                    return Err(Verdict::NameConstraintViolation);
                }
                matched = true;
            }
            Some(false) => missed = true,
            None => {}
        }
        at = subtree.hi;
    }
    if !excluded && missed && !matched {
        return Err(Verdict::NameConstraintViolation);
    }
    Ok(())
}

fn constraints_allow(constraints: &[u8], san: &[u8], left: &mut u32) -> Result<()> {
    let total = constraints.len();
    if total == 0 {
        return Ok(());
    }
    let mut at = 0;
    let mut permitted = Span { lo: 0, hi: 0 };
    let mut excluded = Span { lo: 0, hi: 0 };
    if next_is(constraints, at, total, 160) {
        let list = expect(constraints, at, total, 160)?;
        permitted = list.span();
        at = list.hi;
    }
    if next_is(constraints, at, total, 161) {
        let list = expect(constraints, at, total, 161)?;
        excluded = list.span();
        at = list.hi;
    }
    if at != total {
        return Err(BadEncoding);
    }
    let mut entry_at = 0;
    while entry_at < san.len() {
        let entry = read_tlv(san, entry_at, san.len())?;
        if !general_name_tag(entry.tag) {
            return Err(BadEncoding);
        }
        name_allowed(constraints, permitted, false, entry.tag, entry.span().of(san), left)?;
        name_allowed(constraints, excluded, true, entry.tag, entry.span().of(san), left)?;
        entry_at = entry.hi;
    }
    name_allowed(constraints, permitted, false, 164, &[], left)?;
    name_allowed(constraints, excluded, true, 164, &[], left)
}

// ---- signatures

fn rsa_pkcs1_hash(a: &[u8]) -> u8 {
    if a.len() != 13 && a.len() != 11 {
        return 0;
    }
    if a[..10] != [6, 9, 42, 134, 72, 134, 247, 13, 1, 1] {
        return 0;
    }
    if a.len() == 13 && !(a[11] == 5 && a[12] == 0) {
        return 0;
    }
    if !(11..=13).contains(&a[10]) {
        return 0;
    }
    a[10] - 10
}

fn rsa_pss_hash(a: &[u8]) -> u8 {
    if a.len() != 65 {
        return 0;
    }
    let hash = a[27];
    if !(1..=3).contains(&hash) {
        return 0;
    }
    const SALT: [u8; 3] = [32, 48, 64];
    const HEAD: [u8; 27] = [6, 9, 42, 134, 72, 134, 247, 13, 1, 1, 10, 48, 52, 160, 15, 48, 13, 6, 9, 96, 134, 72, 1, 101, 3, 4, 2];
    const MIDDLE: [u8; 29] = [5, 0, 161, 28, 48, 26, 6, 9, 42, 134, 72, 134, 247, 13, 1, 1, 8, 48, 13, 6, 9, 96, 134, 72, 1, 101, 3, 4, 2];
    const TAIL: [u8; 6] = [5, 0, 162, 3, 2, 1];
    if a[..27] != HEAD || a[28..57] != MIDDLE || a[57] != hash || a[58..64] != TAIL || a[64] != SALT[hash as usize - 1] {
        return 0;
    }
    hash
}

fn algorithm(sig_alg: &[u8], key_alg: &[u8]) -> i64 {
    const ED25519: [u8; 5] = [6, 3, 43, 101, 112];
    if key_alg == ED25519 {
        return if sig_alg == ED25519 { 11 } else { 0 };
    }
    if key_alg == [6, 9, 42, 134, 72, 134, 247, 13, 1, 1, 1, 5, 0] {
        let v15 = rsa_pkcs1_hash(sig_alg);
        if v15 != 0 {
            return 4 + v15 as i64;
        }
        let pss = rsa_pss_hash(sig_alg);
        return if pss != 0 { 7 + pss as i64 } else { 0 };
    }
    const P256: [u8; 19] = [6, 7, 42, 134, 72, 206, 61, 2, 1, 6, 8, 42, 134, 72, 206, 61, 3, 1, 7];
    const P384: [u8; 15] = [6, 7, 42, 134, 72, 206, 61, 2, 1, 6, 5, 43, 129, 4, 0];
    let mut curve = 0;
    if key_alg == P256 {
        curve = 1;
    }
    if key_alg.len() == 16 && key_alg[..15] == P384 && key_alg[15] == 34 {
        curve = 3;
    }
    if curve == 0 || sig_alg.len() != 10 || sig_alg[..9] != [6, 8, 42, 134, 72, 206, 61, 4, 3] {
        return 0;
    }
    match sig_alg[9] {
        2 => curve,
        3 => curve + 1,
        _ => 0,
    }
}

enum Signature {
    Valid,
    Invalid,
    Unsupported,
}

fn verify_signature(sig_alg: &[u8], spki: &[u8], message: &[u8], signature: &[u8]) -> Signature {
    let n = spki.len();
    let Ok(alg) = expect(spki, 0, n, 48) else { return Signature::Unsupported };
    let Ok(key) = only(spki, alg.hi, n, 3) else { return Signature::Unsupported };
    if key.lo == key.hi || spki[key.lo] != 0 {
        return Signature::Unsupported;
    }
    let code = algorithm(sig_alg, alg.span().of(spki));
    if code == 0 {
        return Signature::Unsupported;
    }
    if pruv_x509::verify(code, &spki[key.lo + 1..key.hi], message, signature) {
        Signature::Valid
    } else {
        Signature::Invalid
    }
}

// ---- paths

const MAX_INTERMEDIATES: usize = 6;

struct Node {
    from: usize,
    cert: Cert,
}

struct Budget {
    signatures: u32,
    builds: u32,
    comparisons: u32,
}

fn allows_server(buf: &[u8], eku: Span) -> bool {
    if eku.lo == eku.hi {
        return true;
    }
    let mut at = eku.lo;
    while at < eku.hi {
        let Ok(oid) = expect(buf, at, eku.hi, 6) else { return false };
        if oid.span().of(buf) == [43, 6, 1, 5, 5, 7, 3, 1] {
            return true;
        }
        at = oid.hi;
    }
    false
}

fn check_validity(c: &Cert, now: i64) -> Result<()> {
    if now < c.not_before {
        return Err(Verdict::NotYetValid);
    }
    if now > c.not_after {
        return Err(Verdict::Expired);
    }
    if c.unknown_critical {
        return Err(Verdict::UnsupportedCriticalExtension);
    }
    Ok(())
}

// The keys webpki refuses wherever they stand (see pkgs/x509/distrust.pruv).
const DISTRUSTED_HEAD: [u8; 22] = [
    48, 16, 6, 7, 42, 134, 72, 206, 61, 2, 1, 6, 5, 43, 129, 4, 0, 34, 3, 98, 0, 4,
];
const DISTRUSTED_POINTS: [[u8; 96]; 8] = [
    [
        231, 158, 217, 192, 74, 151, 115, 196, 115, 94, 81, 17, 29, 168, 90, 194, 189, 94, 100, 171, 55, 75, 128, 225,
        44, 188, 32, 56, 236, 30, 79, 14, 59, 129, 47, 201, 133, 158, 30, 103, 175, 176, 78, 47, 139, 201, 127, 116,
        133, 186, 101, 170, 145, 30, 232, 164, 228, 91, 98, 213, 204, 3, 213, 107, 230, 120, 179, 195, 140, 180, 220, 147,
        124, 162, 70, 14, 35, 132, 83, 200, 146, 147, 93, 41, 212, 79, 145, 225, 86, 6, 182, 60, 206, 218, 180, 104,
    ],
    [
        58, 122, 120, 98, 200, 196, 77, 50, 77, 221, 105, 3, 58, 103, 130, 192, 239, 238, 254, 64, 85, 230, 138, 18,
        63, 160, 55, 27, 163, 189, 145, 148, 81, 78, 225, 114, 164, 51, 227, 99, 15, 2, 189, 24, 128, 55, 217, 229,
        20, 159, 155, 119, 219, 148, 162, 129, 223, 152, 123, 47, 234, 136, 139, 116, 189, 254, 143, 218, 76, 16, 153, 238,
        108, 161, 149, 102, 254, 62, 240, 229, 246, 176, 154, 85, 108, 204, 139, 165, 5, 97, 223, 27, 42, 68, 29, 1,
    ],
    [
        37, 219, 168, 90, 100, 211, 151, 218, 11, 16, 82, 233, 234, 84, 110, 72, 123, 239, 234, 156, 157, 157, 104, 160,
        197, 234, 220, 254, 239, 117, 166, 155, 181, 214, 252, 1, 244, 43, 251, 202, 110, 180, 11, 205, 100, 192, 118, 126,
        54, 255, 208, 93, 151, 168, 19, 197, 170, 12, 108, 149, 48, 231, 156, 245, 240, 134, 100, 104, 241, 56, 6, 66,
        10, 165, 200, 81, 132, 11, 30, 37, 37, 64, 231, 144, 228, 182, 84, 195, 133, 46, 214, 74, 241, 232, 101, 125,
    ],
    [
        45, 86, 232, 41, 166, 251, 130, 198, 74, 70, 151, 217, 96, 175, 149, 30, 144, 103, 174, 145, 249, 38, 211, 67,
        6, 218, 72, 168, 170, 235, 120, 105, 182, 166, 126, 109, 39, 66, 110, 4, 66, 170, 3, 179, 110, 25, 136, 223,
        246, 54, 81, 78, 225, 207, 7, 245, 186, 75, 63, 242, 160, 102, 69, 174, 125, 49, 213, 134, 106, 211, 26, 163,
        210, 70, 235, 11, 49, 119, 238, 153, 203, 117, 102, 197, 22, 206, 116, 128, 138, 102, 143, 145, 240, 196, 127, 202,
    ],
    [
        115, 137, 122, 160, 235, 60, 253, 202, 139, 18, 64, 47, 250, 240, 171, 196, 225, 33, 43, 175, 141, 238, 119, 138,
        201, 238, 45, 109, 184, 63, 172, 40, 12, 94, 5, 99, 138, 231, 162, 172, 215, 28, 50, 42, 142, 54, 28, 222,
        185, 246, 156, 67, 2, 185, 221, 141, 115, 209, 204, 108, 170, 178, 204, 10, 238, 78, 33, 108, 233, 121, 221, 81,
        138, 74, 244, 182, 38, 229, 104, 76, 221, 101, 128, 55, 237, 12, 133, 78, 76, 193, 47, 76, 248, 100, 109, 13,
    ],
    [
        19, 130, 81, 205, 82, 172, 146, 152, 193, 200, 170, 217, 119, 50, 29, 235, 151, 231, 9, 189, 11, 76, 160, 172,
        165, 93, 200, 173, 81, 220, 252, 157, 21, 137, 161, 89, 126, 58, 81, 32, 225, 239, 214, 49, 198, 62, 24, 53,
        202, 202, 226, 152, 105, 166, 46, 22, 49, 232, 162, 129, 129, 171, 86, 97, 109, 196, 93, 145, 138, 188, 9, 243,
        171, 14, 99, 207, 121, 42, 164, 220, 237, 115, 135, 190, 55, 187, 165, 105, 84, 159, 28, 2, 178, 112, 237, 103,
    ],
    [
        170, 187, 15, 176, 102, 106, 207, 207, 1, 250, 213, 43, 252, 253, 76, 43, 242, 203, 60, 52, 151, 222, 115, 149,
        14, 88, 25, 182, 31, 230, 149, 9, 135, 65, 200, 196, 145, 67, 155, 52, 160, 67, 28, 175, 254, 91, 249, 180,
        193, 200, 232, 174, 0, 1, 249, 244, 220, 138, 216, 44, 89, 243, 99, 158, 150, 205, 108, 61, 77, 176, 206, 254,
        194, 108, 61, 98, 81, 123, 55, 118, 19, 114, 116, 63, 142, 138, 221, 119, 177, 0, 100, 242, 171, 229, 224, 80,
    ],
    [
        185, 240, 224, 99, 71, 2, 166, 156, 166, 170, 221, 68, 60, 253, 98, 196, 27, 155, 164, 178, 9, 36, 105, 125,
        121, 116, 231, 105, 26, 18, 111, 185, 106, 251, 62, 52, 194, 253, 59, 197, 244, 131, 6, 31, 38, 93, 194, 165,
        132, 54, 52, 115, 35, 81, 4, 54, 178, 143, 4, 243, 134, 35, 99, 6, 121, 128, 226, 80, 62, 2, 83, 45,
        101, 70, 35, 90, 113, 101, 162, 89, 161, 239, 73, 111, 116, 27, 95, 222, 231, 120, 114, 8, 228, 184, 250, 239,
    ],
];

fn distrusted(spki: &[u8]) -> bool {
    spki.len() == 118 && spki[..22] == DISTRUSTED_HEAD && DISTRUSTED_POINTS.iter().any(|point| spki[22..] == point[..])
}

fn check_issuer(buf: &[u8], c: &Cert, now: i64, below: usize) -> Result<()> {
    if distrusted(c.spki.of(buf)) {
        return Err(Verdict::Distrusted);
    }
    check_validity(c, now)?;
    if !c.is_ca {
        return Err(Verdict::EndEntityUsedAsCa);
    }
    if c.path_len.is_some_and(|limit| below > limit as usize) {
        return Err(Verdict::PathLenExceeded);
    }
    if c.key_usage.is_some_and(|k| (k / 4) % 2 != 1) {
        return Err(Verdict::BadKeyUsage);
    }
    if !allows_server(buf, c.eku) {
        return Err(Verdict::BadPurpose);
    }
    Ok(())
}

fn check_end_entity(buf: &[u8], c: &Cert, now: i64) -> Result<()> {
    if distrusted(c.spki.of(buf)) {
        return Err(Verdict::Distrusted);
    }
    check_validity(c, now)?;
    if c.is_ca {
        return Err(Verdict::CaUsedAsEndEntity);
    }
    if let Some(k) = c.key_usage {
        if (k / 4) % 2 == 1 || ((k / 128) % 2 != 1 && (k / 32) % 2 != 1 && (k / 8) % 2 != 1) {
            return Err(Verdict::BadKeyUsage);
        }
    }
    if !allows_server(buf, c.eku) {
        return Err(Verdict::BadPurpose);
    }
    Ok(())
}

// What every step of one verification reads.
struct Search<'a> {
    ee: &'a [u8],
    leaf: Cert,
    ders: &'a [Der],
    nodes: Vec<Node>,
    anchors: &'a [Anchor],
    now: i64,
}

impl Search<'_> {
    // The certificate at `level` of the path: 0 is the end entity.
    fn at<'b>(&'b self, level: usize, path: &[usize; 6]) -> (&'b [u8], &'b Cert) {
        if level == 0 {
            (self.ee, &self.leaf)
        } else {
            let node = &self.nodes[path[level - 1]];
            (&self.ders[node.from].bytes, &node.cert)
        }
    }

    fn check_signature(&self, buf: &[u8], c: &Cert, spki: &[u8], budget: &mut Budget) -> Result<()> {
        if budget.signatures == 0 {
            return Err(Verdict::BudgetExceeded);
        }
        budget.signatures -= 1;
        match verify_signature(c.sig_alg.of(buf), spki, c.tbs.of(buf), c.signature.of(buf)) {
            Signature::Valid => Ok(()),
            Signature::Invalid => Err(Verdict::BadSignature),
            Signature::Unsupported => Err(Verdict::UnsupportedSignatureAlgorithm),
        }
    }

    fn check_below(&self, constraints: &[u8], levels: usize, path: &[usize; 6], budget: &mut Budget) -> Result<()> {
        if constraints.is_empty() {
            return Ok(());
        }
        for level in (0..levels).rev() {
            let (buf, c) = self.at(level, path);
            constraints_allow(constraints, c.san.of(buf), &mut budget.comparisons)?;
        }
        Ok(())
    }

    fn check_path(&self, path: &[usize; 6], depth: usize, anchor: &Anchor, budget: &mut Budget) -> Result<()> {
        if distrusted(&anchor.spki) {
            return Err(Verdict::Distrusted);
        }
        for level in (0..=depth).rev() {
            let (buf, c) = self.at(level, path);
            let spki = if level == depth {
                &anchor.spki[..]
            } else {
                let (above, up) = self.at(level + 1, path);
                up.spki.of(above)
            };
            self.check_signature(buf, c, spki, budget)?;
        }
        self.check_below(&anchor.name_constraints, depth + 1, path, budget)?;
        for level in (1..=depth).rev() {
            let (buf, c) = self.at(level, path);
            self.check_below(c.constraints.of(buf), level, path, budget)?;
        }
        Ok(())
    }

    fn on_path(&self, buf: &[u8], c: &Cert, path: &[usize; 6], depth: usize) -> bool {
        (0..=depth).any(|level| {
            let (other, o) = self.at(level, path);
            c.spki.of(buf) == o.spki.of(other) && c.subject.of(buf) == o.subject.of(other)
        })
    }

    fn build(&self, path: &mut [usize; 6], depth: usize, budget: &mut Budget) -> Result<()> {
        let (head_der, head) = self.at(depth, path);
        if depth == 0 {
            check_end_entity(head_der, head, self.now)?;
        } else {
            check_issuer(head_der, head, self.now, depth - 1)?;
        }
        let issuer = head.issuer.of(head_der);
        let reason = |old, new| if old == Verdict::UnknownIssuer { new } else { old };
        let mut why = Verdict::UnknownIssuer;
        for anchor in self.anchors {
            if issuer == anchor.subject {
                match self.check_path(path, depth, anchor, budget) {
                    Ok(()) => return Ok(()),
                    Err(Verdict::BudgetExceeded) => return Err(Verdict::BudgetExceeded),
                    Err(e) => why = reason(why, e),
                }
            }
        }
        for (i, node) in self.nodes.iter().enumerate() {
            let der = &self.ders[node.from].bytes[..];
            if issuer == node.cert.subject.of(der) && !self.on_path(der, &node.cert, path, depth) {
                if budget.builds == 0 {
                    return Err(Verdict::BudgetExceeded);
                }
                budget.builds -= 1;
                if depth == MAX_INTERMEDIATES {
                    why = reason(why, Verdict::PathLenExceeded);
                } else {
                    path[depth] = i;
                    match self.build(path, depth + 1, budget) {
                        Ok(()) => return Ok(()),
                        Err(Verdict::BudgetExceeded) => return Err(Verdict::BudgetExceeded),
                        Err(e) => why = reason(why, e),
                    }
                }
            }
        }
        Err(why)
    }
}

// ---- the public functions

pub fn anchor_from_der(der: &[u8]) -> Result<Anchor> {
    let c = parse(der, true)?;
    Ok(Anchor {
        subject: c.subject.of(der).to_vec(),
        spki: c.spki.of(der).to_vec(),
        name_constraints: c.constraints.of(der).to_vec(),
    })
}

fn parse_offered(ders: &[Der]) -> Vec<Node> {
    let mut nodes = Vec::new();
    for (i, der) in ders.iter().enumerate() {
        if let Ok(cert) = parse(&der.bytes, false) {
            nodes.push(Node { from: i, cert });
        }
    }
    nodes
}

fn name_usable(kind: NameKind, name: &[u8]) -> bool {
    match kind {
        NameKind::Dns => dns_id_ok(name, true, false, false) && !hex_last_label(name),
        NameKind::Ip => name.len() == 4 || name.len() == 16,
    }
}

fn covers(san: &[u8], kind: NameKind, name: &[u8]) -> bool {
    match kind {
        NameKind::Dns => find_dns(san, name).is_some(),
        NameKind::Ip => find_ip(san, name).is_some(),
    }
}

pub fn verify_server_cert(end_entity: &[u8], intermediates: &Vec<Der>, anchors: &Vec<Anchor>, kind: NameKind,
                          name: &[u8], now: i64) -> Verdict {
    if !name_usable(kind, name) {
        return Verdict::BadName;
    }
    let leaf = match parse(end_entity, false) {
        Ok(leaf) => leaf,
        Err(e) => return e,
    };
    let search = Search { ee: end_entity, leaf, ders: intermediates, nodes: parse_offered(intermediates), anchors, now };
    let mut budget = Budget { signatures: 100, builds: 200000, comparisons: 250000 };
    match search.build(&mut [0; 6], 0, &mut budget) {
        Ok(()) if covers(leaf.san.of(end_entity), kind, name) => Verdict::Ok,
        Ok(()) => Verdict::NameMismatch,
        Err(e) => e,
    }
}
