use pruv_crypto::{sha1_begin, sha1_finish, sha1_finish_into, sha1_update};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn digest(chunks: &[&[u8]]) -> String {
    let mut h = sha1_begin();
    for c in chunks {
        sha1_update(&mut h, c);
    }
    hex(&sha1_finish(h))
}

#[test]
fn fips_vectors() {
    assert_eq!(digest(&[]), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    assert_eq!(
        digest(&[b"abc"]),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    assert_eq!(
        digest(&[b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"]),
        "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
    );
    let million = vec![b'a'; 1_000_000];
    assert_eq!(
        digest(&[&million]),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );
}

#[test]
fn git_blob_ids() {
    assert_eq!(
        digest(&[b"blob 0\0"]),
        "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
    );
    assert_eq!(
        digest(&[b"blob 6\0", b"hello\n"]),
        "ce013625030ba8dba906f756967f9e9ca394464a"
    );
}

#[test]
fn chunking_does_not_change_the_digest() {
    let data: Vec<u8> = (0..10_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let whole = digest(&[&data]);
    let bytes: Vec<&[u8]> = data.chunks(1).collect();
    assert_eq!(digest(&bytes), whole);
    for step in [3usize, 63, 64, 65, 4097] {
        let parts: Vec<&[u8]> = data.chunks(step).collect();
        assert_eq!(digest(&parts), whole, "step {step}");
    }
}

#[test]
fn finish_into_writes_only_twenty_bytes() {
    let mut h = sha1_begin();
    sha1_update(&mut h, b"abc");
    let mut out = [0xAAu8; 32];
    sha1_finish_into(h, &mut out);
    assert_eq!(hex(&out[..20]), "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert!(out[20..].iter().all(|&b| b == 0xAA));
}

#[test]
fn clone_mid_stream_matches_an_independent_implementation() {
    use sha1::Digest;
    for len in [0, 1, 55, 56, 63, 64, 65, 4097] {
        let data: Vec<u8> = (0..len).map(|i| (i * 7 + 3) as u8).collect();
        let (head, tail) = data.split_at(len / 2);
        let mut state = sha1_begin();
        sha1_update(&mut state, head);
        let fork = state.clone();
        sha1_update(&mut state, tail);
        assert_eq!(sha1_finish(state), sha1::Sha1::digest(&data)[..]);
        assert_eq!(sha1_finish(fork), sha1::Sha1::digest(head)[..]);
    }
}
