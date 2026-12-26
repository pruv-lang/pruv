//! Streaming zlib (RFC 1950) compression and decompression, raw DEFLATE (RFC 1951)
//! decompression, and the zlib checksums.
//!
//! Each call reports the bytes it consumed and produced through `consumed` and
//! `produced`. Results: 0 means call again (more input or more output room),
//! 1 means the stream ended, negative values are errors.

use zlib_rs::{Deflate, DeflateError, DeflateFlush, Inflate, InflateError, InflateFlush, Status};

/// The stream was misused, such as compressing after the finishing call ended it.
pub const Z_STREAM_ERROR: i64 = -2;
/// The compressed input is corrupt (including a bad checksum or a preset dictionary).
pub const Z_DATA_ERROR: i64 = -3;
/// The library could not allocate its working memory.
pub const Z_MEM_ERROR: i64 = -4;
/// Decompressing would produce more than the stream's output budget.
pub const Z_OUTPUT_LIMIT: i64 = -5;

/// A zlib compression stream.
pub struct ZDeflate {
    inner: Deflate,
    ended: bool,
}

/// A zlib or raw DEFLATE decompression stream with an output budget.
pub struct ZInflate {
    inner: Inflate,
    zlib_header: bool,
    budget: u64,
    ended: bool,
}

fn deflate_code(e: DeflateError) -> i64 {
    match e {
        DeflateError::StreamError => Z_STREAM_ERROR,
        DeflateError::DataError => Z_DATA_ERROR,
        DeflateError::MemError => Z_MEM_ERROR,
    }
}

fn inflate_code(e: InflateError) -> i64 {
    match e {
        InflateError::StreamError => Z_STREAM_ERROR,
        InflateError::MemError => Z_MEM_ERROR,
        InflateError::NeedDict { .. } | InflateError::DataError => Z_DATA_ERROR,
    }
}

/// Start a zlib stream at `level` 0 (store) through 9, or -1 for the zlib default (6).
/// Another level sets `err` to 2 and returns None. Success sets `err` to 0.
pub fn zlib_deflate_begin(level: i64, err: &mut i64) -> Option<ZDeflate> {
    if !(-1..=9).contains(&level) {
        *err = 2;
        return None;
    }
    *err = 0;
    Some(ZDeflate {
        inner: Deflate::new(level as i32, true, 15),
        ended: false,
    })
}

/// Compress from `input` into `out`. With `finish`, the caller promises no further
/// input and must repeat the call (with the unconsumed rest) until it returns 1.
/// Without `finish`, output may lag the input until a finishing call.
/// With `finish` and more than 4 GiB of input, the call compresses without
/// finishing; later calls with the shorter rest finish the stream.
pub fn zlib_deflate(
    z: &mut ZDeflate,
    input: &[u8],
    out: &mut [u8],
    finish: bool,
    consumed: &mut i64,
    produced: &mut i64,
) -> i64 {
    *consumed = 0;
    *produced = 0;
    if z.ended {
        return if input.is_empty() { 1 } else { Z_STREAM_ERROR };
    }
    let (in0, out0) = (z.inner.total_in(), z.inner.total_out());
    // zlib reads at most u32::MAX bytes per call and would end the stream after
    // that prefix, so finish only once the whole rest fits in one call.
    let flush = if finish && input.len() <= u32::MAX as usize {
        DeflateFlush::Finish
    } else {
        DeflateFlush::NoFlush
    };
    let status = z.inner.compress(input, out, flush);
    *consumed = (z.inner.total_in() - in0) as i64;
    *produced = (z.inner.total_out() - out0) as i64;
    match status {
        Ok(Status::StreamEnd) => {
            z.ended = true;
            1
        }
        Ok(_) => 0,
        Err(e) => deflate_code(e),
    }
}

/// Start the next stream on the same working memory and level.
pub fn zlib_deflate_reset(z: &mut ZDeflate) {
    z.inner.reset();
    z.ended = false;
}

/// Release a compression stream.
pub fn zlib_deflate_end(_: ZDeflate) {}

/// Start a zlib decompression stream that may produce at most `max_out` bytes in
/// total. A negative budget sets `err` to 2 and returns None.
pub fn zlib_inflate_begin(max_out: i64, err: &mut i64) -> Option<ZInflate> {
    inflate_begin(true, max_out, err)
}

