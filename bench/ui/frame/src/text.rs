//! Text glue: parley shaping and wrapping, a layout cache keyed by the core's run keys, and glyph drawing into a
//! vello scene. The font database is built on a worker thread (off the first-frame path) and handed over whole.

use parley::{FontContext, FontFamily, Layout, LayoutContext, LineHeight, PositionedLayoutItem, StyleProperty};
use std::collections::HashMap;
use std::time::Instant;
use vello::kurbo::Affine;
use vello::peniko::{Color, Fill};
use vello::Scene;

pub struct Fonts {
    pub fcx: FontContext,
    pub lcx: LayoutContext<()>,
    pub load_ms: f64,
}

const SANS: &str = "system-ui, -apple-system, \"Segoe UI\", \"Apple SD Gothic Neo\", \"Malgun Gothic\", \"Noto Sans CJK KR\", \"Noto Sans KR\", sans-serif";
const MONO: &str = "ui-monospace, Menlo, Consolas, \"DejaVu Sans Mono\", \"Noto Sans Mono\", monospace";

/// Build the font database and shape one Korean + Latin + mono sample so system fallback is resolved before the
/// first text frame. Runs on a worker thread.
pub fn load_fonts() -> Fonts {
    let t = Instant::now();
    let mut fcx = FontContext::new();
    let mut lcx = LayoutContext::new();
    for (fam, sample) in [(SANS, "Lair 한글 입력 ok"), (MONO, "$ cargo 한글")] {
        let mut b = lcx.ranged_builder(&mut fcx, sample, 1.0, true);
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(fam.into())));
        b.push_default(StyleProperty::FontSize(15.0));
        let mut l: Layout<()> = b.build(sample);
        l.break_all_lines(None);
    }
    Fonts { fcx, lcx, load_ms: t.elapsed().as_secs_f64() * 1e3 }
}

struct Entry {
    layout: Layout<()>,
    used: u64,
}

#[derive(Default)]
pub struct TextCache {
    map: HashMap<(u64, u32, u32, bool), Entry>,
    frame: u64,
    pub misses: u64,
}

pub struct Measured {
    pub key: u64,
    pub w: f64,
    pub h: f64,
}

fn rgba(c: u32) -> Color {
    Color::from_rgba8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl TextCache {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
        if self.frame % 120 == 0 {
            let f = self.frame;
            self.map.retain(|_, e| f - e.used < 240);
        }
    }

    /// Shape (on a cache miss) and draw one text run. Returns the measured size on a miss so the glue can report
    /// it to the core as `Msg::TextMeasured`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        fonts: &mut Fonts,
        scene: &mut Scene,
        xf: Affine,
        key: u64,
        text: &str,
        x: f64,
        y: f64,
        max_w: f64,
        size: f32,
        color: u32,
        mono: bool,
    ) -> Option<Measured> {
        let ck = (key, (max_w as f32).to_bits(), size.to_bits(), mono);
        let frame = self.frame;
        let mut measured = None;
        let e = match self.map.get_mut(&ck) {
            Some(e) => e,
            None => {
                self.misses += 1;
                let mut b = fonts.lcx.ranged_builder(&mut fonts.fcx, text, 1.0, true);
                b.push_default(StyleProperty::FontFamily(FontFamily::Source((if mono { MONO } else { SANS }).into())));
                b.push_default(StyleProperty::FontSize(size));
                b.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.4)));
                let mut layout: Layout<()> = b.build(text);
                layout.break_all_lines(Some(max_w as f32));
                measured = Some(Measured { key, w: layout.width() as f64, h: layout.height() as f64 });
                self.map.entry(ck).or_insert(Entry { layout, used: frame })
            }
        };
        e.used = frame;
        let t = xf * Affine::translate((x, y));
        let brush = rgba(color);
        for line in e.layout.lines() {
            for item in line.items() {
                if let PositionedLayoutItem::GlyphRun(gr) = item {
                    let run = gr.run();
                    let coords: Vec<i16> = run.normalized_coords().iter().map(|c| c.to_bits()).collect();
                    scene
                        .draw_glyphs(run.font())
                        .font_size(run.font_size())
                        .transform(t)
                        .normalized_coords(&coords)
                        .brush(brush)
                        .draw(Fill::NonZero, gr.positioned_glyphs().map(|g| vello::Glyph { id: g.id, x: g.x, y: g.y }));
                }
            }
        }
        measured
    }
}
