//! One cell of bench/x509 in one process. `x509.rs` next to this file is either pkgs/x509 compiled or hand.rs.
//! `gen DIR` writes the inputs; `run FILE` verifies one of them repeatedly and prints
//! `nanoseconds-per-call peak-heap-bytes verdict`.
mod x509;

use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer,
            KeyPair, KeyUsagePurpose, NameConstraints};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use x509::{anchor_from_der, verify_server_cert, Anchor, Der, NameKind};

// Heap bytes in use and their highest value.
struct Counting;
static USED: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(n: usize) {
    let now = USED.fetch_add(n, Relaxed) + n;
    PEAK.fetch_max(now, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Relaxed);
        System.dealloc(p, layout)
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // both blocks exist while the contents move
        grew(size);
        USED.fetch_sub(layout.size(), Relaxed);
        System.realloc(p, layout, size)
    }
}

#[global_allocator]
static HEAP: Counting = Counting;

// An input file: the end entity, then the intermediates, then the roots, each a kind byte, a length and the bytes.
fn write_input(path: &str, ee: &[u8], intermediates: &[Vec<u8>], roots: &[Vec<u8>]) {
    let mut out = Vec::new();
    let all = std::iter::once((b'e', ee))
        .chain(intermediates.iter().map(|c| (b'i', c.as_slice())))
        .chain(roots.iter().map(|c| (b'a', c.as_slice())));
    for (kind, cert) in all {
        out.push(kind);
        out.extend((cert.len() as u32).to_le_bytes());
        out.extend(cert);
    }
    std::fs::write(path, out).unwrap();
}

fn authority(name: &str) -> CertificateParams {
    let mut p = CertificateParams::new(Vec::new()).unwrap();
    p.distinguished_name.push(DnType::CommonName, name);
    p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    p.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    p
}

fn server(names: usize) -> CertificateParams {
    let names: Vec<String> = (0..names).map(|n| format!("h{n}.example.com")).collect();
    let mut p = CertificateParams::new(names).unwrap();
    p.distinguished_name.push(DnType::CommonName, "leaf");
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    p
}

fn key() -> KeyPair {
    KeyPair::generate().unwrap()
}

// root -> intermediate -> server with `names` names, the intermediate constrained by `subtrees` subtrees,
// plus `unrelated` other intermediates before the real one.
fn chain(path: &str, names: usize, subtrees: usize, unrelated: usize) {
    let root_issuer = Issuer::new(authority("bench root"), key());
    let root = authority("bench root").self_signed(root_issuer.key()).unwrap().der().to_vec();
    let mut mid = authority("bench intermediate");
    if subtrees > 0 {
        let mut permitted: Vec<GeneralSubtree> =
            (1..subtrees).map(|n| GeneralSubtree::DnsName(format!("s{n}.example.org"))).collect();
        permitted.push(GeneralSubtree::DnsName("example.com".into()));
        mid.name_constraints = Some(NameConstraints { permitted_subtrees: permitted, excluded_subtrees: Vec::new() });
    }
    let mid_key = key();
    let mid_der = mid.signed_by(&mid_key, &root_issuer).unwrap().der().to_vec();
    let leaf = server(names).signed_by(&key(), &Issuer::new(mid, mid_key)).unwrap().der().to_vec();
    let mut intermediates: Vec<Vec<u8>> = (0..unrelated)
        .map(|n| authority(&format!("unrelated {n}")).self_signed(&key()).unwrap().der().to_vec())
        .collect();
    intermediates.push(mid_der);
    write_input(path, &leaf, &intermediates, &[root]);
}

// `count` intermediates that all have the issuer's name and a root that has another: a search and no signature.
fn tangle(path: &str, count: usize) {
    let intermediates: Vec<Vec<u8>> =
        (0..count).map(|_| authority("loop").self_signed(&key()).unwrap().der().to_vec()).collect();
    let leaf = server(1).signed_by(&key(), &Issuer::new(authority("loop"), key())).unwrap().der().to_vec();
    let root = authority("elsewhere").self_signed(&key()).unwrap().der().to_vec();
    write_input(path, &leaf, &intermediates, &[root]);
}

fn generate(dir: &str) {
    let at = |name: &str| format!("{dir}/{name}");
    chain(&at("chain"), 1, 0, 0);
    for (size, names) in [("S", 10), ("M", 300), ("L", 2500)] {
        chain(&at(&format!("names-{size}")), names, 20, 0);
    }
    for (size, count) in [("S", 10), ("M", 100), ("L", 1000)] {
        chain(&at(&format!("offered-{size}")), 1, 0, count);
    }
    tangle(&at("search-8"), 8);
    tangle(&at("search-limit"), 12);
}

fn measure(file: &str, op: &str) {
    let data = std::fs::read(file).unwrap();
    let (mut ee, mut intermediates, mut roots) = (Vec::new(), Vec::new(), Vec::new());
    let mut at = 0;
    while at < data.len() {
        let n = u32::from_le_bytes(data[at + 1..at + 5].try_into().unwrap()) as usize;
        let cert = data[at + 5..at + 5 + n].to_vec();
        match data[at] {
            b'e' => ee = cert,
            b'i' => intermediates.push(Der { bytes: cert }),
            _ => roots.push(cert),
        }
        at += 5 + n;
    }
    drop(data);
    let anchors: Vec<Anchor> = roots.iter().filter_map(|r| anchor_from_der(r).ok()).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let call = || -> String {
        if op == "anchor" {
            format!("{}", black_box(anchor_from_der(black_box(&roots[0]))).is_ok())
        } else {
            let verdict = verify_server_cert(black_box(&ee), black_box(&intermediates), &anchors, NameKind::Dns,
                                             b"h0.example.com", now);
            format!("{:?}", black_box(verdict))
        }
    };
    // one call to see the verdict and the heap it takes on top of the inputs
    let before = USED.load(Relaxed);
    PEAK.store(before, Relaxed);
    let verdict = call();
    let heap = PEAK.load(Relaxed) - before;
    let (mut calls, mut batch) = (0u64, 1u64);
    let start = Instant::now();
    while start.elapsed().as_millis() < 300 {
        for _ in 0..batch {
            black_box(call());
        }
        calls += batch;
        batch *= 2;
    }
    println!("{} {heap} {verdict}", start.elapsed().as_nanos() as f64 / calls as f64);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "gen" => generate(&args[2]),
        _ => measure(&args[2], &args[3]),
    }
}
