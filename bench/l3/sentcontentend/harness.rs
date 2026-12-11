use std::io::{self, BufRead};

#[cfg(generated)]
mod core {
    include!(env!("PRUV_BINDING"));
}
#[cfg(not(generated))]
mod core {
    include!("hand/sentcontentend.rs");
}

enum Input {
    Fallback {
        scroll_height: f64,
        sent_room: f64,
    },
    Measured {
        scroll_top: f64,
        element_top: f64,
        scroller_top: f64,
        padding: f64,
        heights: Vec<f64>,
    },
}

impl Input {
    fn end(&self) -> f64 {
        match self {
            Self::Fallback { scroll_height, sent_room } =>
                core::fallback_end(*scroll_height, *sent_room),
            Self::Measured { scroll_top, element_top, scroller_top, padding, heights } =>
                core::measured_end(*scroll_top, *element_top, *scroller_top, heights, *padding),
        }
    }
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let kind = fields.next().unwrap();
        let mut number = || fields.next().unwrap().parse::<f64>().unwrap();
        let input = match kind {
            "fallback" => Input::Fallback {
                scroll_height: number(),
                sent_room: number(),
            },
            "measured" => {
                let (scroll_top, element_top, scroller_top, padding) =
                    (number(), number(), number(), number());
                let length: usize = fields.next().unwrap().parse().unwrap();
                let heights = (0..length)
                    .map(|_| fields.next().unwrap().parse().unwrap())
                    .collect();
                Input::Measured { scroll_top, element_top, scroller_top, padding, heights }
            }
            _ => panic!("Unknown path {kind}"),
        };
        assert!(fields.next().is_none());
        println!("{:016x}", input.end().to_bits());
    }
}
