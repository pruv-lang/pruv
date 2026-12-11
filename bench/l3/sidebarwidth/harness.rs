#[cfg(not(port_lane))]
#[path = "hand/sidebarwidth.rs"]
mod hand;

#[cfg(port_lane)]
#[path = "port.rs"]
mod port;

use std::io::{self, BufRead, BufWriter, Write};

fn main() -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split_ascii_whitespace();
        let viewport: f64 = fields.next().unwrap().parse().unwrap();
        let width: f64 = fields.next().unwrap().parse().unwrap();
        let docked = fields.next().unwrap() == "1";
        let panel = fields.next().unwrap() == "1";
        #[cfg(not(port_lane))]
        use hand as lane;
        #[cfg(port_lane)]
        use port as lane;
        let max = lane::sidebar_max_width(viewport, docked, panel);
        let clamp = lane::clamp_sidebar_width(width, viewport, docked, panel);
        // Compare all IEEE bits, including signed zeros.
        writeln!(output, "{:016x} {:016x}", max.to_bits(), clamp.to_bits())?;
    }
    output.flush()
}
