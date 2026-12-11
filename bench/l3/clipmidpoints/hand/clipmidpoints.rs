pub fn clip_midpoints(from: f64, to: f64, count: Option<f64>) -> Vec<i64> {
    let wanted = match count {
        Some(count) => count.floor(),
        None => 4.0,
    };
    let frames = wanted.clamp(1.0, 8.0) as i64;
    let step = (to - from) / frames as f64;
    let mut times = Vec::with_capacity(frames as usize);
    let mut previous = None;
    let mut index = 0;
    while index < frames {
        let midpoint = from + step * (index as f64 + 0.5);
        let lower = midpoint.floor();
        // Compare the fraction directly. Adding 0.5 can round the value up before floor.
        let rounded = if midpoint - lower >= 0.5 { lower + 1.0 } else { lower };
        let time = rounded as i64;
        if previous != Some(time) {
            times.push(time);
            previous = Some(time);
        }
        index += 1;
    }
    times
}
