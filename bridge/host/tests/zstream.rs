use pruv_host::*;

fn sample(n: usize) -> Vec<u8> {
    // Mixed text and pseudo-random bytes so blocks use both literals and matches.
    let mut x: u32 = 0x1234_5678;
    (0..n)
        .map(|i| {
            if (i / 1000) % 2 == 0 {
                b"tree 4b825dc6 blob e69de29b\n"[i % 28]
            } else {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            }
        })
        .collect()
}

fn deflate_all(level: i64, data: &[u8], in_step: usize, out_step: usize) -> Vec<u8> {
    let mut err = -1;
    let mut z = zlib_deflate_begin(level, &mut err).unwrap();
    assert_eq!(err, 0);
    let mut out = Vec::new();
    let mut pos = 0;
    loop {
        let end = (pos + in_step).min(data.len());
        let finish = end == data.len();
        let mut buf = vec![0u8; out_step];
        let (mut used, mut made) = (-1, -1);
        let r = zlib_deflate(
            &mut z,
            &data[pos..end],
            &mut buf,
            finish,
            &mut used,
            &mut made,
        );
        assert!(r == 0 || r == 1, "deflate result {r}");
        pos += used as usize;
        out.extend_from_slice(&buf[..made as usize]);
        if r == 1 {
            assert!(finish && pos == data.len());
            break;
        }
    }
    zlib_deflate_end(z);
    out
}

/// Inflate in steps; returns the result code and output, and where the stream stopped.
fn inflate_all(
    data: &[u8],
    max_out: i64,
    in_step: usize,
    out_step: usize,
) -> (i64, Vec<u8>, usize) {
    let mut err = -1;
    let mut z = zlib_inflate_begin(max_out, &mut err).unwrap();
    feed(&mut z, data, in_step, out_step)
}

/// `inflate_all` on a stream that is already open.
fn feed(z: &mut ZInflate, data: &[u8], in_step: usize, out_step: usize) -> (i64, Vec<u8>, usize) {
    let mut out = Vec::new();
    let mut pos = 0;
    let mut idle = 0;
    loop {
        let end = (pos + in_step).min(data.len());
        let mut buf = vec![0u8; out_step];
        let (mut used, mut made) = (-1, -1);
        let r = zlib_inflate(z, &data[pos..end], &mut buf, &mut used, &mut made);
        pos += used as usize;
        out.extend_from_slice(&buf[..made as usize]);
        if r != 0 {
            return (r, out, pos);
        }
        if used == 0 && made == 0 {
            idle += 1;
            if idle > 2 {
                return (0, out, pos);
            }
        } else {
            idle = 0;
        }
    }
}

#[test]
fn round_trip_every_level_and_tiny_buffers() {
    let data = sample(70_000);
    for level in -1..=9 {
        for (is, os) in [(1 << 20, 1 << 20), (7, 3), (4096, 1), (1, 1)] {
            let z = deflate_all(level, &data, is, os);
            // Another implementation reads our stream.
            assert_eq!(
                miniz_oxide::inflate::decompress_to_vec_zlib(&z).unwrap(),
                data
            );
            let (r, back, stop) = inflate_all(&z, data.len() as i64, os.max(1), is.min(4096));
            let (r1, back1, _) = inflate_all(&z, data.len() as i64, 1, 1);
            assert_eq!(
                (r1, back1.as_slice()),
                (1, data.as_slice()),
                "level {level} one byte"
            );
            assert_eq!((r, stop), (1, z.len()), "level {level}");
            assert_eq!(back, data);
        }
    }
}

#[test]
fn empty_input_and_reset() {
    let z = deflate_all(1, b"", 1, 64);
    assert_eq!(
        miniz_oxide::inflate::decompress_to_vec_zlib(&z).unwrap(),
        b""
    );
    let mut err = 0;
    let mut d = zlib_deflate_begin(6, &mut err).unwrap();
    let mut buf = [0u8; 256];
    let (mut used, mut made) = (0, 0);
    for text in [&b"first"[..], b"second"] {
        assert_eq!(
            zlib_deflate(&mut d, text, &mut buf, true, &mut used, &mut made),
            1
        );
        let out = miniz_oxide::inflate::decompress_to_vec_zlib(&buf[..made as usize]).unwrap();
        assert_eq!(out, text);
        // Calls after the end: empty input stays ended, more input is misuse.
        assert_eq!(
            zlib_deflate(&mut d, b"", &mut buf, true, &mut used, &mut made),
            1
        );
        assert_eq!((used, made), (0, 0));
        assert_eq!(
            zlib_deflate(&mut d, b"x", &mut buf, true, &mut used, &mut made),
            Z_STREAM_ERROR
        );
        zlib_deflate_reset(&mut d);
    }
}

