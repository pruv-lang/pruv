//! App core in the UI_SPEC section 3 shape: `State`, `Msg`, `Cmd`, `update(&mut State, Msg) -> Vec<Cmd>` and
//! `view(&State) -> Frame`. Plain data only: no closures, no globals, no `dyn`, no traits, no crate types.
//! The demo screen is shaped like a Lair chat screen: sidebar list, message list, input box, terminal-like pane and
//! a lazily started browser pane slot.

use crate::layout::{self, Point, Rect, Size};

pub type ElemId = u32;
pub type PaneId = u32;

// Fixed element ids. Row ids are a base plus the row index.
pub const E_ROOT: ElemId = 1;
pub const E_SIDEBAR: ElemId = 2;
pub const E_CHAT: ElemId = 3;
pub const E_INPUT: ElemId = 4;
pub const E_TERM: ElemId = 5;
pub const E_WEB: ElemId = 6;
pub const E_SIDEBAR_ROW: ElemId = 10_000;
pub const E_MSG_ROW: ElemId = 100_000;

pub const PANE_TERM: PaneId = 1;
pub const PANE_WEB: PaneId = 2;

// Text run keys: a kind tag in the high 32 bits, an index or version in the low bits.
pub const K_MSG: u64 = 1 << 32;
pub const K_AUTHOR: u64 = 2 << 32;
pub const K_SIDEBAR: u64 = 3 << 32;
pub const K_INPUT: u64 = 4 << 32;
pub const K_PREEDIT: u64 = 5 << 32;
pub const K_TERM: u64 = 6 << 32;
pub const K_LABEL: u64 = 7 << 32;
pub const KIND_MASK: u64 = 0xffff_ffff << 32;

