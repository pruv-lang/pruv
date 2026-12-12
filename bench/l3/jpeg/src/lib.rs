//! Synchronous C1 entry. Only the codec owns buffers across the G6 boundary.
extern crate self as jpeg_host;

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use std::cell::Cell;
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

mod verified {
    include!(concat!(env!("OUT_DIR"), "/job.rs"));
}
mod hand;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Encoded(Vec<u8>),
    Unchanged,
    NotJpeg,
    Decode,
    Encode,
    Limit,
}

// G6b has no owned byte result. A synchronous call publishes exactly once,
// after encoding succeeds. No adapter calls user code or yields.
thread_local! {
    static OUTPUT: Cell<Option<Vec<u8>>> = const { Cell::new(None) };
}

fn run(data: &[u8], entry: fn(&[u8]) -> i64) -> Outcome {
    if data.len() as u64 > 1 << 40 {
        return Outcome::Limit;
    }
    let status = entry(data);
    let bytes = OUTPUT.take();
    match status {
        0 => bytes.map_or(Outcome::Encode, Outcome::Encoded),
        1 => Outcome::Unchanged,
        2 => Outcome::NotJpeg,
        4 => Outcome::Encode,
        5 => Outcome::Limit,
        _ => Outcome::Decode,
    }
}

pub fn shrink_jpeg(data: &[u8]) -> Outcome {
    run(data, verified::shrink_jpeg)
}

pub fn hand_jpeg(data: &[u8]) -> Outcome {
    run(data, hand::shrink_jpeg)
}

fn decode(data: &[u8], orientation: i64) -> i64 {
    decode_with(data, orientation, verified::allowed, verified::decoded)
}

fn decode_with(
    data: &[u8],
    orientation: i64,
    allowed: fn(i64, i64) -> bool,
    decoded: fn(&[u8], i64, i64, i64) -> i64,
) -> i64 {
    // Confine codec errors and panics to the adapter. The callback is
    // outside catch_unwind so a failed proof contract cannot look like bad input.
    let result = std::panic::catch_unwind(|| {
        let opts = DecoderOptions::default()
            .set_strict_mode(true)
            .set_max_width(65535)
            .set_max_height(65535)
            .jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(data), opts);
        decoder.decode_headers().map_err(|_| 3)?;
        let (w, h) = decoder.dimensions().ok_or(3)?;
        if w > 65535 || h > 65535 || !allowed(w as i64, h as i64) {
            return Err(5);
        }
        let rgb = decoder.decode().map_err(|_| 3)?;
        if rgb.len() != 3 * w * h {
            return Err(3);
        }
        Ok((rgb, w, h))
    });
    match result {
        Ok(Ok((rgb, w, h))) => decoded(&rgb, w as i64, h as i64, orientation),
        Ok(Err(code)) => code,
        Err(_) => 3,
    }
}

fn encode(rgb: &[u8], w: i64, h: i64, quality: i64) -> bool {
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, quality as u8);
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    if encoder
        .encode(rgb, w as u16, h as u16, ColorType::Rgb)
        .is_err()
    {
        return false;
    }
    OUTPUT.set(Some(bytes));
    true
}
