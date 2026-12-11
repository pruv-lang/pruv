const ALPHA_BAND_ROWS: usize = 256;

#[derive(Clone, Copy)]
pub struct ReadRect {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub rows: usize,
}

pub trait BandProvider {
    /// Read a rectangle as packed, row-major RGBA bytes. The band is valid until the next read.
    fn get_image_data(&mut self, rect: ReadRect) -> &[u8];
}

pub fn has_transparency(provider: &mut impl BandProvider, width: usize, height: usize) -> bool {
    let mut top = 0;
    while top < height {
        let rows = ALPHA_BAND_ROWS.min(height - top);
        let data = provider.get_image_data(ReadRect {
            left: 0,
            top,
            width,
            rows,
        });
        let mut at = 3;
        while at < data.len() {
            if data[at] != 255 {
                return true;
            }
            at += 4;
        }
        top += ALPHA_BAND_ROWS;
    }
    false
}
