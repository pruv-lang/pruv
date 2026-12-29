//! A Brotli decoder as a byte-in, byte-out handle over `brotli-decompressor`.
//! The Pruv names and contracts are in `pkgs/brotli/brotli.pruv`; the decoder
//! behind them is borrowed and can be replaced without changing them. The size
//! budget is the caller's: this side only fills the room it is given.
#![forbid(unsafe_code)]

use alloc_stdlib::StandardAlloc;
use brotli_decompressor::{BrotliDecompressStream, BrotliResult, BrotliState};

const NEED_INPUT: i64 = 0;
const OUTPUT_FULL: i64 = 1;
const DONE: i64 = 2;
const BAD_DATA: i64 = 3;

pub struct Brotli {
    state: Box<BrotliState<StandardAlloc, StandardAlloc, StandardAlloc>>,
}

/// A decoder for one stream. The large-window extension is off, so a stream
/// cannot make it hold more than a 16 MiB window.
pub fn brotli_new() -> Brotli {
    let alloc = StandardAlloc::default();
    Brotli {
        state: Box::new(BrotliState::new_strict(alloc, alloc, alloc)),
    }
}

/// Decodes from `input` into `out`. `used` and `made` are how far this call got.
/// 0: all input taken, more is needed. 1: `out` is full. 2: the stream ended.
/// 3: the data is not Brotli.
pub fn brotli_step(
    d: &mut Brotli,
    input: &[u8],
    used: &mut i64,
    out: &mut [u8],
    made: &mut i64,
) -> i64 {
    let mut avail_in = input.len();
    let mut in_at = 0;
    let mut avail_out = out.len();
    let mut out_at = 0;
    let mut total = 0;
    let result = BrotliDecompressStream(
        &mut avail_in,
        &mut in_at,
        input,
        &mut avail_out,
        &mut out_at,
        out,
        &mut total,
        &mut d.state,
    );
    *used = in_at as i64;
    *made = out_at as i64;
    match result {
        BrotliResult::NeedsMoreInput => NEED_INPUT,
        BrotliResult::NeedsMoreOutput => OUTPUT_FULL,
        BrotliResult::ResultSuccess => DONE,
        BrotliResult::ResultFailure => BAD_DATA,
    }
}
