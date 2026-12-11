#[path = "hand/themealphaband.rs"]
mod themealphaband;

use std::io::{self, BufRead, Write};
use themealphaband::{has_transparency, BandProvider, ReadRect};

struct Pixel {
    row: usize,
    column: usize,
    alpha: u8,
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
    bytes: Vec<u8>,
    requests: Vec<ReadRect>,
    sealed: bool,
    violation: Option<&'static str>,
}

impl Canvas {
    fn reject(&mut self, reason: &'static str) -> &[u8] {
        self.violation.get_or_insert(reason);
        &[]
    }
}

impl BandProvider for Canvas {
    fn get_image_data(&mut self, rect: ReadRect) -> &[u8] {
        self.requests.push(rect);
        if self.sealed {
            return self.reject("read after the first transparent band");
        }
        if rect.left != 0
            || rect.width != self.width
            || rect.rows == 0
            || rect.top >= self.height
            || rect.rows > self.height - rect.top
        {
            return self.reject("rectangle outside the fixture canvas");
        }
        let bottom = rect.top + rect.rows;
        self.bytes.resize(rect.rows * self.width * 4, 0);
        for pixel in self.bytes.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[7, 13, 23, 255]);
        }
        for pixel in &self.pixels {
            if (rect.top..bottom).contains(&pixel.row) {
                let index = (pixel.row - rect.top) * self.width + pixel.column;
                self.bytes[index * 4 + 3] = pixel.alpha;
                self.sealed |= pixel.alpha < 255;
            }
        }
        &self.bytes
    }
}

fn main() -> io::Result<()> {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split('\t');
        let label = fields.next().unwrap();
        let width = fields.next().unwrap().parse().unwrap();
        let height = fields.next().unwrap().parse().unwrap();
        let pixels = fields
            .next()
            .unwrap()
            .split(';')
            .filter(|pixel| !pixel.is_empty())
            .map(|pixel| {
                let mut coordinates = pixel.split(',');
                Pixel {
                    row: coordinates.next().unwrap().parse().unwrap(),
                    column: coordinates.next().unwrap().parse().unwrap(),
                    alpha: coordinates.next().unwrap().parse().unwrap(),
                }
            })
            .collect();
        let mut canvas = Canvas {
            width,
            height,
            pixels,
            bytes: Vec::new(),
            requests: Vec::new(),
            sealed: false,
            violation: None,
        };
        let transparent = has_transparency(&mut canvas, width, height);
        if let Some(violation) = canvas.violation {
            writeln!(output, "{label}\terror\t{violation}")?;
            continue;
        }
        write!(output, "{label}\t{transparent}\t")?;
        for (index, rect) in canvas.requests.iter().enumerate() {
            if index != 0 {
                write!(output, ";")?;
            }
            write!(
                output,
                "{},{},{},{}",
                rect.left, rect.top, rect.width, rect.rows
            )?;
        }
        writeln!(output)?;
    }
    output.flush()
}