const SIDEBAR_W: f64 = 260.0;
const RIGHT_FRAC: f64 = 0.36;
const INPUT_H: f64 = 96.0;
const PAD: f64 = 16.0;
const MSG_GAP: f64 = 8.0;
const MSG_EXTRA: f64 = 44.0; // author line + paddings around the body text
const BODY_SIZE: f32 = 15.0;
const ROW_H: f64 = 34.0;
const TERM_LINE_H: f64 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub enum KeyEv {
    Char(String),
    Enter,
    Backspace,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImeEv {
    Enabled,
    Preedit(String, Option<(usize, usize)>),
    Commit(String),
    Disabled,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    Key(KeyEv),
    Ime(ImeEv),
    Click(Point),
    Wheel(Point, f64),
    Resize(Size),
    Tick(u64),
    /// The glue measured a text run (key, width, height) at the `max_w` given in the draw op.
    TextMeasured(u64, f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    SetImeAllowed(bool),
    SetImeArea(Rect),
    StartWebPane(PaneId, Rect),
    RequestFrame,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Window,
    List,
    ListItem,
    TextInput,
    Terminal,
    Browser,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Elem {
    pub id: ElemId,
    pub parent: u32,
    pub rect: Rect,
    pub role: Role,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawOp {
    Rect { r: Rect, color: u32 },
    RoundRect { r: Rect, radius: f64, color: u32 },
    /// A text run. `max_w` is the wrap width; the glue shapes, wraps and caches by (key, max_w).
    Text { key: u64, text: String, origin: Point, max_w: f64, size: f32, color: u32, mono: bool },
    ClipPush(Rect),
    ClipPop,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneSlot {
    Term(PaneId, Rect),
    Web(PaneId, Rect),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub elems: Vec<Elem>,
    pub ops: Vec<DrawOp>,
    pub panes: Vec<PaneSlot>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Focus {
    Input,
    Chat,
    Sidebar,
}

#[derive(Clone, Debug)]
pub struct Message {
    pub author: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct State {
    pub size: Size,
    pub sessions: Vec<String>,
    pub selected: usize,
    pub messages: Vec<Message>,
    /// Row heights; estimates until the glue reports `TextMeasured` for the body run.
    pub msg_h: Vec<f64>,
    pub chat_scroll: f64,
    pub input: String,
    pub input_ver: u32,
    pub input_w: f64,
    pub preedit: String,
    pub preedit_ver: u32,
    pub preedit_w: f64,
    pub ime_area: Rect,
    pub focus: Focus,
    pub term_lines: Vec<String>,
    pub web_started: bool,
    pub ticks: u64,
}

// Colors (0xRRGGBBAA).
const C_BG: u32 = 0x1e1f24ff;
const C_SIDEBAR: u32 = 0x16171bff;
const C_ROW_SEL: u32 = 0x2f3340ff;
const C_TEXT: u32 = 0xe6e6eaff;
const C_DIM: u32 = 0x9a9ca8ff;
const C_MSG_USER: u32 = 0x2a3550ff;
const C_MSG_AI: u32 = 0x262830ff;
const C_INPUT: u32 = 0x2a2c34ff;
const C_INPUT_FOCUS: u32 = 0x3b4a78ff;
const C_PREEDIT: u32 = 0xffc145ff;
const C_TERM: u32 = 0x0d0e10ff;
const C_TERM_TEXT: u32 = 0x9fe6a0ff;
const C_WEB: u32 = 0x24262eff;
const C_BORDER: u32 = 0x33353fff;

/// Deterministic demo data: `n` messages of mixed Korean and English text, some very long.
pub fn new_state(size: Size, n: usize) -> State {
    let words_en = [
        "frame", "layout", "vello", "scroll", "pruv", "proof", "glyph", "render", "budget", "window", "update", "view",
        "the", "of", "and", "message", "terminal", "pane", "state",
    ];
    let words_ko = ["한글", "입력", "화면", "대화", "검증", "목록", "터미널", "스크롤", "글자", "증명", "그리기", "창을"];
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rnd = |m: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % m
    };
    let mut messages = Vec::with_capacity(n);
    for i in 0..n {
        let words = 6 + rnd(if i % 7 == 0 { 400 } else { 60 }) as usize;
        let mut body = String::new();
        for w in 0..words {
            if w > 0 {
                body.push(' ');
            }
            if rnd(3) == 0 {
                body.push_str(words_ko[rnd(words_ko.len() as u64) as usize]);
            } else {
                body.push_str(words_en[rnd(words_en.len() as u64) as usize]);
            }
            if rnd(11) == 0 {
                body.push('.');
            }
        }
        let author = if i % 2 == 0 { "user" } else { "claude" };
        messages.push(Message { author: format!("{author} #{i}"), body });
    }
    let msg_h = messages.iter().map(|m| estimate_h(&m.body, chat_body_w(size))).collect();
    let sessions = (0..40).map(|i| format!("대화 {i}: session about frame item {}", i * 7 % 13)).collect();
    let term_lines = (0..60).map(|i| format!("$ step {i}: cargo build --release  # 한글 ok")).collect();
    State {
        size,
        sessions,
        selected: 0,
        messages,
        msg_h,
        chat_scroll: 0.0,
        input: String::new(),
        input_ver: 0,
        input_w: 0.0,
        preedit: String::new(),
        preedit_ver: 0,
        preedit_w: 0.0,
        ime_area: Rect::default(),
        focus: Focus::Input,
        term_lines,
        web_started: false,
        ticks: 0,
    }
}

fn estimate_h(body: &str, w: f64) -> f64 {
    let per_line = (w / 8.0).max(1.0);
    let lines = (body.chars().count() as f64 / per_line).ceil().max(1.0);
    lines * 21.0 + MSG_EXTRA
}

struct Regions {
    sidebar: Rect,
    chat: Rect,
    input: Rect,
    term: Rect,
    web: Rect,
}

fn regions(size: Size) -> Regions {
    let root = Rect::new(0.0, 0.0, size.w, size.h);
    let (sidebar, rest) = layout::split_left(root, SIDEBAR_W);
    let (center, right) = layout::split_right(rest, rest.w * RIGHT_FRAC);
    let (chat, input) = layout::split_bottom(center, INPUT_H);
    let (term, web) = layout::split_ratio_v(right, 0.55, 80.0);
    Regions { sidebar, chat, input: input.inset(12.0), term, web }
}

fn chat_body_w(size: Size) -> f64 {
    (regions(size).chat.w - 2.0 * PAD - 24.0).max(40.0)
}

fn chat_max_scroll(s: &State) -> f64 {
    let view_h = regions(s.size).chat.h - 2.0 * PAD;
    (layout::total_height(&s.msg_h, MSG_GAP) - view_h).max(0.0)
}

fn scroll_chat(s: &mut State, dy: f64) {
    s.chat_scroll = (s.chat_scroll + dy).clamp(0.0, chat_max_scroll(s));
}

fn ime_area(s: &State) -> Rect {
    let r = regions(s.size).input;
    Rect::new(r.x + 14.0 + s.input_w + s.preedit_w, r.y + 12.0, 2.0, 22.0)
}

/// Append IME-area command when the caret moved, so the OS candidate window follows the caret.
fn push_ime_area(s: &mut State, cmds: &mut Vec<Cmd>) {
    let a = ime_area(s);
    if a != s.ime_area {
        s.ime_area = a;
        cmds.push(Cmd::SetImeArea(a));
    }
}

pub fn update(s: &mut State, m: Msg) -> Vec<Cmd> {
    let mut cmds = Vec::new();
    match m {
        Msg::Resize(size) => {
            s.size = size;
            scroll_chat(s, 0.0);
            push_ime_area(s, &mut cmds);
        }
        Msg::Tick(t) => {
            s.ticks = t;
            if t % 60 == 0 {
                let n = s.term_lines.len();
                s.term_lines.push(format!("[{t}] output line {n}: 터미널 출력"));
            }
        }
        Msg::Wheel(p, dy) => {
            let rg = regions(s.size);
            if rg.chat.contains(p) {
                scroll_chat(s, dy);
            }
        }
        Msg::Click(p) => {
            let rg = regions(s.size);
            if rg.input.contains(p) {
                s.focus = Focus::Input;
                cmds.push(Cmd::SetImeAllowed(true));
            } else if rg.sidebar.contains(p) {
                s.focus = Focus::Sidebar;
                let i = ((p.y - rg.sidebar.y - 52.0) / ROW_H).floor();
                if i >= 0.0 && (i as usize) < s.sessions.len() {
                    s.selected = i as usize;
                }
                cmds.push(Cmd::SetImeAllowed(false));
            } else if rg.web.contains(p) {
                if !s.web_started {
                    s.web_started = true;
                    cmds.push(Cmd::StartWebPane(PANE_WEB, rg.web.inset(1.0)));
                }
            } else if rg.chat.contains(p) {
                s.focus = Focus::Chat;
                cmds.push(Cmd::SetImeAllowed(false));
            }
        }
        Msg::Key(k) => match (s.focus, k) {
            (Focus::Input, KeyEv::Char(c)) => {
                s.input.push_str(&c);
                s.input_ver += 1;
            }
            (Focus::Input, KeyEv::Backspace) => {
                if s.input.pop().is_some() {
                    s.input_ver += 1;
                }
            }
            (Focus::Input, KeyEv::Enter) => {
                if !s.input.is_empty() {
                    let body = std::mem::take(&mut s.input);
                    s.input_ver += 1;
                    s.input_w = 0.0;
                    let w = chat_body_w(s.size);
                    s.msg_h.push(estimate_h(&body, w));
                    let i = s.messages.len();
                    s.messages.push(Message { author: format!("user #{i}"), body });
                    s.chat_scroll = chat_max_scroll(s);
                    push_ime_area(s, &mut cmds);
                }
            }
            (Focus::Sidebar, KeyEv::Up) => s.selected = s.selected.saturating_sub(1),
            (Focus::Sidebar, KeyEv::Down) => s.selected = (s.selected + 1).min(s.sessions.len().saturating_sub(1)),
            (_, KeyEv::PageDown) => scroll_chat(s, regions(s.size).chat.h * 0.9),
            (_, KeyEv::PageUp) => scroll_chat(s, -regions(s.size).chat.h * 0.9),
            (_, KeyEv::Home) => s.chat_scroll = 0.0,
            (_, KeyEv::End) => s.chat_scroll = chat_max_scroll(s),
            (_, KeyEv::Down) => scroll_chat(s, 40.0),
            (_, KeyEv::Up) => scroll_chat(s, -40.0),
            _ => {}
        },
        Msg::Ime(ev) => {
            if s.focus == Focus::Input {
                match ev {
                    ImeEv::Preedit(t, _) => {
                        if t != s.preedit {
                            s.preedit = t;
                            s.preedit_ver += 1;
                            if s.preedit.is_empty() {
                                s.preedit_w = 0.0;
                            }
                        }
                    }
                    ImeEv::Commit(t) => {
                        s.input.push_str(&t);
                        s.input_ver += 1;
                        s.preedit.clear();
                        s.preedit_ver += 1;
                        s.preedit_w = 0.0;
                    }
                    ImeEv::Enabled | ImeEv::Disabled => {}
                }
                push_ime_area(s, &mut cmds);
            }
        }
        Msg::TextMeasured(key, w, h) => {
            let kind = key & KIND_MASK;
            let idx = (key & 0xffff_ffff) as usize;
            if kind == K_MSG && idx < s.msg_h.len() {
                let nh = h + MSG_EXTRA;
                if (s.msg_h[idx] - nh).abs() > 0.5 {
                    s.msg_h[idx] = nh;
                    scroll_chat(s, 0.0);
                    cmds.push(Cmd::RequestFrame);
                }
            } else if kind == K_INPUT && idx as u32 == s.input_ver {
                s.input_w = w;
                push_ime_area(s, &mut cmds);
            } else if kind == K_PREEDIT && idx as u32 == s.preedit_ver {
                s.preedit_w = w;
                push_ime_area(s, &mut cmds);
            }
        }
    }
    cmds
}

struct FrameBuilder {
    f: Frame,
}

impl FrameBuilder {
    fn elem(&mut self, id: ElemId, parent: u32, rect: Rect, role: Role, label: &str) -> u32 {
        self.f.elems.push(Elem { id, parent, rect, role, label: label.to_string() });
        (self.f.elems.len() - 1) as u32
    }
    fn rect(&mut self, r: Rect, color: u32) {
        self.f.ops.push(DrawOp::Rect { r, color });
    }
    fn rrect(&mut self, r: Rect, radius: f64, color: u32) {
        self.f.ops.push(DrawOp::RoundRect { r, radius, color });
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, key: u64, text: &str, x: f64, y: f64, max_w: f64, size: f32, color: u32, mono: bool) {
        self.f.ops.push(DrawOp::Text { key, text: text.to_string(), origin: Point { x, y }, max_w, size, color, mono });
    }
}

pub fn view(s: &State) -> Frame {
    let rg = regions(s.size);
    let mut b = FrameBuilder { f: Frame::default() };
    let root = b.elem(E_ROOT, 0, Rect::new(0.0, 0.0, s.size.w, s.size.h), Role::Window, "UI2 demo");
    b.rect(Rect::new(0.0, 0.0, s.size.w, s.size.h), C_BG);

    // Sidebar list.
    let side = b.elem(E_SIDEBAR, root, rg.sidebar, Role::List, "Sessions");
    b.rect(rg.sidebar, C_SIDEBAR);
    b.text(K_LABEL | 1, "Lair · UI2 frame", rg.sidebar.x + PAD, rg.sidebar.y + 16.0, rg.sidebar.w - 2.0 * PAD, 16.0, C_TEXT, false);
    b.f.ops.push(DrawOp::ClipPush(rg.sidebar));
    for (i, name) in s.sessions.iter().enumerate() {
        let y = rg.sidebar.y + 52.0 + i as f64 * ROW_H;
        if y > rg.sidebar.bottom() {
            break;
        }
        let r = Rect::new(rg.sidebar.x + 8.0, y, rg.sidebar.w - 16.0, ROW_H - 4.0);
        if i == s.selected {
            b.rrect(r, 6.0, C_ROW_SEL);
        }
        b.elem(E_SIDEBAR_ROW + i as u32, side, r, Role::ListItem, name);
        let c = if i == s.selected { C_TEXT } else { C_DIM };
        b.text(K_SIDEBAR | i as u64, name, r.x + 10.0, r.y + 7.0, r.w - 20.0, 13.0, c, false);
    }
    b.f.ops.push(DrawOp::ClipPop);

    // Message list (virtual scroll: only visible rows are emitted).
    let chat = b.elem(E_CHAT, root, rg.chat, Role::List, "Messages");
    let inner = rg.chat.inset(PAD);
    let (first, last, first_y) = layout::visible_range(&s.msg_h, MSG_GAP, s.chat_scroll, inner.h);
    let body_w = chat_body_w(s.size);
    b.f.ops.push(DrawOp::ClipPush(rg.chat));
    let mut y = inner.y + first_y - s.chat_scroll;
    for i in first..last {
        let m = &s.messages[i];
        let h = s.msg_h[i];
        let r = Rect::new(inner.x, y, inner.w, h);
        b.rrect(r, 10.0, if i % 2 == 0 { C_MSG_USER } else { C_MSG_AI });
        b.elem(E_MSG_ROW + i as u32, chat, r, Role::ListItem, &m.author);
        b.text(K_AUTHOR | i as u64, &m.author, r.x + 12.0, r.y + 10.0, body_w, 12.0, C_DIM, false);
        b.text(K_MSG | i as u64, &m.body, r.x + 12.0, r.y + 32.0, body_w, BODY_SIZE, C_TEXT, false);
        y += h + MSG_GAP;
    }
    b.f.ops.push(DrawOp::ClipPop);
    // Scroll bar.
    let total = layout::total_height(&s.msg_h, MSG_GAP).max(1.0);
    let frac = (inner.h / total).min(1.0);
    let bar_h = (rg.chat.h * frac).max(24.0);
    let bar_y = rg.chat.y + (rg.chat.h - bar_h) * (s.chat_scroll / chat_max_scroll(s).max(1.0));
    b.rrect(Rect::new(rg.chat.right() - 8.0, bar_y, 4.0, bar_h), 2.0, C_BORDER);

    // Input box with committed text, preedit run (amber, underlined) and caret.
    b.elem(E_INPUT, root, rg.input, Role::TextInput, "Message input");
    b.rrect(rg.input, 10.0, if s.focus == Focus::Input { C_INPUT_FOCUS } else { C_INPUT });
    b.rrect(rg.input.inset(2.0), 8.0, C_INPUT);
    let tx = rg.input.x + 14.0;
    let ty = rg.input.y + 14.0;
    let tw = rg.input.w - 28.0;
    if s.input.is_empty() && s.preedit.is_empty() {
        b.text(K_LABEL | 2, "메시지를 입력하세요 (Korean IME)", tx, ty, tw, BODY_SIZE, C_DIM, false);
    } else {
        b.text(K_INPUT | s.input_ver as u64, &s.input, tx, ty, 1.0e6, BODY_SIZE, C_TEXT, false);
    }
    if !s.preedit.is_empty() {
        let px = tx + s.input_w;
        b.text(K_PREEDIT | s.preedit_ver as u64, &s.preedit, px, ty, 1.0e6, BODY_SIZE, C_PREEDIT, false);
        b.rect(Rect::new(px, ty + 21.0, s.preedit_w, 2.0), C_PREEDIT);
    }
    if s.focus == Focus::Input {
        b.rect(Rect::new(s.ime_area.x, s.ime_area.y, 2.0, s.ime_area.h), C_TEXT);
    }

    // Terminal-like pane: monospace lines, newest at the bottom.
    b.elem(E_TERM, root, rg.term, Role::Terminal, "Terminal");
    b.rect(rg.term, C_TERM);
    b.rect(Rect::new(rg.term.x, rg.term.y, 1.0, rg.term.h), C_BORDER);
    b.f.panes.push(PaneSlot::Term(PANE_TERM, rg.term));
    let rows = ((rg.term.h - 2.0 * PAD) / TERM_LINE_H).floor().max(0.0) as usize;
    let start = s.term_lines.len().saturating_sub(rows);
    b.f.ops.push(DrawOp::ClipPush(rg.term));
    for (k, i) in (start..s.term_lines.len()).enumerate() {
        let y = rg.term.y + PAD + k as f64 * TERM_LINE_H;
        b.text(K_TERM | i as u64, &s.term_lines[i], rg.term.x + PAD, y, 1.0e6, 13.0, C_TERM_TEXT, true);
    }
    b.f.ops.push(DrawOp::ClipPop);

    // Browser pane: placeholder until clicked (lazy start); then a native pane slot.
    b.elem(E_WEB, root, rg.web, Role::Browser, "Browser");
    b.rect(rg.web, C_WEB);
    b.rect(Rect::new(rg.web.x, rg.web.y, rg.web.w, 1.0), C_BORDER);
    let label = if s.web_started {
        "Browser pane started (UI2 placeholder slot; webview host comes in UI4)"
    } else {
        "Browser pane — lazy: click to start"
    };
    // Keys name the content: a different label gets a different key so the glue cache never serves stale text.
    let key = K_LABEL | if s.web_started { 4 } else { 3 };
    b.text(key, label,rg.web.x + PAD, rg.web.y + PAD, rg.web.w - 2.0 * PAD, 14.0, C_DIM, false);
    if s.web_started {
        b.f.panes.push(PaneSlot::Web(PANE_WEB, rg.web.inset(1.0)));
    }
    b.f
}

/// Section 4 checks the frame keeps at run time: parent links point backwards, ids unique, clip stack balanced.
pub fn check_frame(f: &Frame) -> Result<(), String> {
    let mut ids = std::collections::HashSet::new();
    for (i, e) in f.elems.iter().enumerate() {
        if i > 0 && e.parent as usize >= i {
            return Err(format!("elem {i} parent {} not before it", e.parent));
        }
        if !ids.insert(e.id) {
            return Err(format!("duplicate elem id {}", e.id));
        }
    }
    let mut depth = 0i64;
    for op in &f.ops {
        match op {
            DrawOp::ClipPush(_) => depth += 1,
            DrawOp::ClipPop => {
                depth -= 1;
                if depth < 0 {
                    return Err("clip pop without push".into());
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(format!("clip stack unbalanced: {depth}"));
    }
    Ok(())
}

/// Element hit test over the flat list, topmost (last) first.
pub fn hit_test(f: &Frame, p: Point) -> Option<ElemId> {
    f.elems.iter().rev().find(|e| e.rect.contains(p)).map(|e| e.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> State {
        new_state(Size { w: 1600.0, h: 900.0 }, 500)
    }

    #[test]
    fn view_is_well_formed() {
        let s = st();
        let f = view(&s);
        check_frame(&f).unwrap();
        assert!(f.elems.iter().any(|e| e.role == Role::TextInput));
        assert!(f.panes.iter().any(|p| matches!(p, PaneSlot::Term(PANE_TERM, _))));
        assert!(!f.panes.iter().any(|p| matches!(p, PaneSlot::Web(..))), "web pane is lazy");
        assert_eq!(hit_test(&f, Point { x: 20.0, y: 60.0 }), Some(E_SIDEBAR_ROW));
    }

    #[test]
    fn ime_preedit_then_commit() {
        let mut s = st();
        for p in ["ㅎ", "하", "한"] {
            update(&mut s, Msg::Ime(ImeEv::Preedit(p.into(), None)));
        }
        assert_eq!(s.preedit, "한");
        let f = view(&s);
        assert!(f.ops.iter().any(|o| matches!(o, DrawOp::Text { color, text, .. } if *color == C_PREEDIT && text == "한")));
        update(&mut s, Msg::Ime(ImeEv::Preedit(String::new(), None)));
        update(&mut s, Msg::Ime(ImeEv::Commit("한".into())));
        update(&mut s, Msg::Ime(ImeEv::Preedit("글".into(), None)));
        update(&mut s, Msg::Ime(ImeEv::Commit("글".into())));
        assert_eq!(s.input, "한글");
        assert!(s.preedit.is_empty());
        // Caret follows the measured text width through SetImeArea.
        let k = K_INPUT | s.input_ver as u64;
        let cmds = update(&mut s, Msg::TextMeasured(k, 30.0, 20.0));
        assert!(cmds.iter().any(|c| matches!(c, Cmd::SetImeArea(r) if r.x > 30.0)));
        update(&mut s, Msg::Key(KeyEv::Enter));
        assert_eq!(s.messages.last().unwrap().body, "한글");
        assert!(s.input.is_empty());
    }

    #[test]
    fn scroll_is_clamped_and_virtual() {
        let mut s = st();
        let chat_pt = Point { x: 600.0, y: 300.0 };
        update(&mut s, Msg::Wheel(chat_pt, -100.0));
        assert_eq!(s.chat_scroll, 0.0);
        update(&mut s, Msg::Wheel(chat_pt, 1.0e9));
        assert_eq!(s.chat_scroll, chat_max_scroll(&s));
        let f = view(&s);
        let rows = f.elems.iter().filter(|e| e.id >= E_MSG_ROW).count();
        assert!(rows > 0 && rows < 100, "only visible rows: {rows}");
        check_frame(&f).unwrap();
    }

    #[test]
    fn measured_height_updates_rows() {
        let mut s = st();
        let cmds = update(&mut s, Msg::TextMeasured(K_MSG | 3, 500.0, 400.0));
        assert_eq!(s.msg_h[3], 400.0 + MSG_EXTRA);
        assert_eq!(cmds, vec![Cmd::RequestFrame]);
    }

    #[test]
    fn web_pane_starts_lazily_once() {
        let mut s = st();
        let rg = regions(s.size);
        let p = Point { x: rg.web.x + 20.0, y: rg.web.y + 20.0 };
        let c1 = update(&mut s, Msg::Click(p));
        assert!(matches!(c1.as_slice(), [Cmd::StartWebPane(PANE_WEB, _)]));
        let c2 = update(&mut s, Msg::Click(p));
        assert!(c2.is_empty());
        assert!(view(&s).panes.iter().any(|p| matches!(p, PaneSlot::Web(PANE_WEB, _))));
    }
}
