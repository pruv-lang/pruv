// Callers may build this crate as edition 2024, which rejects a bare `extern` block.
#![deny(missing_unsafe_on_extern)]

pub mod header;
use pruv_fs::Cancel;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr::{self, NonNull};

const OK: i64 = 0;
const ERR_INIT: i64 = 1;
const ERR_OTHER: i64 = 2;
const ERR_DECODE: i64 = 7;
const ERR_ARG: i64 = 8;
const ERR_UTF8: i64 = 9;

mod ffi {
    use super::{c_char, c_int, c_void};

    #[repr(C)]
    pub struct TessBaseAPI {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct TessMonitor {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct Pix {
        _private: [u8; 0],
    }

    pub type CancelFunc = unsafe extern "C" fn(*mut c_void, c_int) -> bool;

    unsafe extern "C" {
        pub fn TessVersion() -> *const c_char;
        pub fn TessBaseAPICreate() -> *mut TessBaseAPI;
        pub fn TessBaseAPIDelete(api: *mut TessBaseAPI);
        pub fn TessBaseAPIInit2(
            api: *mut TessBaseAPI,
            datapath: *const c_char,
            language: *const c_char,
            mode: c_int,
        ) -> c_int;
        pub fn TessBaseAPISetPageSegMode(api: *mut TessBaseAPI, mode: c_int);
        pub fn TessBaseAPISetVariable(
            api: *mut TessBaseAPI,
            name: *const c_char,
            value: *const c_char,
        ) -> c_int;
        pub fn TessBaseAPISetImage(
            api: *mut TessBaseAPI,
            data: *const u8,
            width: c_int,
            height: c_int,
            bytes_per_pixel: c_int,
            bytes_per_line: c_int,
        );
        pub fn PruvSetImage(api: *mut TessBaseAPI, pix: *mut Pix, exif: c_int);
        pub fn TessBaseAPISetSourceResolution(api: *mut TessBaseAPI, dpi: c_int);
        pub fn TessBaseAPIRecognize(api: *mut TessBaseAPI, monitor: *mut TessMonitor) -> c_int;
        pub fn TessBaseAPIGetUTF8Text(api: *mut TessBaseAPI) -> *mut c_char;
        pub fn TessBaseAPIMeanTextConf(api: *mut TessBaseAPI) -> c_int;
        pub fn TessBaseAPIClear(api: *mut TessBaseAPI);
        pub fn TessDeleteText(text: *const c_char);
        pub fn TessMonitorCreate() -> *mut TessMonitor;
        pub fn TessMonitorDelete(monitor: *mut TessMonitor);
        pub fn TessMonitorSetCancelFunc(monitor: *mut TessMonitor, cancel: Option<CancelFunc>);
        pub fn TessMonitorSetCancelThis(monitor: *mut TessMonitor, context: *mut c_void);
        pub fn TessMonitorSetDeadlineMSecs(monitor: *mut TessMonitor, milliseconds: c_int);
        pub fn PruvMonitorLate(monitor: *const TessMonitor) -> bool;
    }

    unsafe extern "C" {
        pub fn pixReadMem(data: *const u8, size: usize) -> *mut Pix;
        pub fn pixDestroy(pix: *mut *mut Pix);
        pub fn getLeptonicaVersion() -> *mut c_char;
        pub fn lept_free(memory: *mut c_void);
    }
}

const OEM_LSTM_ONLY: c_int = 1;

pub type Engine = Option<EngineHandle>;

pub struct EngineHandle {
    api: NonNull<ffi::TessBaseAPI>,
}

// SAFETY: the API instance has one owner. All access needs an exclusive
// borrow and no monitor or input reference survives a call.
unsafe impl Send for EngineHandle {}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        unsafe {
            ffi::TessBaseAPIDelete(self.api.as_ptr());
        }
    }
}

struct OwnedPix(NonNull<ffi::Pix>);

impl OwnedPix {
    fn new(raw: *mut ffi::Pix) -> Option<Self> {
        NonNull::new(raw).map(Self)
    }

    fn as_ptr(&self) -> *mut ffi::Pix {
        self.0.as_ptr()
    }
}

impl Drop for OwnedPix {
    fn drop(&mut self) {
        let mut raw = self.as_ptr();
        unsafe {
            ffi::pixDestroy(&mut raw);
        }
    }
}

struct OwnedText(NonNull<c_char>);

