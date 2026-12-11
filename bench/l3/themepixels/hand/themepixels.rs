#[inline(never)]
pub fn channel_range(data: &[u8]) -> (u8, u8) {
    let mut low = 255;
    let mut high = 0;
    let mut at = 0;
    while at < data.len() {
        for channel in 0..3 {
            let value = data[at + channel];
            if value < low {
                low = value;
            }
            if value > high {
                high = value;
            }
        }
        at += 4;
    }
    (low, high)
}

#[inline(never)]
pub fn has_transparency(data: &[u8]) -> bool {
    let mut at = 3;
    while at < data.len() {
        if data[at] != 255 {
            return true;
        }
        at += 4;
    }
    false
}

#[inline(never)]
pub fn premultiply(data: &mut [u8], undo: bool) {
    let mut at = 0;
    while at < data.len() {
        let alpha = data[at + 3];
        if !(alpha == 255 || alpha == 0 && !undo) {
            for channel in 0..3 {
                let value = u16::from(data[at + channel]);
                let alpha_wide = u16::from(alpha);
                if undo {
                    if alpha_wide == 0 {
                        data[at + channel] = 0;
                    } else {
                        let rounded = (value * 255 + alpha_wide / 2) / alpha_wide;
                        let next = if rounded > 255 { 255 } else { rounded };
                        data[at + channel] = next as u8;
                    }
                } else {
                    let next = (value * alpha_wide + 127) / 255;
                    data[at + channel] = next as u8;
                }
            }
        }
        at += 4;
    }
}
