//! pkgs/x509 against webpki (rustls-webpki) on the same inputs: the cases check.py
//! writes, those cases with mutated bytes, and generated chains whose contents are
//! mutated and signed again. Accepting what webpki refuses stops the run.
mod x509;

use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use rcgen::{BasicConstraints, CertificateParams, CidrSubnet, DnType, ExtendedKeyUsagePurpose,
            GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose, NameConstraints};
use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use std::io::Write;
use std::net::IpAddr;
use std::time::Duration;
use webpki::{anchor_from_trusted_cert, EndEntityCert, KeyUsage, ALL_VERIFICATION_ALGS};
use x509::{anchor_from_der, verify_server_cert, Anchor, Der, NameKind, Verdict};

#[derive(Clone)]
struct Case {
    id: String,
    time: i64,
    ip: bool,
    name: Vec<u8>,
    ee: Vec<u8>,
    intermediates: Vec<Vec<u8>>,
    anchors: Vec<Vec<u8>>,
}

fn ours(c: &Case) -> Verdict {
    let anchors: Vec<Anchor> = c.anchors.iter().filter_map(|a| anchor_from_der(a).ok()).collect();
    let intermediates: Vec<Der> = c.intermediates.iter().map(|b| Der { bytes: b.clone() }).collect();
    let kind = if c.ip { NameKind::Ip } else { NameKind::Dns };
    verify_server_cert(&c.ee, &intermediates, &anchors, kind, &c.name, c.time)
}

fn short(e: webpki::Error) -> String {
    let text = format!("{e:?}");
    text.split(|ch: char| !ch.is_ascii_alphanumeric()).next().unwrap_or("").to_string()
}

