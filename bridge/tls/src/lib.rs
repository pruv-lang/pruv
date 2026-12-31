//! A TLS connection as a byte-in, byte-out handle over rustls. It does no I/O:
//! the caller owns the socket, the deadline and the cancel flag. The Pruv
//! declarations are in `pkgs/tls/handle.pruv`. Certificate and name checks
//! cannot be turned off.
//!
//! The handle holds a `rustls::Connection`, so a server constructor can be added
//! beside `tls_client` without changing the other functions.
#![forbid(unsafe_code)]

use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
use rustls::{CertificateError, ClientConfig, ClientConnection, RootCertStore};
use std::io::{ErrorKind, Read, Write};
use std::sync::Arc;

// Error codes; 0 is none. The first error is kept.
const BAD_NAME: i64 = 1;
const BAD_CA: i64 = 2;
const UNKNOWN_ISSUER: i64 = 3;
const NAME_MISMATCH: i64 = 4;
const EXPIRED: i64 = 5;
const BAD_CERTIFICATE: i64 = 6;
const PROTOCOL: i64 = 7;
const TRUNCATED: i64 = 8;
const PEER_ALERT: i64 = 9;

pub struct Tls {
    conn: rustls::Connection,
    error: i64,
    /// The transport reached its end.
    ended: bool,
}

fn code(e: &rustls::Error) -> i64 {
    use CertificateError as C;
    match e {
        rustls::Error::InvalidCertificate(c) => match c {
            C::UnknownIssuer => UNKNOWN_ISSUER,
            C::NotValidForName | C::NotValidForNameContext { .. } => NAME_MISMATCH,
            C::Expired
            | C::ExpiredContext { .. }
            | C::NotValidYet
            | C::NotValidYetContext { .. } => EXPIRED,
            _ => BAD_CERTIFICATE,
        },
        rustls::Error::AlertReceived(_) => PEER_ALERT,
        _ => PROTOCOL,
    }
}

fn config(extra_ca: &[u8]) -> Result<ClientConfig, i64> {
    let mut roots = RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    if !extra_ca.is_empty() {
        // as Node with a list of CAs: an unusable entry does not take the others with it
        let certs = CertificateDer::pem_slice_iter(extra_ca).filter_map(Result::ok);
        let (added, _) = roots.add_parsable_certificates(certs);
        if added == 0 {
            return Err(BAD_CA);
        }
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| PROTOCOL)?
        .with_root_certificates(roots)
        .with_no_client_auth())
}

fn connect(server_name: &str, extra_ca: &[u8]) -> Result<Tls, i64> {
    let name = ServerName::try_from(server_name.to_owned()).map_err(|_| BAD_NAME)?;
    let conn = ClientConnection::new(Arc::new(config(extra_ca)?), name).map_err(|_| PROTOCOL)?;
    Ok(Tls {
        conn: conn.into(),
        error: 0,
        ended: false,
    })
}

/// A client that will accept only a certificate for `server_name` (a DNS name
/// or an IP address), chained to the bundled Mozilla roots or to a certificate
/// of `extra_ca` (PEM; empty for none). A certificate of `extra_ca` that cannot
/// be used is skipped; a block without its END line can also take the one after it,
/// as in one CA string given to Node. `err` is 0, 1 (name), 2 (`extra_ca` is not empty and none
/// of it is usable) or 7.
pub fn tls_client(server_name: &str, extra_ca: &[u8], err: &mut i64) -> Option<Tls> {
    match connect(server_name, extra_ca) {
        Ok(t) => {
            *err = 0;
            Some(t)
        }
        Err(code) => {
            *err = code;
            None
        }
    }
}

/// Takes network bytes and processes them. Returns how many of `input` were
/// taken: 0 when `input` is empty, after an error, a close_notify or
/// `tls_feed_end`, or while unread plaintext fills the buffer.
pub fn tls_feed(t: &mut Tls, input: &[u8]) -> i64 {
    // rustls reads an empty source as the end of the stream
    if input.is_empty() || t.error != 0 || t.ended {
        return 0;
    }
    let mut rest = input;
    // the only errors are a full buffer, which takes nothing
    let used = t.conn.read_tls(&mut rest).unwrap_or(0);
    if let Err(e) = t.conn.process_new_packets() {
        t.error = code(&e);
    }
    used as i64
}

/// The transport reached its end. Without a close_notify before it, the next
/// `tls_read` that has no plaintext left reports a truncated stream.
pub fn tls_feed_end(t: &mut Tls) {
    t.ended = true;
}

/// Moves bytes to be sent to the peer into `out`; 0 means none are pending or
/// `out` is empty. Also valid after an error: the alert for the peer is here.
pub fn tls_take(t: &mut Tls, out: &mut [u8]) -> i64 {
    let mut rest: &mut [u8] = out;
    let room = rest.len();
    // writing into a slice cannot fail
    let _ = t.conn.write_tls(&mut rest);
    (room - rest.len()) as i64
}

/// Reads plaintext into `out[at..]`. A positive result is the number of bytes,
/// 0 means none yet (or no room), -1 a clean end (close_notify), -2 a failure.
pub fn tls_read(t: &mut Tls, out: &mut [u8], at: i64) -> i64 {
    if t.error != 0 {
        return -2;
    }
    let Some(room) = usize::try_from(at).ok().and_then(|at| out.get_mut(at..)) else {
        return 0;
    };
    if room.is_empty() {
        return 0;
    }
    match t.conn.reader().read(room) {
        Ok(0) => -1,
        Ok(n) => n as i64,
        Err(e) if e.kind() == ErrorKind::WouldBlock && !t.ended => 0,
        Err(_) => {
            t.error = TRUNCATED;
            -2
        }
    }
}

/// Queues plaintext. Returns how many bytes of `data` were accepted, fewer than
/// all when the send buffer is full (`tls_take` empties it), 0 after an error.
/// Bytes accepted during the handshake are sent only after the peer is verified.
pub fn tls_write(t: &mut Tls, data: &[u8]) -> i64 {
    if t.error != 0 {
        return 0;
    }
    t.conn.writer().write(data).map_or(0, |n| n as i64)
}

/// Queues close_notify; `tls_take` returns it.
pub fn tls_close(t: &mut Tls) {
    t.conn.send_close_notify();
}

pub fn tls_handshaking(t: &Tls) -> bool {
    t.conn.is_handshaking()
}

/// The first error: 0 none, 1 server name, 2 no usable extra CA, 3 unknown issuer,
/// 4 name mismatch, 5 expired or not yet valid, 6 other certificate fault,
/// 7 protocol, 8 truncated, 9 alert from the peer.
pub fn tls_error(t: &Tls) -> i64 {
    t.error
}

/// Writes the SHA-256 of the peer's end-entity certificate (DER) into the first
/// 32 bytes of `out`. False, with `out` unchanged, before the handshake is done
/// or when `out` is shorter than 32.
pub fn tls_peer_sha256(t: &Tls, out: &mut [u8]) -> bool {
    if t.conn.is_handshaking() {
        return false;
    }
    let Some(cert) = t.conn.peer_certificates().and_then(|chain| chain.first()) else {
        return false;
    };
    let Some(digest) = out.get_mut(..32) else {
        return false;
    };
    digest.copy_from_slice(ring::digest::digest(&ring::digest::SHA256, cert).as_ref());
    true
}