#[test]
fn levels_outside_range_and_negative_budget() {
    let mut err = 0;
    assert!(zlib_deflate_begin(10, &mut err).is_none());
    assert_eq!(err, 2);
    assert!(zlib_deflate_begin(-2, &mut err).is_none());
    assert!(zlib_inflate_begin(-1, &mut err).is_none());
    assert_eq!(err, 2);
}

#[test]
fn git_loose_object() {
    // `printf 'hello\n' | git hash-object -w --stdin` stores zlib("blob 6\0hello\n").
    let object = b"blob 6\0hello\n";
    let stored = miniz_oxide::deflate::compress_to_vec_zlib(object, 1);
    let (r, out, stop) = inflate_all(&stored, 64, 3, 2);
    assert_eq!((r, out.as_slice(), stop), (1, &object[..], stored.len()));
}

#[test]
fn bytes_after_the_stream() {
    let mut stream = miniz_oxide::deflate::compress_to_vec_zlib(b"packed object", 6);
    let n = stream.len();
    stream.extend_from_slice(b"NEXT");
    // One call: the end is reported where the stream stopped.
    let mut err = 0;
    let mut z = zlib_inflate_begin(100, &mut err).unwrap();
    let mut buf = [0u8; 64];
    let (mut used, mut made) = (0, 0);
    assert_eq!(
        zlib_inflate(&mut z, &stream, &mut buf, &mut used, &mut made),
        1
    );
    assert_eq!(
        (used as usize, &buf[..made as usize]),
        (n, &b"packed object"[..])
    );
    // Feeding the rest afterwards is an error; empty input stays ended.
    assert_eq!(
        zlib_inflate(&mut z, &stream[n..], &mut buf, &mut used, &mut made),
        Z_DATA_ERROR
    );
    assert_eq!((used, made), (0, 0));
    assert_eq!(zlib_inflate(&mut z, b"", &mut buf, &mut used, &mut made), 1);
    // Reset reads the next stream with the same working memory.
    let next = miniz_oxide::deflate::compress_to_vec_zlib(b"second", 6);
    assert!(zlib_inflate_reset(&mut z, 6));
    assert!(!zlib_inflate_reset(&mut z, -1));
    assert_eq!(
        zlib_inflate(&mut z, &next, &mut buf, &mut used, &mut made),
        1
    );
    assert_eq!(&buf[..made as usize], b"second");
    zlib_inflate_end(z);
}

#[test]
fn corrupt_input() {
    let mut stream = miniz_oxide::deflate::compress_to_vec_zlib(&sample(5000), 6);
    let n = stream.len();
    // Bad checksum.
    stream[n - 1] ^= 1;
    assert_eq!(
        inflate_all(&stream, 10_000, 1 << 20, 1 << 20).0,
        Z_DATA_ERROR
    );
    // Bad header, raw DEFLATE and a preset dictionary flag.
    assert_eq!(inflate_all(b"\x78\x9d\x00", 10, 8, 8).0, Z_DATA_ERROR);
    let raw = miniz_oxide::deflate::compress_to_vec(b"raw", 6);
    assert_eq!(inflate_all(&raw, 10, 8, 8).0, Z_DATA_ERROR);
    assert_eq!(
        inflate_all(b"\x78\xbb\x00\x00\x00\x01", 10, 8, 8).0,
        Z_DATA_ERROR
    );
    // Truncated: no end, no error, waits for input.
    let good = miniz_oxide::deflate::compress_to_vec_zlib(b"truncated stream", 6);
    let (r, out, _) = inflate_all(&good[..good.len() - 2], 100, 1 << 20, 1 << 20);
    assert_eq!((r, out.as_slice()), (0, &b"truncated stream"[..]));
}

#[test]
fn output_budget() {
    let data = sample(20_000);
    let stream = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
    // Exactly the size fits, also when the checksum arrives after the last output byte.
    for step in [1, 5, 1 << 20] {
        let (r, out, _) = inflate_all(&stream, data.len() as i64, step, 1 << 20);
        assert_eq!((r, out.len()), (1, data.len()));
    }
    let (r, out, _) = inflate_all(&stream, data.len() as i64 - 1, 1 << 20, 1 << 20);
    assert_eq!((r, out.len()), (Z_OUTPUT_LIMIT, data.len() - 1));
    let (r, out, _) = inflate_all(&stream, 0, 1 << 20, 1 << 20);
    assert_eq!((r, out.len()), (Z_OUTPUT_LIMIT, 0));
    // An empty stream fits a zero budget.
    let empty = miniz_oxide::deflate::compress_to_vec_zlib(b"", 6);
    assert_eq!(inflate_all(&empty, 0, 1, 1).0, 1);
}