impl Drop for OwnedText {
    fn drop(&mut self) {
        unsafe {
            ffi::TessDeleteText(self.0.as_ptr());
        }
    }
}

struct LeptonicaText(NonNull<c_char>);

impl Drop for LeptonicaText {
    fn drop(&mut self) {
        unsafe {
            ffi::lept_free(self.0.as_ptr().cast());
        }
    }
}

struct Monitor(NonNull<ffi::TessMonitor>);

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe {
            ffi::TessMonitorDelete(self.0.as_ptr());
        }
    }
}

unsafe extern "C" fn cancel_callback(opaque: *mut c_void, _words: c_int) -> bool {
    // The flag outlives recognition and the monitor. Rust unwinding must never cross the C ABI.
    let flag = unsafe { &*opaque.cast::<Cancel>() };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| pruv_fs::cancelled(flag)))
        .unwrap_or(true)
}

pub fn open(path: &str, langs: &str, err: &mut i64) -> Engine {
    *err = OK;

    let (path, langs) = match (CString::new(path), CString::new(langs)) {
        (Ok(path), Ok(langs)) => (path, langs),
        _ => {
            *err = ERR_ARG;
            return None;
        }
    };

    let Some(api) = NonNull::new(unsafe { ffi::TessBaseAPICreate() }) else {
        *err = ERR_OTHER;
        return None;
    };

    let handle = EngineHandle { api };

    let result = unsafe {
        ffi::TessBaseAPIInit2(api.as_ptr(), path.as_ptr(), langs.as_ptr(), OEM_LSTM_ONLY)
    };

    if result != 0 {
        *err = ERR_INIT;
        return None;
    }

    Some(handle)
}

pub fn set_psm(engine: &mut Engine, psm: i64) {
    if let (Some(handle), Ok(psm)) = (engine.as_mut(), c_int::try_from(psm)) {
        unsafe {
            ffi::TessBaseAPISetPageSegMode(handle.api.as_ptr(), psm);
        }
    }
}

pub fn set_variable(engine: &mut Engine, key: &str, value: &str) -> bool {
    let Some(handle) = engine.as_mut() else {
        return false;
    };

    let (Ok(key), Ok(value)) = (CString::new(key), CString::new(value)) else {
        return false;
    };

    unsafe { ffi::TessBaseAPISetVariable(handle.api.as_ptr(), key.as_ptr(), value.as_ptr()) != 0 }
}

pub fn set_pixels(
    engine: &mut Engine,
    bytes: &[u8],
    offset: i64,
    width: i64,
    height: i64,
    bpp: i64,
    stride: i64,
) -> i64 {
    let Some(handle) = engine.as_mut() else {
        return ERR_OTHER;
    };

    // Validate the raw pointer extent independently of the checked caller.
    if !(1..=32767).contains(&width)
        || !(1..=32767).contains(&height)
        || !matches!(bpp, 1 | 3 | 4)
        || stride < width * bpp
        || stride > i32::MAX as i64
        || offset < 0
    {
        return ERR_ARG;
    }
    let required = (height - 1) * stride + width * bpp;
    if required > bytes.len() as i64 - offset {
        return ERR_ARG;
    }
    let data = &bytes[offset as usize..];
    let (width, height, stride) = (width as i32, height as i32, stride as i32);
    // SetImage copies the image into Tesseract-owned storage.
    unsafe {
        ffi::TessBaseAPISetImage(
            handle.api.as_ptr(),
            data.as_ptr(),
            width,
            height,
            bpp as c_int,
            stride,
        );
    }
    OK
}

pub fn set_encoded(engine: &mut Engine, bytes: &[u8], orientation: i64) -> i64 {
    let Some(handle) = engine.as_mut() else {
        return ERR_OTHER;
    };

    let Ok(orientation) = c_int::try_from(orientation) else {
        return ERR_ARG;
    };

    let Some(decoded) = OwnedPix::new(unsafe { ffi::pixReadMem(bytes.as_ptr(), bytes.len()) })
    else {
        return ERR_DECODE;
    };

    // The pinned fork copies the Pix and applies EXIF in its own SetImage.
    unsafe {
        ffi::PruvSetImage(handle.api.as_ptr(), decoded.as_ptr(), orientation);
    }
    OK
}