/// `zlib_inflate_begin` for raw DEFLATE (no header or checksum), such as a ZIP
/// entry. The stream uses the same calls, budget and result codes.
pub fn zlib_inflate_raw_begin(max_out: i64, err: &mut i64) -> Option<ZInflate> {
    inflate_begin(false, max_out, err)
}

fn inflate_begin(zlib_header: bool, max_out: i64, err: &mut i64) -> Option<ZInflate> {
    let Ok(budget) = u64::try_from(max_out) else {
        *err = 2;
        return None;
    };
    *err = 0;
    Some(ZInflate {
        inner: Inflate::new(zlib_header, 15),
        zlib_header,
        budget,
        ended: false,
    })
}

/// Decompress from `input` into `out`. Returns 1 once the stream (with the zlib
/// checksum) ended; `consumed` then marks where the stream stopped, and any
/// rest of `input` lies after the stream. A call after the end consumes nothing:
/// it returns 1 for empty input and `Z_DATA_ERROR` for bytes after the stream.
/// Returns `Z_OUTPUT_LIMIT` when the stream needs output beyond the budget.
pub fn zlib_inflate(
    z: &mut ZInflate,
    input: &[u8],
    out: &mut [u8],
    consumed: &mut i64,
    produced: &mut i64,
) -> i64 {
    *consumed = 0;
    *produced = 0;
    if z.ended {
        return if input.is_empty() { 1 } else { Z_DATA_ERROR };
    }
    let (in0, out0) = (z.inner.total_in(), z.inner.total_out());
    // Only the probe below goes past the budget, and the stream stays refused.
    let Some(left) = z.budget.checked_sub(out0) else {
        return Z_OUTPUT_LIMIT;
    };
    let capped = left < out.len() as u64;
    let room = if capped { left as usize } else { out.len() };
    let status = z
        .inner
        .decompress(input, &mut out[..room], InflateFlush::NoFlush);
    let used = z.inner.total_in() - in0;
    let made = z.inner.total_out() - out0;
    *consumed = used as i64;
    *produced = made as i64;
    match status {
        Ok(Status::StreamEnd) => {
            z.ended = true;
            1
        }
        Ok(_) if capped && used == 0 && made == 0 => {
            if input.is_empty() {
                past_budget(z)
            } else {
                Z_OUTPUT_LIMIT
            }
        }
        Ok(_) => 0,
        Err(e) => inflate_code(e),
    }
}

// The library can take in the last input bytes and still hold output (raw
// DEFLATE has no trailer to wait for). With no input left, one scratch byte tells
// whether the stream ends here or needs more than the budget.
fn past_budget(z: &mut ZInflate) -> i64 {
    let mut spare = [0u8; 1];
    let out0 = z.inner.total_out();
    let status = z.inner.decompress(&[], &mut spare, InflateFlush::NoFlush);
    if z.inner.total_out() > out0 {
        return Z_OUTPUT_LIMIT;
    }
    match status {
        Ok(Status::StreamEnd) => {
            z.ended = true;
            1
        }
        Ok(_) => 0,
        Err(e) => inflate_code(e),
    }
}

/// Start the next stream of the same format with a fresh budget, keeping the
/// working memory.
/// A negative budget returns false and leaves the stream unchanged.
pub fn zlib_inflate_reset(z: &mut ZInflate, max_out: i64) -> bool {
    let Ok(budget) = u64::try_from(max_out) else {
        return false;
    };
    z.inner.reset(z.zlib_header);
    z.budget = budget;
    z.ended = false;
    true
}

/// Release a decompression stream.
pub fn zlib_inflate_end(_: ZInflate) {}

/// Continue a CRC-32 (ISO-HDLC, as in zlib and gzip) from `crc`; start with 0.
/// Only the low 32 bits of `crc` are read.
#[inline]
pub fn crc32_update(crc: i64, bytes: &[u8]) -> i64 {
    i64::from(zlib_rs::crc32::crc32(crc as u32, bytes))
}

/// Continue an Adler-32 from `adler`; start with 1. Only the low 32 bits are read.
#[inline]
pub fn adler32_update(adler: i64, bytes: &[u8]) -> i64 {
    i64::from(zlib_rs::adler32::adler32(adler as u32, bytes))
}