fn raw(max_out: i64) -> ZInflate {
    let mut err = -1;
    let z = zlib_inflate_raw_begin(max_out, &mut err).unwrap();
    assert_eq!(err, 0);
    z
}

#[test]
fn raw_deflate_in_steps() {
    let data = sample(70_000);
    for level in [0, 1, 6, 9] {
        let mut stream = miniz_oxide::deflate::compress_to_vec(&data, level);
        let n = stream.len();
        // A ZIP reader knows where an entry ends; the stream reports the same place.
        stream.extend_from_slice(b"PK\x07\x08 next record");
        for (is, os) in [(1 << 20, 1 << 20), (7, 3), (4096, 1), (1, 4096)] {
            let (r, out, stop) = feed(&mut raw(data.len() as i64), &stream, is, os);
            assert_eq!((r, stop), (1, n), "level {level} steps {is}/{os}");
            assert_eq!(out, data);
        }
    }
    let mut err = -1;
    assert!(zlib_inflate_raw_begin(-1, &mut err).is_none());
    assert_eq!(err, 2);
}

#[test]
fn raw_deflate_reasons() {
    let text = b"raw entry, raw entry, raw entry";
    let stream = miniz_oxide::deflate::compress_to_vec(text, 6);
    let cut = &stream[..stream.len() - 2];
    assert_eq!(feed(&mut raw(100), cut, 1 << 20, 1 << 20).0, 0, "truncated");
    // Block type 3 is reserved.
    assert_eq!(feed(&mut raw(100), b"\x07\x00", 8, 8).0, Z_DATA_ERROR);
    // A zlib stream is not raw DEFLATE.
    let wrapped = miniz_oxide::deflate::compress_to_vec_zlib(text, 6);
    assert_eq!(feed(&mut raw(100), &wrapped, 1 << 20, 8).0, Z_DATA_ERROR);
    let empty = miniz_oxide::deflate::compress_to_vec(b"", 6);
    assert_eq!(feed(&mut raw(0), &empty, 1, 1).0, 1);
    // A stored block that is not the final one, cut right at the budget.
    assert_eq!(feed(&mut raw(2), b"\x00\x02\x00\xfd\xffab", 64, 64).0, 0);
    // After the end only empty input is accepted.
    let mut z = raw(100);
    assert_eq!(feed(&mut z, &stream, 1 << 20, 1 << 20).0, 1);
    let (mut buf, mut used, mut made) = ([0u8; 8], -1, -1);
    assert_eq!(zlib_inflate(&mut z, b"", &mut buf, &mut used, &mut made), 1);
    assert_eq!(zlib_inflate(&mut z, b"x", &mut buf, &mut used, &mut made), Z_DATA_ERROR);
    assert_eq!((used, made), (0, 0));
}

// Long matches: the library can hold output after it has taken all of the input,
// and no checksum follows, so the budget must still be reported.
#[test]
fn raw_deflate_output_budget() {
    for len in [1usize, 2, 300, 65_536, 1 << 20] {
        let data = vec![0u8; len];
        let stream = miniz_oxide::deflate::compress_to_vec(&data, 9);
        for (is, os) in [(1 << 21, 1 << 21), (1, 1 << 21), (1 << 21, 7)] {
            let (r, out, stop) = feed(&mut raw(len as i64), &stream, is, os);
            assert_eq!((r, out.len(), stop), (1, len, stream.len()), "exact {len} {is}/{os}");
            for budget in [len - 1, len / 2, 0] {
                let mut z = raw(budget as i64);
                let (r, out, _) = feed(&mut z, &stream, is, os);
                assert_eq!((r, out.len()), (Z_OUTPUT_LIMIT, budget), "{len} {budget} {is}/{os}");
                // The refusal stays.
                let mut buf = [0u8; 8];
                let (mut used, mut made) = (-1, -1);
                for input in [&[][..], &stream[..]] {
                    let r = zlib_inflate(&mut z, input, &mut buf, &mut used, &mut made);
                    assert_eq!(r, Z_OUTPUT_LIMIT, "{len} {budget} {is}/{os}");
                    assert_eq!(made, 0);
                }
            }
        }
    }
}