fn theirs(c: &Case) -> String {
    let anchor_ders: Vec<CertificateDer> = c.anchors.iter().map(|a| CertificateDer::from(a.as_slice())).collect();
    let anchors: Vec<_> = anchor_ders.iter().filter_map(|a| anchor_from_trusted_cert(a).ok()).collect();
    let intermediates: Vec<CertificateDer> =
        c.intermediates.iter().map(|b| CertificateDer::from(b.as_slice())).collect();
    let ee_der = CertificateDer::from(c.ee.as_slice());
    let name = if c.ip {
        let ip: Option<IpAddr> = <[u8; 4]>::try_from(c.name.as_slice())
            .map(IpAddr::from)
            .ok()
            .or_else(|| <[u8; 16]>::try_from(c.name.as_slice()).map(IpAddr::from).ok());
        ip.map(|ip| ServerName::IpAddress(ip.into()))
    } else {
        std::str::from_utf8(&c.name).ok().and_then(|n| ServerName::try_from(n.to_string()).ok())
    };
    let Some(name) = name else { return "BadName".to_string() };
    let ee = match EndEntityCert::try_from(&ee_der) {
        Ok(ee) => ee,
        Err(e) => return short(e),
    };
    let time = UnixTime::since_unix_epoch(Duration::from_secs(c.time.max(0) as u64));
    if let Err(e) = ee.verify_for_usage(ALL_VERIFICATION_ALGS, &anchors, &intermediates, time,
                                        KeyUsage::server_auth(), None, None) {
        return short(e);
    }
    match ee.verify_is_valid_for_subject_name(&name) {
        Ok(()) => "Ok".to_string(),
        Err(e) => short(e),
    }
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn read_cases(path: &str) -> Vec<Case> {
    let text = std::fs::read_to_string(path).unwrap();
    let mut cases = Vec::new();
    let mut current: Option<Case> = None;
    for line in text.lines() {
        let mut words = line.split(' ');
        match words.next().unwrap() {
            "case" => {
                let id = words.next().unwrap().to_string();
                let time = words.next().unwrap().parse().unwrap();
                let ip = words.next().unwrap() == "ip";
                let name = hex(words.next().unwrap_or(""));
                current = Some(Case { id, time, ip, name, ee: Vec::new(), intermediates: Vec::new(), anchors: Vec::new() });
            }
            "e" => current.as_mut().unwrap().ee = hex(words.next().unwrap()),
            "i" => current.as_mut().unwrap().intermediates.push(hex(words.next().unwrap())),
            "a" => current.as_mut().unwrap().anchors.push(hex(words.next().unwrap())),
            "end" => cases.push(current.take().unwrap()),
            other => panic!("unknown line {other}"),
        }
    }
    cases
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

// What a mutation run saw.
#[derive(Default)]
struct Tally {
    runs: usize,
    both_accept: usize,
    both_refuse: usize,
    only_webpki: std::collections::BTreeMap<String, usize>,
}

impl Tally {
    fn compare(&mut self, c: &Case, label: &str, failures: &mut Vec<String>) {
        let a = ours(c);
        let b = theirs(c);
        self.runs += 1;
        match (a == Verdict::Ok, b == "Ok") {
            (true, true) => self.both_accept += 1,
            (false, false) => self.both_refuse += 1,
            (false, true) => *self.only_webpki.entry(format!("{a:?}")).or_default() += 1,
            (true, false) => failures.push(format!(
                "{label}: accepted, webpki says {b}\n time {} name {}\n ee {}\n int {:?}\n anchors {:?}",
                c.time, to_hex(&c.name), to_hex(&c.ee),
                c.intermediates.iter().map(|x| to_hex(x)).collect::<Vec<_>>(),
                c.anchors.iter().map(|x| to_hex(x)).collect::<Vec<_>>()
            )),
        }
    }

    fn print(&self, label: &str) {
        println!("{label}: {} runs, {} accepted by both, {} refused by both, refused only here {:?}",
                 self.runs, self.both_accept, self.both_refuse, self.only_webpki);
    }
}

fn mutate_bytes(rng: &mut Rng, b: &mut Vec<u8>) {
    for _ in 0..1 + rng.below(3) {
        if b.is_empty() {
            return;
        }
        let at = rng.below(b.len());
        let n = 1 + rng.below(8).min(b.len() - at - 1);
        match rng.below(6) {
            0 => b[at] ^= 1 << rng.below(8),
            1 => b[at] = rng.next() as u8,
            2 => b.truncate(at),
            3 => { b.drain(at..at + n); }
            4 => { let part = b[at..at + n].to_vec(); b.splice(at..at, part); }
            _ => b[at] = [0x00, 0x7f, 0x80, 0x81, 0x82, 0x84, 0xff][rng.below(7)],
        }
    }
}

fn byte_mutations(cases: &[Case], count: usize, failures: &mut Vec<String>) {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    // start from what is accepted, and from a sample of the rest
    let mut seeds: Vec<&Case> = cases.iter().filter(|c| theirs(c) == "Ok").collect();
    seeds.extend(cases.iter().step_by(37));
    let mut tally = Tally::default();
    for n in 0..count {
        let mut c = seeds[rng.below(seeds.len())].clone();
        match rng.below(8) {
            0..=3 => mutate_bytes(&mut rng, &mut c.ee),
            4 | 5 if !c.intermediates.is_empty() => {
                let i = rng.below(c.intermediates.len());
                mutate_bytes(&mut rng, &mut c.intermediates[i]);
            }
            6 if !c.anchors.is_empty() => {
                let i = rng.below(c.anchors.len());
                mutate_bytes(&mut rng, &mut c.anchors[i]);
            }
            _ => mutate_bytes(&mut rng, &mut c.name),
        }
        let label = format!("bytes {n} of {}", c.id);
        tally.compare(&c, &label, failures);
    }
    tally.print("mutated bytes");
}

// A DER element as a tree. An OCTET STRING or BIT STRING whose contents are DER
// is opened too, so that extension values are mutated as structures.
#[derive(Clone, Debug)]
struct Node {
    tag: u8,
    // bytes before the children (the unused-bits octet of a BIT STRING)
    data: Vec<u8>,
    children: Vec<Node>,
    nested: bool,
}

fn length_of(b: &[u8]) -> Option<(usize, usize)> {
    match *b.first()? {
        n @ 0..=0x7f => Some((n as usize, 1)),
        0x81 => Some((*b.get(1)? as usize, 2)),
        0x82 => Some(((*b.get(1)? as usize) << 8 | *b.get(2)? as usize, 3)),
        _ => None,
    }
}

fn parse_all(mut b: &[u8]) -> Option<Vec<Node>> {
    let mut out = Vec::new();
    while !b.is_empty() {
        let tag = b[0];
        let (len, used) = length_of(&b[1..])?;
        let body = b.get(1 + used..1 + used + len)?;
        out.push(node(tag, body)?);
        b = &b[1 + used + len..];
    }
    Some(out)
}

fn node(tag: u8, body: &[u8]) -> Option<Node> {
    let flat = Node { tag, data: body.to_vec(), children: Vec::new(), nested: false };
    if tag & 0x20 != 0 {
        return Some(Node { tag, data: Vec::new(), children: parse_all(body)?, nested: true });
    }
    let skip = match tag {
        4 => 0,
        3 if body.first() == Some(&0) => 1,
        _ => return Some(flat),
    };
    match parse_all(&body[skip..]) {
        Some(children) if !children.is_empty() => {
            Some(Node { tag, data: body[..skip].to_vec(), children, nested: true })
        }
        _ => Some(flat),
    }
}

fn write(n: &Node, out: &mut Vec<u8>) {
    let mut body = n.data.clone();
    for c in &n.children {
        write(c, &mut body);
    }
    out.push(n.tag);
    match body.len() {
        l @ 0..=0x7f => out.push(l as u8),
        l @ 0x80..=0xff => out.extend([0x81, l as u8]),
        l => out.extend([0x82, (l >> 8) as u8, l as u8]),
    }
    out.extend(body);
}

fn bytes_of(n: &Node) -> Vec<u8> {
    let mut out = Vec::new();
    write(n, &mut out);
    out
}

fn count(n: &Node) -> usize {
    1 + n.children.iter().map(count).sum::<usize>()
}

fn nth<'a>(n: &'a mut Node, k: &mut usize) -> Option<&'a mut Node> {
    if *k == 0 {
        return Some(n);
    }
    *k -= 1;
    for c in &mut n.children {
        if let Some(found) = nth(c, k) {
            return Some(found);
        }
    }
    None
}

