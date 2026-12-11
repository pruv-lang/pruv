#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub width: f64,
    pub height: f64,
}

const OVERLAYS: &str = concat!(
    "dialog[open], [role=\"dialog\"], [role=\"menu\"], .lair-ctx-host[data-open], [role=\"listbox\"], .browser-suggest, ",
    ".modal-overlay, .rename-modal-overlay, .session-clear-modal-overlay, .folder-picker-overlay, .quick-open-overlay, ",
    ".skills-popover:not(.hidden), .lair-new-menu, .changes-editor-menu, .lair-remote-popover, .lair-remote-block, ",
    ".toast.show, .lightbox, .pane-swap-ghost, .pane-snap-guide, .drop-overlay.active, .lair-width-drag-veil, .boot-veil, ",
    ".lair-guide-layer",
);

mod fixture {
    use super::{Rect, OVERLAYS};
    use std::cell::RefCell;

    pub struct Document {
        elements: Vec<Element>,
        trace: RefCell<Vec<String>>,
    }

    pub struct Element {
        rect: Rect,
        style: Style,
        detached: bool,
        position: usize,
    }

    pub struct Style {
        pub display: &'static str,
        pub visibility: &'static str,
        pub opacity: String,
    }

    impl Document {
        pub fn new(rows: impl IntoIterator<Item = (Rect, Style, bool)>) -> Self {
            let elements = rows.into_iter().enumerate().map(|(position, (rect, style, detached))| {
                Element { rect, style, detached, position }
            }).collect();
            Self { elements, trace: RefCell::default() }
        }

        pub fn query_selector_all(&self, selector: &str) -> impl Iterator<Item = &Element> {
            self.trace.borrow_mut().push(format!("query:{selector}"));
            assert_eq!(selector, OVERLAYS);
            self.elements.iter()
        }

        pub fn bounding_rect(&self, element: &Element) -> Rect {
            self.trace.borrow_mut().push(format!("rect:{}", element.position));
            element.rect
        }

        pub fn computed_style<'a>(&'a self, element: &'a Element) -> StyleView<'a> {
            self.observe("owner-document", element);
            self.observe("default-view", element);
            let window = if element.detached { "fallback" } else { "owner" };
            self.observe(window, element);
            StyleView { document: self, element }
        }

        fn observe(&self, action: &str, element: &Element) {
            self.trace.borrow_mut().push(format!("{action}:{}", element.position));
        }

        pub fn take_trace(self) -> Vec<String> {
            self.trace.into_inner()
        }
    }
    pub struct StyleView<'a> {
        document: &'a Document,
        element: &'a Element,
    }

    impl StyleView<'_> {
        pub fn display(&self) -> &str {
            self.document.observe("display", self.element);
            self.element.style.display
        }

        pub fn visibility(&self) -> &str {
            self.document.observe("visibility", self.element);
            self.element.style.visibility
        }

        pub fn numeric_opacity(&self) -> f64 {
            self.document.observe("opacity", self.element);
            // Computed CSS fixture values are decimal strings.
            self.element.style.opacity.parse().unwrap()
        }
    }

}

pub use fixture::{Document, Style};
use fixture::Element;

fn visible_rect(document: &Document, element: &Element) -> Option<Rect> {
    let rect = document.bounding_rect(element);
    if rect.width < 1.0 || rect.height < 1.0 {
        return None;
    }
    let style = document.computed_style(element);
    if style.display() == "none" || style.visibility() == "hidden" || style.numeric_opacity() == 0.0 {
        return None;
    }
    Some(rect)
}

pub fn covered(document: &Document, stage: Rect) -> bool {
    for element in document.query_selector_all(OVERLAYS) {
        let Some(rect) = visible_rect(document, element) else {
            continue;
        };
        if rect.right.min(stage.right) - rect.left.max(stage.left) > 1.0
            && rect.bottom.min(stage.bottom) - rect.top.max(stage.top) > 1.0
        {
            return true;
        }
    }
    false
}