// The same probe serves zlib streams: one cut before its checksum that also needs
// more than the budget is refused, not reported as waiting for input.
#[test]
fn zlib_cut_stream_past_the_budget() {
    let stream = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0u8; 65_536], 9);
    let cut = &stream[..stream.len() - 4];
    // One byte over: all of the input is in before the refusal.
    let (r, out, stop) = inflate_all(cut, 65_535, 1 << 20, 1 << 20);
    assert_eq!((r, out.len(), stop), (Z_OUTPUT_LIMIT, 65_535, cut.len()));
}

#[test]
fn raw_deflate_reset_keeps_format() {
    let mut z = raw(64);
    for text in [&b"first entry"[..], b"second entry"] {
        let stream = miniz_oxide::deflate::compress_to_vec(text, 6);
        let (r, out, stop) = feed(&mut z, &stream, 3, 2);
        assert_eq!((r, out.as_slice(), stop), (1, text, stream.len()));
        assert!(zlib_inflate_reset(&mut z, 64));
    }
    // A refused stream is usable again after a reset.
    let stream = miniz_oxide::deflate::compress_to_vec(&[7u8; 500], 6);
    assert_eq!(feed(&mut z, &stream, 1 << 20, 1 << 20).0, Z_OUTPUT_LIMIT);
    assert!(zlib_inflate_reset(&mut z, 500));
    assert_eq!(feed(&mut z, &stream, 1 << 20, 1 << 20).0, 1);
    zlib_inflate_end(z);
}

#[test]
fn checksums() {
    assert_eq!(crc32_update(0, b"123456789"), 0xCBF4_3926);
    assert_eq!(
        crc32_update(crc32_update(0, b"1234"), b"56789"),
        0xCBF4_3926
    );
    assert_eq!(crc32_update(0, b""), 0);
    assert_eq!(adler32_update(1, b"Wikipedia"), 0x11E6_0398);
    assert_eq!(
        adler32_update(adler32_update(1, b"Wiki"), b"pedia"),
        0x11E6_0398
    );
    assert_eq!(adler32_update(1, b""), 1);
    let data = sample(100_000);
    let stream = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
    let trailer = u32::from_be_bytes(stream[stream.len() - 4..].try_into().unwrap());
    assert_eq!(adler32_update(1, &data), i64::from(trailer));
}

#[test]
fn checksums_read_low_32_bits() {
    assert_eq!(crc32_update(-1, b""), 0xFFFF_FFFF);
    assert_eq!(
        crc32_update(1 << 32, b"123456789"),
        crc32_update(0, b"123456789")
    );
    assert_eq!(
        adler32_update((1 << 40) | 1, b"abc"),
        adler32_update(1, b"abc")
    );
    let r = adler32_update(-7, b"abc");
    assert!((0..=0xFFFF_FFFF).contains(&r));
}

#[test]
fn random_and_clocks() {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    assert!(random_bytes(&mut a) && random_bytes(&mut b));
    assert_ne!(a, b);
    assert!(random_bytes(&mut []));
    let wall = now_ns();
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as i64;
    assert!((since - wall).abs() < 5_000_000_000);
    let t0 = monotonic_ns();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let t1 = monotonic_ns();
    assert!(0 <= t0 && t0 + 2_000_000 <= t1);
}

// zlib reads at most u32::MAX bytes per call; a finishing call with more input
// must not end the stream after that prefix. About 5 GiB of zero pages.
#[test]
#[ignore]
#[cfg(target_pointer_width = "64")]
fn finish_with_more_than_four_gib() {
    let data = vec![0u8; (1usize << 32) + (1 << 20)];
    let mut err = 0;
    let mut z = zlib_deflate_begin(1, &mut err).unwrap();
    let mut out = vec![0u8; 1 << 27];
    let mut packed = Vec::new();
    let mut pos = 0usize;
    loop {
        let (mut used, mut made) = (0, 0);
        let r = zlib_deflate(&mut z, &data[pos..], &mut out, true, &mut used, &mut made);
        assert!(r >= 0, "deflate error {r}");
        pos += used as usize;
        packed.extend_from_slice(&out[..made as usize]);
        if r == 1 {
            break;
        }
    }
    assert_eq!(pos, data.len());
    let mut z = zlib_inflate_begin(data.len() as i64, &mut err).unwrap();
    let mut total = 0usize;
    let mut at = 0usize;
    loop {
        let (mut used, mut made) = (0, 0);
        let r = zlib_inflate(&mut z, &packed[at..], &mut out, &mut used, &mut made);
        assert!(r >= 0, "inflate error {r}");
        assert!(out[..made as usize].iter().all(|&b| b == 0));
        at += used as usize;
        total += made as usize;
        if r == 1 {
            break;
        }
    }
    assert_eq!((total, at), (data.len(), packed.len()));
}