const TAGS: [u8; 24] = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0a, 0x0c, 0x13, 0x16, 0x17, 0x18, 0x30, 0x31,
                        0x80, 0x81, 0x82, 0x86, 0x87, 0x88, 0xa0, 0xa1, 0xa3, 0xa4];

fn mutate_tree(rng: &mut Rng, root: &mut Node) {
    for _ in 0..1 + rng.below(3) {
        let total = count(root);
        let donor = nth(root, &mut rng.below(total)).unwrap().clone();
        let mut at = rng.below(total);
        let n = nth(root, &mut at).unwrap();
        match rng.below(9) {
            0 if !n.children.is_empty() => {
                let i = rng.below(n.children.len());
                n.children.remove(i);
            }
            1 if !n.children.is_empty() => {
                let i = rng.below(n.children.len());
                let c = n.children[i].clone();
                n.children.insert(i, c);
            }
            2 if n.children.len() > 1 => {
                let i = rng.below(n.children.len());
                let j = rng.below(n.children.len());
                n.children.swap(i, j);
            }
            3 if n.nested => {
                let i = rng.below(n.children.len() + 1);
                n.children.insert(i, donor);
            }
            4 => n.tag = if rng.below(2) == 0 { n.tag ^ 1 << rng.below(8) } else { TAGS[rng.below(TAGS.len())] },
            5 if !n.data.is_empty() => {
                let i = rng.below(n.data.len());
                n.data[i] ^= 1 << rng.below(8);
            }
            6 if !n.nested => match rng.below(4) {
                0 => n.data.push(rng.next() as u8),
                1 => { n.data.pop(); }
                2 => n.data.insert(0, [0x00, 0x2a, 0x2e, 0x30, 0x39, 0x5a, 0x80, 0xff][rng.below(8)]),
                _ => n.data.clear(),
            },
            7 if !n.nested && !n.data.is_empty() => {
                let i = rng.below(n.data.len());
                n.data[i] = [0x00, 0x20, 0x2a, 0x2e, 0x30, 0x31, 0x39, 0x41, 0x5a, 0x61, 0x80, 0xff][rng.below(12)];
            }
            _ => *n = donor,
        }
    }
}

