#[derive(Debug)]
pub struct Tick {
    pub value: f64,
    pub y: f64,
}

const HEIGHT: f64 = 260.0;
const TOP: f64 = 14.0;
const BOTTOM: f64 = 40.0;

pub fn reply_ticks(lo: f64, hi: f64, step: f64, ticks: usize) -> Vec<Tick> {
    let plot_height = HEIGHT - TOP - BOTTOM;
    let count = ticks + 1;
    let mut output = Vec::with_capacity(count);
    for i in 0..count {
        let value = lo + i as f64 * step;
        let y = TOP + plot_height - ((value - lo) / (hi - lo)) * plot_height;
        output.push(Tick { value, y });
    }
    output
}