pub fn set_dpi(engine: &mut Engine, dpi: i64) {
    if let (Some(handle), Ok(dpi)) = (engine.as_mut(), c_int::try_from(dpi)) {
        unsafe {
            ffi::TessBaseAPISetSourceResolution(handle.api.as_ptr(), dpi);
        }
    }
}

/// Tesseract's Recognize result (0 on success) under a monitor that relays `flag` and, when `ms`
/// is positive, carries Tesseract's own deadline; `late` reports whether that deadline passed.
pub fn recognize(engine: &mut Engine, flag: &Cancel, ms: i64, late: &mut bool) -> i64 {
    *late = false;
    let Some(handle) = engine.as_mut() else {
        return ERR_OTHER;
    };
    let Ok(ms) = c_int::try_from(ms) else {
        return ERR_ARG;
    };
    let Some(raw_monitor) = NonNull::new(unsafe { ffi::TessMonitorCreate() }) else {
        return ERR_OTHER;
    };
    let monitor = Monitor(raw_monitor);
    let opaque = ptr::from_ref(flag).cast_mut().cast::<c_void>();
    let result = unsafe {
        ffi::TessMonitorSetCancelThis(monitor.0.as_ptr(), opaque);
        ffi::TessMonitorSetCancelFunc(monitor.0.as_ptr(), Some(cancel_callback));
        ffi::TessMonitorSetDeadlineMSecs(monitor.0.as_ptr(), ms);
        ffi::TessBaseAPIRecognize(handle.api.as_ptr(), monitor.0.as_ptr())
    };
    *late = unsafe { ffi::PruvMonitorLate(monitor.0.as_ptr()) };
    i64::from(result)
}

pub fn text(engine: &mut Engine, err: &mut i64) -> String {
    *err = OK;

    let Some(handle) = engine.as_mut() else {
        *err = ERR_OTHER;
        return String::new();
    };

    let Some(raw) = NonNull::new(unsafe { ffi::TessBaseAPIGetUTF8Text(handle.api.as_ptr()) })
    else {
        *err = ERR_OTHER;
        return String::new();
    };

    let owned = OwnedText(raw);
    let native = unsafe { CStr::from_ptr(owned.0.as_ptr()) };

    match native.to_str() {
        Ok(value) => value.to_owned(),
        Err(_) => {
            *err = ERR_UTF8;
            String::new()
        }
    }
}

pub fn mean_conf(engine: &mut Engine) -> i64 {
    let Some(handle) = engine.as_mut() else {
        return 0;
    };

    unsafe { i64::from(ffi::TessBaseAPIMeanTextConf(handle.api.as_ptr())) }
}

pub fn clear(engine: &mut Engine) {
    if let Some(handle) = engine.as_mut() {
        unsafe {
            ffi::TessBaseAPIClear(handle.api.as_ptr());
        }
    }
}

pub fn versions() -> String {
    let tess = unsafe { ffi::TessVersion() };
    let tess = if tess.is_null() {
        String::from("unknown")
    } else {
        unsafe { CStr::from_ptr(tess) }
            .to_string_lossy()
            .into_owned()
    };

    let lept = match NonNull::new(unsafe { ffi::getLeptonicaVersion() }) {
        Some(raw) => {
            let owned = LeptonicaText(raw);
            unsafe { CStr::from_ptr(owned.0.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        }
        None => String::from("unknown"),
    };

    format!("Tesseract {tess}; {lept}")
}

#[test]
fn rgba_composites_on_white() {
    unsafe extern "C" {
        fn TessBaseAPIGetInputImage(api: *mut ffi::TessBaseAPI) -> *mut ffi::Pix;
        fn pixGetPixel(pix: *mut ffi::Pix, x: i32, y: i32, value: *mut u32) -> i32;
    }
    let Ok(data) = std::env::var("PRUV_OCR_DATA") else {
        return;
    };
    let mut engine = open(&data, "eng", &mut 0);
    let pixels = [0, 0, 0, 0, 0, 0, 0, 255];
    assert_eq!(set_pixels(&mut engine, &pixels, 0, 2, 1, 4, 9), OK);
    unsafe {
        let image = TessBaseAPIGetInputImage(engine.as_ref().unwrap().api.as_ptr());
        for (x, expected) in [(0, 0xffffff), (1, 0)] {
            let mut value = 0;
            assert_eq!(pixGetPixel(image, x, 0, &mut value), 0);
            assert_eq!(value >> 8, expected);
        }
    }
}