// A certificate from a TBSCertificate and a signatureAlgorithm, signed with `key`.
fn signed(tbs: &Node, algorithm: &Node, key: &EcdsaKeyPair) -> Vec<u8> {
    let tbs = bytes_of(tbs);
    let random = ring::rand::SystemRandom::new();
    let signature = key.sign(&random, &tbs).unwrap();
    let mut body = tbs;
    write(algorithm, &mut body);
    write(&Node { tag: 3, data: [&[0], signature.as_ref()].concat(), children: Vec::new(), nested: false }, &mut body);
    let mut out = Vec::new();
    write(&Node { tag: 0x30, data: body, children: Vec::new(), nested: false }, &mut out);
    out
}

fn tree(cert: &[u8]) -> Node {
    parse_all(cert).unwrap().remove(0)
}

// The certificate with its TBSCertificate changed and signed again with `key`.
fn resign(rng: &mut Rng, cert: &[u8], key: &EcdsaKeyPair) -> Vec<u8> {
    let outer = tree(cert);
    let mut tbs = outer.children[0].clone();
    mutate_tree(rng, &mut tbs);
    signed(&tbs, &outer.children[1], key)
}

fn signer(key: &KeyPair) -> EcdsaKeyPair {
    let random = ring::rand::SystemRandom::new();
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key.serialize_der(), &random).unwrap()
}

fn authority(name: &str, path: BasicConstraints) -> CertificateParams {
    let mut p = CertificateParams::new(Vec::new()).unwrap();
    p.distinguished_name.push(DnType::CommonName, name);
    p.is_ca = IsCa::Ca(path);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    p
}

