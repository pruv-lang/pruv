//! Certificates made at test time, and a server configuration that uses them.
//! Also included by tests/tls/host.rs.
use rcgen::{date_time_ymd, BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::ServerConfig;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub const NAME: &str = "server.test";

pub struct Pki {
    /// The test CA, to be passed as the extra CA.
    pub ca: Vec<u8>,
    /// DER of the server certificate.
    pub leaf: Vec<u8>,
    pub server: Arc<ServerConfig>,
}

/// A fresh CA and a certificate for `NAME` valid in `years` (first, last).
pub fn pki(years: (i32, i32)) -> Pki {
    pki_with(years, rustls::DEFAULT_VERSIONS)
}

/// The same, with a server that speaks only `versions`.
pub fn pki_with(years: (i32, i32), versions: &[&'static rustls::SupportedProtocolVersion]) -> Pki {
    pki_named(NAME, years, versions)
}

/// The same, with a certificate for `name`.
pub fn pki_named(
    name: &str,
    years: (i32, i32),
    versions: &[&'static rustls::SupportedProtocolVersion],
) -> Pki {
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    // a CA of another call has another name, so it is unknown rather than a bad signature
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
    ca.distinguished_name
        .push(DnType::CommonName, format!("pruv test CA {serial}"));
    let ca_pem = ca.self_signed(&ca_key).unwrap().pem();
    let issuer = Issuer::new(ca, ca_key);

    let key = KeyPair::generate().unwrap();
    let mut leaf = CertificateParams::new(vec![name.to_string()]).unwrap();
    leaf.not_before = date_time_ymd(years.0, 1, 1);
    leaf.not_after = date_time_ymd(years.1, 1, 1);
    let leaf = leaf.signed_by(&key, &issuer).unwrap().der().to_vec();

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.clone().into()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )
        .unwrap();
    Pki {
        ca: ca_pem.into_bytes(),
        leaf,
        server: Arc::new(server),
    }
}

pub fn good() -> Pki {
    pki((2000, 2999))
}
