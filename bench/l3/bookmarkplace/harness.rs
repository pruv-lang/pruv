#![allow(dead_code, unused_parens)]

#[cfg(hand)]
#[path = "hand/bookmarkplace.rs"]
mod placement;
#[cfg(not(hand))]
#[path = "solution.rs"]
mod placement;

use placement::{Coordinates, Layout, PanelSize, PlacementMode, Rect, Viewport};
use std::io::{self, BufRead, Write};
use std::str::SplitAsciiWhitespace;

#[derive(Clone, Copy)]
enum Property {
    Position,
    Top,
    Left,
    Right,
    Width,
}

impl Property {
    fn name(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Top => "top",
            Self::Left => "left",
            Self::Right => "right",
            Self::Width => "width",
        }
    }
}

const RESET_ORDER: [Property; 5] = [
    Property::Position, Property::Top, Property::Left, Property::Right, Property::Width,
];

enum Measurements {
    Fixed { width: i64, height: i64 },
    FollowWidth { width_delta: i64, height_delta: i64 },
}

struct Anchor {
    rect: Rect,
    view: Option<Viewport>,
    sizes: Measurements,
}

struct Element {
    style: [String; 5],
    trace: Vec<String>,
}

fn px(value: f64) -> String {
    assert!(value.is_finite() && value.fract() == 0.0 && value.abs() < 1e21);
    if value == 0.0 {
        return String::from("0px");
    }
    format!("{value:.0}px")
}

fn number(text: &str) -> i64 {
    text.strip_suffix("px").unwrap().parse().unwrap()
}

impl Element {
    fn new() -> Self {
        Self {
            style: ["absolute", "90px", "22px", "2px", "77px"].map(String::from),
            trace: Vec::new(),
        }
    }

    fn read(&mut self, name: &str) {
        self.trace.push(format!("get:{name}"));
    }

    fn write(&mut self, property: Property, value: &str) {
        self.trace.push(format!("set:{}={value}", property.name()));
        if !matches!(property, Property::Width) || value.is_empty() || number(value) >= 0 {
            self.style[property as usize] = value.into();
        }
    }

    fn offset_width(&mut self, sizes: &Measurements) -> i64 {
        let size = match sizes {
            Measurements::Fixed { width, .. } => *width,
            Measurements::FollowWidth { width_delta, .. } => {
                (number(&self.style[Property::Width as usize]) + width_delta).max(0)
            }
        };
        self.read(&format!("offsetWidth={size}"));
        size
    }

    fn offset_height(&mut self, sizes: &Measurements) -> i64 {
        let size = match sizes {
            Measurements::Fixed { height, .. } => *height,
            Measurements::FollowWidth { height_delta, .. } => {
                (number(&self.style[Property::Width as usize]) + height_delta).max(0)
            }
        };
        self.read(&format!("offsetHeight={size}"));
        size
    }
}

fn prepare(rect: Rect, view: Option<Viewport>) -> Layout {
    #[cfg(not(abi_adapter))]
    {
        placement::prepare(rect, view)
    }
    #[cfg(abi_adapter)]
    {
        match view {
            Some(view) => placement::judge_prepare(rect, true, view),
            None => placement::judge_prepare(rect, false, Viewport { width: 0.0, height: 0.0 }),
        }
    }
}

fn evaluate(anchor: Option<Anchor>) -> Vec<String> {
    let mut el = Element::new();
    match placement::begin(anchor.is_some()) {
        PlacementMode::Reset => {
            for property in RESET_ORDER {
                el.write(property, "");
            }
        }
        PlacementMode::Measure => {
            let Anchor { rect, view, sizes } = anchor.expect("Reset touched geometry");
            el.read("rect");
            el.read("ownerDocument");
            el.read("defaultView");
            if view.is_some() {
                el.read("innerWidth");
                el.read("innerHeight");
            }
            let Layout { viewport, requested_width } = prepare(Rect { ..rect }, view);
            el.write(Property::Position, "fixed");
            el.write(Property::Right, "auto");
            el.write(Property::Width, &px(requested_width));
            let width = el.offset_width(&sizes);
            let height = el.offset_height(&sizes);
            let Coordinates { top, left } = placement::coordinates(rect, viewport, PanelSize { width, height });
            el.write(Property::Top, &px(top));
            el.write(Property::Left, &px(left));
            el.trace.push(format!("width-bits:{:016x}", requested_width.to_bits()));
        }
    }
    el.trace.push(format!("style:{}", el.style.join(",")));
    el.trace
}

fn next<T: std::str::FromStr>(fields: &mut SplitAsciiWhitespace<'_>) -> T
where
    T::Err: std::fmt::Debug,
{
    fields.next().unwrap().parse().unwrap()
}

fn parse(line: &str) -> Option<Anchor> {
    let mut fields = line.split_ascii_whitespace();
    match fields.next().unwrap() {
        "reset" => {
            assert!(fields.next().is_none());
            return None;
        }
        "anchor" => {}
        op => panic!("unexpected fixture {op}"),
    }
    let rect = Rect { left: next(&mut fields), right: next(&mut fields),
        top: next(&mut fields), bottom: next(&mut fields) };
    let view = match fields.next().unwrap() {
        "view" => Some(Viewport { width: next(&mut fields), height: next(&mut fields) }),
        "fallback" => None,
        op => panic!("unexpected viewport {op}"),
    };
    let sizes = match fields.next().unwrap() {
        "fixed" => Measurements::Fixed { width: next(&mut fields), height: next(&mut fields) },
        "follow" => Measurements::FollowWidth { width_delta: next(&mut fields), height_delta: next(&mut fields) },
        op => panic!("unexpected measurement {op}"),
    };
    assert!(fields.next().is_none());
    Some(Anchor { rect, view, sizes })
}

fn main() {
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        writeln!(output, "{}", evaluate(parse(&line.unwrap())).join("|")).unwrap();
    }
}
