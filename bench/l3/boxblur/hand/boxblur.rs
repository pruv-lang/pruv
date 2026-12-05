fn lower_width(ideal: f64) -> i64 {
    let floor = ideal.floor() as i64;
    if floor % 2 == 0 { floor - 1 } else { floor }
}

fn split_index(sigma: f64, count: i64, lower: i64) -> f64 {
    let lower = lower as f64;
    let count = count as f64;
    let quotient = (12.0 * sigma * sigma - count * lower * lower
        - 4.0 * count * lower - 3.0 * count) / (-4.0 * lower - 4.0);
    let floor = quotient.floor();
    let rounded = if quotient - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 { rounded.copysign(quotient) } else { rounded }
}

pub fn box_radii(ideal: f64, sigma: f64, count: i64, out: &mut [i64]) {
    let lower = lower_width(ideal);
    let upper = lower + 2;
    let split = split_index(sigma, count, lower);
    for (index, slot) in out.iter_mut().enumerate().take(count as usize) {
        *slot = (if (index as f64) < split { lower } else { upper } - 1) / 2;
    }
}

pub fn clamp_index(value: i64, last: i64) -> i64 {
    if value < 0 {
        return 0;
    }
    if value > last {
        return last;
    }
    value
}

pub fn round_channel(sum: i64, span: i64) -> u8 {
    ((2 * sum + span) / (2 * span)) as u8
}

pub fn box_horizontal(src: &[u8], dst: &mut [u8], width: i64, height: i64, radius: i64) {
    let span = 2 * radius + 1;
    let last = width - 1;
    let width = width as usize;
    for y in 0..height as usize {
        let row = y * width * 4;
        for channel in 0..4 {
            let mut sum = 0;
            for k in -radius..=radius {
                let col = clamp_index(k, last) as usize;
                sum += i64::from(src[row + col * 4 + channel]);
            }
            for x in 0..width {
                dst[row + x * 4 + channel] = round_channel(sum, span);
                let add = clamp_index(x as i64 + radius + 1, last) as usize;
                let sub = clamp_index(x as i64 - radius, last) as usize;
                sum += i64::from(src[row + add * 4 + channel])
                    - i64::from(src[row + sub * 4 + channel]);
            }
        }
    }
}

pub fn box_vertical(src: &[u8], dst: &mut [u8], sums: &mut [i64], width: i64, height: i64, radius: i64) {
    let span = 2 * radius + 1;
    let last = height - 1;
    let stride = width as usize * 4;
    for sum in sums.iter_mut() {
        *sum = 0;
    }
    for k in -radius..=radius {
        let row = clamp_index(k, last) as usize * stride;
        for at in 0..stride {
            sums[at] += i64::from(src[row + at]);
        }
    }
    for y in 0..height as usize {
        let out = y * stride;
        let add = clamp_index(y as i64 + radius + 1, last) as usize * stride;
        let sub = clamp_index(y as i64 - radius, last) as usize * stride;
        for at in 0..stride {
            dst[out + at] = round_channel(sums[at], span);
            sums[at] += i64::from(src[add + at]) - i64::from(src[sub + at]);
        }
    }
}

pub fn blur_bitmap(out: &mut [u8], spare: &mut [u8], sums: &mut [i64], width: i64, height: i64, radii: &[i64]) {
    for &radius in radii {
        if radius >= 1 {
            box_horizontal(out, spare, width, height, radius);
            box_vertical(spare, out, sums, width, height, radius);
        }
    }
}