fn server(names: &[&str]) -> CertificateParams {
    let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let mut p = CertificateParams::new(names).unwrap();
    p.distinguished_name.push(DnType::CommonName, "leaf");
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    p
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn request(id: &str, ee: Vec<u8>, intermediates: Vec<Vec<u8>>, anchors: Vec<Vec<u8>>) -> Case {
    Case { id: id.into(), time: now(), ip: false, name: b"a.example.com".to_vec(), ee, intermediates, anchors }
}

const NAMES: [&str; 3] = ["a.example.com", "*.w.example.com", "10.1.2.3"];

// root -> intermediate -> server, and the keys that signed the last two.
struct Chain {
    case: Case,
    root: EcdsaKeyPair,
    mid: EcdsaKeyPair,
}

fn chain(edit: impl FnOnce(&mut CertificateParams, &mut CertificateParams, &mut CertificateParams)) -> Chain {
    let root_key = KeyPair::generate().unwrap();
    let mid_key = KeyPair::generate().unwrap();
    let leaf_key = KeyPair::generate().unwrap();
    let mut root_params = authority("test root", BasicConstraints::Constrained(1));
    let mut mid_params = authority("test intermediate", BasicConstraints::Constrained(0));
    mid_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let mut leaf_params = server(&NAMES);
    edit(&mut root_params, &mut mid_params, &mut leaf_params);
    let root = root_params.self_signed(&root_key).unwrap().der().to_vec();
    let (root_signer, mid_signer) = (signer(&root_key), signer(&mid_key));
    let root_issuer = Issuer::new(root_params, root_key);
    let mid = mid_params.signed_by(&mid_key, &root_issuer).unwrap().der().to_vec();
    let mid_issuer = Issuer::new(mid_params, mid_key);
    let leaf = leaf_params.signed_by(&leaf_key, &mid_issuer).unwrap().der().to_vec();
    Chain { case: request("chain", leaf, vec![mid], vec![root]), root: root_signer, mid: mid_signer }
}

fn constraints(permitted: Vec<GeneralSubtree>, excluded: Vec<GeneralSubtree>) -> Option<NameConstraints> {
    Some(NameConstraints { permitted_subtrees: permitted, excluded_subtrees: excluded })
}

fn dns(name: &str) -> GeneralSubtree {
    GeneralSubtree::DnsName(name.into())
}

fn test_constraints() -> Option<NameConstraints> {
    constraints(vec![dns("example.com"), GeneralSubtree::IpAddress(CidrSubnet::V4([10, 0, 0, 0], [255, 0, 0, 0]))],
                vec![dns(".bad.example.com")])
}

// `count` authorities with their own keys, each issued by the one before it.
fn ladder(count: usize) -> (Vec<u8>, Vec<Vec<u8>>, Vec<u8>) {
    let mut key = KeyPair::generate().unwrap();
    let mut params = authority("ladder root", BasicConstraints::Unconstrained);
    let root = params.self_signed(&key).unwrap().der().to_vec();
    let mut intermediates = Vec::new();
    for n in 0..count {
        let issuer = Issuer::new(params, key);
        key = KeyPair::generate().unwrap();
        params = authority(&format!("step {n}"), BasicConstraints::Unconstrained);
        intermediates.push(params.signed_by(&key, &issuer).unwrap().der().to_vec());
    }
    let issuer = Issuer::new(params, key);
    let leaf = server(&NAMES).signed_by(&KeyPair::generate().unwrap(), &issuer).unwrap().der().to_vec();
    (leaf, intermediates, root)
}

// `count` self-issued authorities that all have the name "loop", a server certificate
// under that name, and a root named `root`: a search with very many paths.
fn tangle(count: usize, root: &str) -> Case {
    let authorities: Vec<Vec<u8>> = (0..count)
        .map(|_| authority("loop", BasicConstraints::Unconstrained)
            .self_signed(&KeyPair::generate().unwrap()).unwrap().der().to_vec())
        .collect();
    let issuer = Issuer::new(authority("loop", BasicConstraints::Unconstrained), KeyPair::generate().unwrap());
    let leaf = server(&NAMES).signed_by(&KeyPair::generate().unwrap(), &issuer).unwrap().der().to_vec();
    let anchor = authority(root, BasicConstraints::Unconstrained)
        .self_signed(&KeyPair::generate().unwrap()).unwrap().der().to_vec();
    request("tangle", leaf, authorities, vec![anchor])
}

// An intermediate with pathLenConstraint 0 over another intermediate.
fn path_length() -> Case {
    let root_issuer = Issuer::new(authority("short root", BasicConstraints::Unconstrained), KeyPair::generate().unwrap());
    let root = authority("short root", BasicConstraints::Unconstrained)
        .self_signed(root_issuer.key()).unwrap().der().to_vec();
    let (top, top_key) = (authority("short", BasicConstraints::Constrained(0)), KeyPair::generate().unwrap());
    let top_der = top.signed_by(&top_key, &root_issuer).unwrap().der().to_vec();
    let (below, below_key) = (authority("below", BasicConstraints::Unconstrained), KeyPair::generate().unwrap());
    let below_der = below.signed_by(&below_key, &Issuer::new(top, top_key)).unwrap().der().to_vec();
    let leaf = server(&NAMES).signed_by(&KeyPair::generate().unwrap(), &Issuer::new(below, below_key))
        .unwrap().der().to_vec();
    request("path-length", leaf, vec![top_der, below_der], vec![root])
}

// The first element of the tree that `wanted` accepts.
fn find(root: &mut Node, wanted: impl Fn(&Node) -> bool) -> &mut Node {
    let at = (0..count(root)).find(|&k| wanted(nth(root, &mut { k }).unwrap())).expect("no such element");
    nth(root, &mut { at }).unwrap()
}

// The Extension whose OID is 2.5.29.`arc`.
fn extension_is(n: &Node, arc: u8) -> bool {
    n.children.first().is_some_and(|oid| oid.tag == 6 && oid.data == [85, 29, arc])
}

// `case` with its end entity edited and signed again.
fn with_leaf(mut c: Chain, edit: impl FnOnce(&mut Node, &mut Node)) -> Case {
    let mut outer = tree(&c.case.ee);
    let (tbs, algorithm) = outer.children.split_at_mut(1);
    edit(&mut tbs[0], &mut algorithm[0]);
    c.case.ee = signed(&tbs[0], &algorithm[0], &c.mid);
    c.case
}

fn without_version_and_extensions(tbs: &mut Node) {
    tbs.children.retain(|n| n.tag != 0xa0 && n.tag != 0xa3);
}

// One case on each side of every rule of pkgs/x509/README.md, which cites these names.
fn rules() -> usize {
    use Verdict::*;
    let plain = || chain(|_, _, _| {});
    let asking = |ip: bool, name: &[u8]| {
        let mut c = plain().case;
        (c.ip, c.name) = (ip, name.to_vec());
        c
    };
    let leaf = |edit: &dyn Fn(&mut CertificateParams)| chain(|_, _, l| edit(l)).case;
    let mid = |edit: &dyn Fn(&mut CertificateParams)| chain(|_, m, _| edit(m)).case;
    let changed = |edit: &dyn Fn(&mut Case)| {
        let mut c = plain().case;
        edit(&mut c);
        c
    };
    let year = |y| rcgen::date_time_ymd(y, 1, 1);
    let unknown = |critical: bool| {
        move |p: &mut CertificateParams| {
            let mut e = rcgen::CustomExtension::from_oid_content(&[1, 3, 6, 1, 4, 1, 55555, 1], vec![5, 0]);
            e.set_criticality(critical);
            p.custom_extensions = vec![e];
        }
    };
    let ip_san = |last: u8| {
        move |p: &mut CertificateParams| {
            p.subject_alt_names.push(rcgen::SanType::IpAddress(IpAddr::from([192, 168, 0, last])));
        }
    };
    let constrained = |edit: &dyn Fn(&mut CertificateParams)| {
        chain(|_, m, l| {
            m.name_constraints = test_constraints();
            edit(l);
        }).case
    };
    let deep = |count: usize| {
        let (leaf, intermediates, root) = ladder(count);
        request("ladder", leaf, intermediates, vec![root])
    };
    let mut many = chain(|_, m, l| {
        m.name_constraints = constraints((0..300).map(|n| dns(&format!("s{n}.example.org"))).collect(), Vec::new());
        m.name_constraints.as_mut().unwrap().permitted_subtrees.push(dns("example.com"));
        *l = server(&[]);
        l.subject_alt_names = (0..1000)
            .map(|n| rcgen::SanType::DnsName(format!("h{n}.example.com").try_into().unwrap()))
            .collect();
    }).case;
    many.name = b"h1.example.com".to_vec();

    let table: Vec<(&str, Verdict, Case)> = vec![
        ("accept", Ok, plain().case),
        // encoding
        ("trailing-byte", BadEncoding, changed(&|c| c.ee.push(0))),
        ("boolean-not-ff", BadEncoding, with_leaf(plain(), |tbs, _| {
            find(tbs, |n| n.tag == 1).data = vec![1];
        })),
        // rcgen writes `cA FALSE` here, which DER leaves out
        ("default-encoded", BadEncoding, leaf(&|p| p.is_ca = IsCa::ExplicitNoCa)),
        ("duplicate-extension", BadEncoding, with_leaf(plain(), |tbs, _| {
            let list = &mut find(tbs, |n| n.tag == 0xa3).children[0];
            let again = list.children.iter().find(|n| extension_is(n, 17)).unwrap().clone();
            list.children.push(again);
        })),
        ("v1-server", UnsupportedVersion, with_leaf(plain(), |tbs, _| without_version_and_extensions(tbs))),
        ("v1-anchor", Ok, changed(&|c| {
            let mut root = tree(&c.anchors[0]);
            without_version_and_extensions(&mut root.children[0]);
            c.anchors[0] = bytes_of(&root);
        })),
        ("anchor-key-usage-not-der", Ok, changed(&|c| {
            let mut root = tree(&c.anchors[0]);
            let bits = &mut find(&mut root, |n| n.tag == 3 && n.data.len() == 2).data;
            *bits = vec![7, bits[1], 0];
            c.anchors[0] = bytes_of(&root);
        })),
        // signatures
        ("algorithms-differ", SignatureAlgorithmMismatch, changed(&|c| {
            let mut outer = tree(&c.ee);
            *outer.children[1].children[0].data.last_mut().unwrap() = 3;
            c.ee = bytes_of(&outer);
        })),
        ("algorithm-unknown", UnsupportedSignatureAlgorithm, with_leaf(plain(), |tbs, algorithm| {
            *algorithm.children[0].data.last_mut().unwrap() = 4;
            let inner = find(tbs, |n| n.tag == 6 && n.data.starts_with(&[42, 134, 72, 206, 61, 4, 3]));
            *inner.data.last_mut().unwrap() = 4;
        })),
        ("signature-changed", BadSignature, changed(&|c| *c.ee.last_mut().unwrap() ^= 1)),
        // the path
        ("no-intermediate", UnknownIssuer, changed(&|c| c.intermediates.clear())),
        ("six-intermediates", Ok, deep(6)),
        ("seven-intermediates", PathLenExceeded, deep(7)),
        ("expired", Expired, leaf(&|p| p.not_after = year(2000))),
        ("not-yet-valid", NotYetValid, leaf(&|p| p.not_before = year(3000))),
        ("issuer-expired", Expired, mid(&|p| p.not_after = year(2000))),
        ("root-expired", Ok, chain(|r, _, _| r.not_after = year(2000)).case),
        ("unknown-critical", UnsupportedCriticalExtension, leaf(&unknown(true))),
        ("issuer-unknown-critical", UnsupportedCriticalExtension, mid(&unknown(true))),
        ("unknown-not-critical", Ok, leaf(&unknown(false))),
        ("ca-as-server", CaUsedAsEndEntity, leaf(&|p| p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained))),
        ("server-as-ca", EndEntityUsedAsCa, mid(&|p| p.is_ca = IsCa::NoCa)),
        ("path-length", PathLenExceeded, path_length()),
        // usage
        ("issuer-without-certsign", BadKeyUsage, mid(&|p| p.key_usages = vec![KeyUsagePurpose::CrlSign])),
        ("server-with-certsign", BadKeyUsage,
         leaf(&|p| p.key_usages.push(KeyUsagePurpose::KeyCertSign))),
        ("server-without-key-use", BadKeyUsage, leaf(&|p| p.key_usages = vec![KeyUsagePurpose::CrlSign])),
        ("client-only", BadPurpose,
         leaf(&|p| p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth])),
        ("issuer-client-only", BadPurpose,
         mid(&|p| p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ClientAuth])),
        ("any-purpose", BadPurpose, leaf(&|p| p.extended_key_usages = vec![ExtendedKeyUsagePurpose::Any])),
        ("no-purpose-list", Ok, leaf(&|p| p.extended_key_usages = Vec::new())),
        // name constraints
        ("constraints-kept", Ok, constrained(&|_| {})),
        ("constraints-dns-outside", NameConstraintViolation,
         constrained(&|p| p.subject_alt_names = server(&["a.example.com", "x.example.org"]).subject_alt_names)),
        ("constraints-dns-excluded", NameConstraintViolation,
         constrained(&|p| p.subject_alt_names = server(&["a.example.com", "x.bad.example.com"]).subject_alt_names)),
        ("constraints-ip-outside", NameConstraintViolation, constrained(&ip_san(1))),
        ("constraints-of-anchor", NameConstraintViolation,
         chain(|r, _, _| r.name_constraints = constraints(vec![dns("example.org")], Vec::new())).case),
        // names asked for
        ("name-other-case", Ok, asking(false, b"A.Example.COM")),
        ("name-final-dot", Ok, asking(false, b"a.example.com.")),
        ("name-other", NameMismatch, asking(false, b"b.example.com")),
        ("wildcard-one-label", Ok, asking(false, b"b.w.example.com")),
        ("wildcard-two-labels", NameMismatch, asking(false, b"c.b.w.example.com")),
        ("wildcard-no-label", NameMismatch, asking(false, b"w.example.com")),
        ("common-name-only", NameMismatch, leaf(&|p| {
            p.subject_alt_names.clear();
            p.distinguished_name.push(DnType::CommonName, "a.example.com");
        })),
        ("name-ip", Ok, asking(true, &[10, 1, 2, 3])),
        ("name-other-ip", NameMismatch, asking(true, &[10, 1, 2, 4])),
        ("name-empty-label", BadName, asking(false, b"a..com")),
        ("name-ip-length", BadName, asking(true, &[10, 1, 2])),
        // limits
        ("too-many-paths", BudgetExceeded, tangle(12, "elsewhere")),
        ("too-many-signatures", BudgetExceeded, tangle(8, "loop")),
        ("too-many-comparisons", BudgetExceeded, many),
    ];
    let mut wrong = Vec::new();
    for (name, expected, c) in &table {
        let (a, b) = (ours(c), theirs(c));
        if a != *expected || (a == Ok && b != "Ok") {
            wrong.push(format!("{name}: {a:?}, expected {expected:?}, webpki {b}"));
        }
    }
    assert!(wrong.is_empty(), "rules:\n{}", wrong.join("\n"));
    table.len()
}

