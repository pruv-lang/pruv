//! Glue for pkgs/x509: turns the algorithm number chosen in sig.pruv into
//! ring's verifier. Every decision and check is made in the Pruv code.
use ring::signature as s;

pub fn verify(algorithm: i64, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let alg: &'static dyn s::VerificationAlgorithm = match algorithm {
        1 => &s::ECDSA_P256_SHA256_ASN1,
        2 => &s::ECDSA_P256_SHA384_ASN1,
        3 => &s::ECDSA_P384_SHA256_ASN1,
        4 => &s::ECDSA_P384_SHA384_ASN1,
        5 => &s::RSA_PKCS1_2048_8192_SHA256,
        6 => &s::RSA_PKCS1_2048_8192_SHA384,
        7 => &s::RSA_PKCS1_2048_8192_SHA512,
        8 => &s::RSA_PSS_2048_8192_SHA256,
        9 => &s::RSA_PSS_2048_8192_SHA384,
        10 => &s::RSA_PSS_2048_8192_SHA512,
        11 => &s::ED25519,
        _ => return false,
    };
    s::UnparsedPublicKey::new(alg, key)
        .verify(message, signature)
        .is_ok()
}
