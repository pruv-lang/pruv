use pruv_fs::new_cancel;
use pruv_ocr::*;
use std::time::Duration;

const PAGE: &[u8] = include_bytes!("../parity/page.png");
const DENSE: &[u8] = include_bytes!("../parity/dense.png");
// The same page in every other container tesseract.js-core 7.0.0 decodes.
// BMP is decoded in ocr.pruv and reaches the engine as pixels.
const FORMATS: [(&str, &[u8]); 3] = [
    ("gif", include_bytes!("../parity/page.gif")),
    ("tif", include_bytes!("../parity/page.tif")),
    ("webp", include_bytes!("../parity/page.webp")),
];

#[test]
fn invalid_path() {
    let mut err = 0;
    let _ = open("bad\0path", "eng", &mut err);
    assert_ne!(err, 0);
}

#[test]
fn recognize_cancel_and_reuse() {
    let Ok(data) = std::env::var("PRUV_OCR_DATA") else {
        return;
    };
    let mut err = 0;
    let mut e = open(&data, "kor+eng", &mut err);
    assert_eq!(err, 0);
    set_psm(&mut e, 6);
    assert_eq!(set_pixels(&mut e, &[0; 8], 1, 2, 2, 3, 7), 8);
    assert_eq!(set_pixels(&mut e, &[255; 14], 1, 2, 2, 3, 7), 0);
    clear(&mut e);
    assert_eq!(set_encoded(&mut e, &[0; 20], 1), 7);
    let mut late = false;
    // Stopped runs return Tesseract's negative result; late tells the deadline from the flag.
    for (after, limit, expect) in [(0, 0, false), (2, 0, false), (24, 0, false), (200, 0, false), (-1, 1, true)] {
        assert_eq!(set_encoded(&mut e, DENSE, 1), 0);
        assert!(recognize(&mut e, &new_cancel(after), limit, &mut late) < 0, "{after} {limit}");
        assert_eq!(late, expect, "{after} {limit}");
        clear(&mut e);
    }
    // Interrupt component extraction before automatic layout has a block.
    set_psm(&mut e, 3);
    assert_eq!(set_encoded(&mut e, DENSE, 1), 0);
    assert!(recognize(&mut e, &new_cancel(200), 0, &mut late) < 0);
    clear(&mut e);
    set_psm(&mut e, 6);
    let flag = new_cancel(-1);
    assert_eq!(set_encoded(&mut e, DENSE, 1), 0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(10));
            flag.cancel();
        });
        assert!(recognize(&mut e, &flag, 0, &mut late) < 0);
    });
    clear(&mut e);
    let mut page = String::new();
    for _ in 0..2 {
        assert_eq!(set_encoded(&mut e, PAGE, 1), 0);
        assert_eq!(recognize(&mut e, &new_cancel(-1), 0, &mut late), 0);
        let body = text(&mut e, &mut err);
        assert_eq!(err, 0);
        assert!(body.contains("12345"), "{body:?}");
        assert!(mean_conf(&mut e) > 0);
        clear(&mut e);
        page = body;
    }
    for (name, bytes) in FORMATS {
        let (mut w, mut h) = (0, 0);
        assert!(header::dimensions(bytes, &mut w, &mut h), "{name}");
        assert_eq!((w, h), (1050, 160), "{name}");
        assert_eq!(set_encoded(&mut e, bytes, 1), 0, "{name}");
        assert_eq!(recognize(&mut e, &new_cancel(-1), 0, &mut late), 0, "{name}");
        let body = text(&mut e, &mut err);
        assert_eq!(err, 0, "{name}");
        assert!(body.contains("12345"), "{name}: {body:?}");
        if name != "webp" {
            // Lossless containers carry the PNG pixels exactly.
            assert_eq!(body, page, "{name}");
        }
        clear(&mut e);
    }
}
