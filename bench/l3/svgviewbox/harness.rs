#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@PORT@"]
mod port;

use std::io::{self, BufWriter, Read, Write};

#[derive(Clone, Copy)]
enum Input {
    View { width: f64, height: f64, side: f64 },
    Raster(f64),
}

enum Output {
    View { width: f64, height: f64 },
    Raster(f64),
}

fn hand_result(input: Input) -> Output {
    match input {
        Input::View { width, height, side } => {
            let size = hand::view_box(width, height, side);
            Output::View { width: size.width, height: size.height }
        }
        Input::Raster(value) => Output::Raster(hand::raster_side(value)),
    }
}

#[cfg(not(hand_only))]
fn port_result(input: Input) -> Output {
    match input {
        #[cfg(not(raster_only))]
        Input::View { width, height, side } => {
            let size = port::view_box(width, height, side);
            Output::View { width: size.width, height: size.height }
        }
        #[cfg(raster_only)]
        Input::View { .. } => panic!("isolated raster entry received a view input"),
        Input::Raster(value) => Output::Raster(port::raster_side(value)),
    }
}

fn read_inputs() -> io::Result<Vec<Input>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    assert_eq!(bytes.len() % 25, 0, "truncated input record");
    Ok(bytes.chunks_exact(25).map(|row| {
        let value = |index| f64::from_le_bytes(row[index..index + 8].try_into().unwrap());
        match row[0] {
            0 => Input::View { width: value(1), height: value(9), side: value(17) },
            1 => Input::Raster(value(1)),
            _ => panic!("invalid input tag"),
        }
    }).collect())
}

fn judge(inputs: Vec<Input>, evaluate: impl Fn(Input) -> Output) -> io::Result<()> {
    let mut output = BufWriter::new(io::stdout().lock());
    for input in inputs {
        let (first, second) = match evaluate(input) {
            Output::View { width, height } => (width, height),
            Output::Raster(value) => (value, 0.0),
        };
        output.write_all(&first.to_le_bytes())?;
        output.write_all(&second.to_le_bytes())?;
    }
    output.flush()
}

fn main() -> io::Result<()> {
    let lane = std::env::args().nth(1).expect("expected a lane");
    let inputs = read_inputs()?;
    match lane.as_str() {
        "hand" => judge(inputs, hand_result),
        #[cfg(not(hand_only))]
        "port" => judge(inputs, port_result),
        _ => panic!("unknown lane"),
    }
}
