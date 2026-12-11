const SIDE: usize = 300;

pub fn cover_column(heights: &[u16], cover: &mut [u8]) {
    cover.fill(0);
    for &height in heights {
        let height = usize::from(height);
        let top = (SIDE - height) / 2;
        for row in top..top + height {
            cover[row] += 1;
        }
    }
}
