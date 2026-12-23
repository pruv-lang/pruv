mod checked;
mod generated;

use std::fs;

fn main() {
    let object = fs::read("object.zlib").unwrap();
    let raw = fs::read("object.raw").unwrap();
    let id = fs::read("object.sha1").unwrap();
    let crc: i64 = fs::read_to_string("object.crc").unwrap().trim().parse().unwrap();
    let n = raw.len() as i64;
    let mut trailing = object.clone();
    trailing.push(0);
    for (digest, crc_of) in [
        (checked::inflate_digest as fn(&[u8], i64) -> Option<Vec<u8>>, checked::crc_of as fn(&[u8], &[u8]) -> i64),
        (generated::inflate_digest, generated::crc_of),
    ] {
        assert_eq!(digest(&object, n), Some(id.clone()));
        assert_eq!(digest(&object, n + 1), Some(id.clone()));
        assert_eq!(digest(&object, n - 1), None);
        assert_eq!(digest(&trailing, n), None);
        assert_eq!(digest(&object[..object.len() - 1], n), None);
        assert_eq!(digest(&object[..object.len() / 2], n), None);
        assert_eq!(digest(&[], n), None);
        let (a, b) = raw.split_at(raw.len() / 3);
        assert_eq!(crc_of(a, b), crc);
        assert_eq!(crc_of(&[], &[]), 0);
    }
}