fn signed_mutations(count: usize, failures: &mut Vec<String>) {
    let Chain { case: base, root: root_signer, mid: mid_signer } =
        chain(|_, m, _| m.name_constraints = test_constraints());
    let (leaf, mid, root) = (base.ee.clone(), base.intermediates[0].clone(), base.anchors[0].clone());

    let names: [(bool, &[u8]); 4] = [(false, b"a.example.com"), (false, b"b.w.example.com"),
                                     (true, &[10, 1, 2, 3]), (false, b"x.bad.example.com")];
    for (ip, name) in &names[..3] {
        let mut c = base.clone();
        c.ip = *ip;
        c.name = name.to_vec();
        assert_eq!((ours(&c), theirs(&c).as_str()), (Verdict::Ok, "Ok"), "the unchanged chain");
    }

    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut tally = Tally::default();
    for n in 0..count {
        let mut c = base.clone();
        let (ip, name) = names[rng.below(if n % 8 == 0 { 4 } else { 3 })];
        c.ip = ip;
        c.name = name.to_vec();
        match rng.below(7) {
            0..=2 => c.ee = resign(&mut rng, &leaf, &mid_signer),
            3 | 4 => c.intermediates[0] = resign(&mut rng, &mid, &root_signer),
            5 => c.anchors[0] = resign(&mut rng, &root, &root_signer),
            _ => {
                c.ee = resign(&mut rng, &leaf, &mid_signer);
                c.intermediates[0] = resign(&mut rng, &mid, &root_signer);
            }
        }
        tally.compare(&c, &format!("signed {n}"), failures);
    }
    tally.print("changed and signed again");
    assert!(tally.both_accept > count / 100 && tally.both_refuse > count / 4, "the mutations test nothing");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cases = read_cases(&args[1]);
    let mutations: usize = args[3].parse().unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[2]).unwrap());
    for c in &cases {
        writeln!(out, "{}\t{:?}\t{}", c.id, ours(c), theirs(c)).unwrap();
    }
    out.flush().unwrap();
    println!("rules: {} cases as the README says", rules());
    let mut failures = Vec::new();
    byte_mutations(&cases, mutations, &mut failures);
    signed_mutations(mutations, &mut failures);
    if !failures.is_empty() {
        for f in failures.iter().take(12) {
            println!("{f}");
        }
        panic!("{} inputs accepted here and refused by webpki", failures.len());
    }
}
