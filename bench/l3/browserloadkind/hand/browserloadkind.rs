//! Classify the original navigation error number with lossless result tags.

const DNS: u8 = 0;
const OFFLINE: u8 = 1;
const REFUSED: u8 = 2;
const CERT: u8 = 3;
const TIMEOUT: u8 = 4;
const GENERIC: u8 = 5;

pub fn load_error_kind(code: f64) -> u8 {
    if code == -105.0 || code == -137.0 {
        return DNS;
    }
    if code == -106.0 {
        return OFFLINE;
    }
    if code == -102.0 || code == -101.0 || code == -100.0 || code == -104.0 || code == -109.0 {
        return REFUSED;
    }
    if code <= -200.0 && code >= -299.0 {
        return CERT;
    }
    if code == -118.0 || code == -7.0 {
        return TIMEOUT;
    }
    GENERIC
}
