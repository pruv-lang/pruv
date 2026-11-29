//! UI0 risk probe (macOS first). Not a product: one winit window with three panes.
//!   (a) text pane: cosmic-text shaping/wrapping (Latin + Hangul), key input, IME preedit/commit
//!   (b) terminal pane: alacritty_terminal Term + PTY running /bin/sh
//!   (c) webview pane: wry child webview, driven by in-process automation
//! Plus one borderless always-on-top window placed over the webview (tooltip/menu stand-in),
//! and a red square drawn by the parent surface under the webview (in-surface overlay).
//!
//! The probe drives itself (no screen clicks, no paste, no input-source change), prints
//! `UI0 <key> <value>` lines to stdout, holds for UI0_HOLD_SECS, then exits.
//!
//! Shape note: the app part follows the Pruv-friendly Elm shape the UI spec asks for:
//! `State` + `Msg` enum + `update(&mut State, Msg)` + `view(&State) -> DrawList`.
//! Only the platform glue (winit/softbuffer/wry/alacritty) holds closures.

use std::borrow::Cow;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use alacritty_terminal::event::{Event as TermEvent, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop as PtyLoop, EventLoopSender, Msg as PtyMsg};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config as TermConfig, Term};
use alacritty_terminal::tty;
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId, WindowLevel};

const WIN_W: f64 = 1200.0;
const WIN_H: f64 = 640.0;
const PANE_W: f64 = 400.0;

fn epoch_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()
}

macro_rules! report {
    ($k:expr, $($arg:tt)*) => {{
        println!("UI0 {} {}", $k, format!($($arg)*));
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
    }};
}

// ---------------------------------------------------------------- app core (Pruv-shaped)

/// Messages the platform glue turns events into. Plain data, no closures.
#[derive(Debug, Clone)]
enum Msg {
    KeyText(String),
    Backspace,
    ImePreedit(String),
    ImeCommit(String),
}

#[derive(Default)]
struct TextState {
    committed: String,
    preedit: String,
    cursor: usize, // byte offset into `committed`, always on a char boundary
}

fn update(s: &mut TextState, m: Msg) {
    match m {
        Msg::KeyText(t) | Msg::ImeCommit(t) => {
            s.committed.insert_str(s.cursor, &t);
            s.cursor += t.len();
            s.preedit.clear();
        }
        Msg::Backspace => {
            if let Some((i, _)) = s.committed[..s.cursor].char_indices().next_back() {
                s.committed.replace_range(i..s.cursor, "");
                s.cursor = i;
            }
        }
        Msg::ImePreedit(p) => s.preedit = p,
    }
}

/// What the view hands to the renderer: text runs with a colour, per pane.
struct TextRun {
    text: String,
    rgb: u32,
}

fn view(s: &TextState) -> Vec<TextRun> {
    let intro = "UI0 text pane. Wrapping test: The quick brown fox jumps over the lazy dog. \
                 한글 줄바꿈 시험: 다람쥐 헌 쳇바퀴에 타고파. 키 입력과 조합(preedit)을 아래에 보인다.\n\n> ";
    vec![
        TextRun { text: intro.to_string(), rgb: 0xdddddd },
        TextRun { text: s.committed[..s.cursor].to_string(), rgb: 0xffffff },
        TextRun { text: s.preedit.clone(), rgb: 0xffcc33 }, // preedit in amber
        TextRun { text: "|".to_string(), rgb: 0x66ccff },
        TextRun { text: s.committed[s.cursor..].to_string(), rgb: 0xffffff },
    ]
}

// ---------------------------------------------------------------- platform glue

#[derive(Debug)]
enum UserEvent {
    TermWakeup,
    PageLoaded,
    Ipc(String),
    EvalResult(&'static str, String),
    Snapshot(Result<usize, String>),
}

#[derive(Clone)]
struct TermProxy(EventLoopProxy<UserEvent>);
impl EventListener for TermProxy {
    fn send_event(&self, ev: TermEvent) {
        if let TermEvent::Wakeup = ev {
            let _ = self.0.send_event(UserEvent::TermWakeup);
        }
    }
}

struct Terminal {
    term: Arc<FairMutex<Term<TermProxy>>>,
    tx: EventLoopSender,
}

#[derive(Default)]
struct Checks {
    dom_read: Option<String>,
    click: Option<String>,
    input: Option<String>,
    console: Vec<String>,
    snapshot: Option<Result<usize, String>>,
    ime_events: Vec<String>,
    term_ok: bool,
}

struct App {
    t0: Instant,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    popup: Option<Rc<Window>>,
    popup_surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    webview: Option<wry::WebView>,
    fonts: FontSystem,
    swash: SwashCache,
    text: TextState,
    terminal: Option<Terminal>,
    checks: Checks,
    first_frame: bool,
    automation_started: bool,
    finish_at: Option<Instant>,
    hold: Duration,
    snapshot_path: String,
}

impl App {
    fn new(proxy: EventLoopProxy<UserEvent>, t0: Instant) -> Self {
        let tf = Instant::now();
        let fonts = FontSystem::new();
        report!("font_system_ms", "{}", tf.elapsed().as_millis());
        let hold = std::env::var("UI0_HOLD_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
        let snapshot_path =
            std::env::var("UI0_SNAPSHOT").unwrap_or_else(|_| "/tmp/ui0_snapshot.png".to_string());
        App {
            t0,
            proxy,
            window: None,
            surface: None,
            popup: None,
            popup_surface: None,
            webview: None,
            fonts,
            swash: SwashCache::new(),
            text: TextState::default(),
            terminal: None,
            checks: Checks::default(),
            first_frame: false,
            automation_started: false,
            finish_at: None,
            hold: Duration::from_secs(hold),
            snapshot_path,
        }
    }

    fn dispatch(&mut self, m: Msg) {
        update(&mut self.text, m);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn start_terminal(&mut self) {
        let size = TermSize::new(48, 30);
        let term = Term::new(TermConfig::default(), &size, TermProxy(self.proxy.clone()));
        let term = Arc::new(FairMutex::new(term));
        let opts = tty::Options {
            shell: Some(tty::Shell::new("/bin/sh".into(), vec![])),
            working_directory: None,
            drain_on_exit: false,
            env: [("PS1".to_string(), "ui0$ ".to_string()), ("LANG".to_string(), "en_US.UTF-8".to_string())].into_iter().collect(),
        };
        let ws = WindowSize { num_lines: 30, num_cols: 48, cell_width: 8, cell_height: 16 };
        let pty = match tty::new(&opts, ws, 0) {
            Ok(p) => p,
            Err(e) => {
                report!("term_error", "{e}");
                return;
            }
        };
        let lp = PtyLoop::new(term.clone(), TermProxy(self.proxy.clone()), pty, false, false)
            .expect("pty loop");
        let tx = lp.channel();
        lp.spawn();
        let _ = tx.send(PtyMsg::Input(Cow::Borrowed(b"echo UI0_TERM_OK $((6*7))\n")));
        self.terminal = Some(Terminal { term, tx });
    }

    fn terminal_lines(&self) -> Vec<String> {
        let Some(t) = &self.terminal else { return vec!["(no terminal)".into()] };
        let term = t.term.lock();
        let grid = term.grid();
        let mut lines = Vec::new();
        let mut cur = String::new();
        let mut last_line = None;
        for ind in grid.display_iter() {
            if last_line != Some(ind.point.line) {
                if last_line.is_some() {
                    lines.push(cur.trim_end().to_string());
                    cur = String::new();
                }
                last_line = Some(ind.point.line);
            }
            cur.push(ind.cell.c);
        }
        lines.push(cur.trim_end().to_string());
        lines
    }

    fn start_webview(&mut self, window: &Window) {
        let proxy_ipc = self.proxy.clone();
        let proxy_load = self.proxy.clone();
        // Console capture: wrap console.* and forward through the wry IPC channel.
        let init = r#"
          (function(){
            for (const k of ['log','warn','error','info']) {
              const orig = console[k];
              console[k] = function(...a){
                try { window.ipc.postMessage('console:' + k + ':' + a.map(String).join(' ')); } catch(_){}
                return orig.apply(console, a);
              };
            }
            window.addEventListener('error', e => window.ipc.postMessage('console:uncaught:' + e.message));
          })();"#;
        let html = r#"<!doctype html><html><head><meta charset="utf-8"><title>ui0 page</title></head>
          <body style="font-family:sans-serif;background:#f4f4f4">
          <h3 id="title">UI0 webview pane 웹뷰</h3>
          <button id="btn" onclick="count.textContent=String(+count.textContent+1); window.ipc.postMessage('clicked')">click me</button>
          <span id="count">0</span><br><br>
          <input id="inp" oninput="echo.textContent=this.value" placeholder="type here"><div id="echo"></div>
          <div style="height:300px;background:linear-gradient(#8cf,#fc8)"></div>
          <script>console.log('page-loaded-log');</script>
          </body></html>"#;
        let wv = wry::WebViewBuilder::new()
            .with_bounds(wry::Rect {
                position: LogicalPosition::new(PANE_W * 2.0, 0.0).into(),
                size: LogicalSize::new(PANE_W, WIN_H).into(),
            })
            .with_initialization_script(init)
            .with_ipc_handler(move |req| {
                let _ = proxy_ipc.send_event(UserEvent::Ipc(req.body().clone()));
            })
            .with_on_page_load_handler(move |ev, _url| {
                if let wry::PageLoadEvent::Finished = ev {
                    let _ = proxy_load.send_event(UserEvent::PageLoaded);
                }
            })
            .with_focused(false)
            .with_html(html)
            .build_as_child(window);
        match wv {
            Ok(w) => self.webview = Some(w),
            Err(e) => report!("webview_error", "{e}"),
        }
    }

    fn eval(&self, tag: &'static str, js: &str) {
        let Some(wv) = &self.webview else { return };
        let p = self.proxy.clone();
        let r = wv.evaluate_script_with_callback(js, move |res| {
            let _ = p.send_event(UserEvent::EvalResult(tag, res));
        });
        if let Err(e) = r {
            report!("eval_error", "{tag} {e}");
        }
    }

    fn run_automation(&mut self) {
        // 1 DOM read
        self.eval("dom_read", "document.querySelector('#title').textContent");
        // 2 click (JS-synthesised click; the page's own handler runs and posts IPC)
        self.eval(
            "click",
            "document.querySelector('#btn').click(); document.querySelector('#count').textContent",
        );
        // 3 input (focus + value + input event)
        self.eval(
            "input",
            "(()=>{const i=document.querySelector('#inp'); i.focus(); i.value='typed 한글 ok';\
             i.dispatchEvent(new Event('input',{bubbles:true})); return document.querySelector('#echo').textContent;})()",
        );
        // 4 console from injected script
        self.eval("console_emit", "console.warn('w-from-eval'); console.error('e-from-eval'); 1");
        // 5 screenshot via WKWebView takeSnapshot (no wry API for this)
        self.snapshot();
        // IME simulation through winit's own NSTextInputClient implementation
        self.simulate_ime();
    }

    #[cfg(target_os = "macos")]
    fn snapshot(&self) {
        use block2::RcBlock;
        use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
        use objc2_foundation::{NSDictionary, NSError};
        use wry::WebViewExtMacOS;
        let Some(wv) = &self.webview else { return };
        let wk = wv.webview();
        let proxy = self.proxy.clone();
        let path = self.snapshot_path.clone();
        let block = RcBlock::new(move |img: *mut NSImage, err: *mut NSError| {
            let res = if img.is_null() {
                let msg = if err.is_null() {
                    "null image".to_string()
                } else {
                    unsafe { (*err).localizedDescription().to_string() }
                };
                Err(msg)
            } else {
                let img = unsafe { &*img };
                (|| {
                    let tiff = img.TIFFRepresentation().ok_or("no tiff")?;
                    let rep = NSBitmapImageRep::imageRepWithData(&tiff).ok_or("no rep")?;
                    let png = unsafe {
                        rep.representationUsingType_properties(
                            NSBitmapImageFileType::PNG,
                            &NSDictionary::new(),
                        )
                    }
                    .ok_or("no png")?;
                    let bytes = png.to_vec();
                    std::fs::write(&path, &bytes).map_err(|_| "write failed")?;
                    Ok::<usize, &str>(bytes.len())
                })()
                .map_err(|e| e.to_string())
            };
            let _ = proxy.send_event(UserEvent::Snapshot(res));
        });
        unsafe { wk.takeSnapshotWithConfiguration_completionHandler(None, &block) };
    }

    #[cfg(target_os = "macos")]
    fn simulate_ime(&self) {
        use objc2::runtime::AnyObject;
        use objc2::msg_send;
        use objc2_foundation::{NSRange, NSString};
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let Some(w) = &self.window else { return };
        let Ok(h) = w.window_handle() else { return };
        let RawWindowHandle::AppKit(h) = h.as_raw() else { return };
        let view = h.ns_view.as_ptr() as *mut AnyObject;
        // Hangul 2-beolsik composition of "한" then "글": ㅎ -> 하 -> 한, commit, ㄱ -> 그 -> 글, commit.
        let steps: [(&str, bool); 8] = [
            ("ㅎ", false),
            ("하", false),
            ("한", false),
            ("한", true),
            ("ㄱ", false),
            ("그", false),
            ("글", false),
            ("글", true),
        ];
        for (s, commit) in steps {
            let ns = NSString::from_str(s);
            let len = ns.length();
            unsafe {
                if commit {
                    let _: () = msg_send![view, insertText: &*ns, replacementRange: NSRange::new(usize::MAX >> 1, 0)];
                } else {
                    let _: () = msg_send![view, setMarkedText: &*ns, selectedRange: NSRange::new(len, 0), replacementRange: NSRange::new(usize::MAX >> 1, 0)];
                }
            }
        }
    }

    fn redraw_main(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let size = window.inner_size();
        let scale = window.scale_factor() as f32;
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        let term_lines = self.terminal_lines();
        let runs = view(&self.text);
        let surface = self.surface.as_mut().unwrap();
        surface.resize(w, h).unwrap();
        let mut buf = surface.buffer_mut().unwrap();
        let (bw, bh) = (size.width as i32, size.height as i32);
        // backgrounds
        for y in 0..bh {
            for x in 0..bw {
                let c = if (x as f32) < PANE_W as f32 * scale {
                    0x202428
                } else if (x as f32) < 2.0 * PANE_W as f32 * scale {
                    0x000000
                } else {
                    0x303030
                };
                buf[(y * bw + x) as usize] = c;
            }
        }
        // in-surface overlay: red square under the webview area (expect hidden by the webview)
        let (rx0, ry0) = (((PANE_W * 2.0 + 20.0) as f32 * scale) as i32, (20.0 * scale) as i32);
        for y in ry0..ry0 + (80.0 * scale) as i32 {
            for x in rx0..rx0 + (80.0 * scale) as i32 {
                if x < bw && y < bh {
                    buf[(y * bw + x) as usize] = 0xff0000;
                }
            }
        }
        let fonts = &mut self.fonts;
        let swash = &mut self.swash;
        let mut draw = |buf: &mut [u32], x0: f32, width: f32, spans: Vec<(String, u32)>, mono: bool, px: f32| {
            let metrics = Metrics::new(px * scale, px * 1.35 * scale);
            let mut b = Buffer::new(fonts, metrics);
            b.set_size(Some(width * scale), Some(WIN_H as f32 * scale));
            let fam = if mono { Family::Monospace } else { Family::SansSerif };
            let attrs = Attrs::new().family(fam);
            let rich: Vec<(&str, Attrs)> = spans
                .iter()
                .map(|(t, rgb)| {
                    let c = Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, *rgb as u8);
                    (t.as_str(), attrs.clone().color(c))
                })
                .collect();
            b.set_rich_text(rich, &attrs, Shaping::Advanced, None);
            b.draw(fonts, swash, Color::rgb(255, 255, 255), |x, y, gw, gh, color| {
                let a = color.a() as u32;
                if a == 0 {
                    return;
                }
                for dy in 0..gh as i32 {
                    for dx in 0..gw as i32 {
                        let px = x + dx + (x0 * scale) as i32;
                        let py = y + dy;
                        if px < 0 || py < 0 || px >= bw || py >= bh {
                            continue;
                        }
                        let i = (py * bw + px) as usize;
                        let d = buf[i];
                        let blend = |s: u32, d: u32| (s * a + d * (255 - a)) / 255;
                        let r = blend(color.r() as u32, (d >> 16) & 0xff);
                        let g = blend(color.g() as u32, (d >> 8) & 0xff);
                        let bl = blend(color.b() as u32, d & 0xff);
                        buf[i] = (r << 16) | (g << 8) | bl;
                    }
                }
            });
        };
        draw(
            &mut buf,
            8.0,
            PANE_W as f32 - 16.0,
            runs.into_iter().map(|r| (r.text, r.rgb)).collect(),
            false,
            16.0,
        );
        draw(
            &mut buf,
            PANE_W as f32 + 8.0,
            PANE_W as f32 - 16.0,
            vec![(term_lines.join("\n"), 0x33ff66)],
            true,
            12.0,
        );
        buf.present().unwrap();
        if !self.first_frame {
            self.first_frame = true;
            report!("first_frame_ms", "{}", self.t0.elapsed().as_millis());
            report!("first_frame_epoch_ms", "{}", epoch_ms());
        }
    }

    fn redraw_popup(&mut self) {
        let Some(p) = self.popup.clone() else { return };
        let size = p.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        let s = self.popup_surface.as_mut().unwrap();
        s.resize(w, h).unwrap();
        let mut buf = s.buffer_mut().unwrap();
        buf.fill(0x0044ff);
        buf.present().unwrap();
    }

    fn maybe_finish(&mut self) {
        let c = &self.checks;
        let done = c.dom_read.is_some()
            && c.click.is_some()
            && c.input.is_some()
            && c.snapshot.is_some()
            && c.console.len() >= 3
            && c.term_ok;
        if done && self.finish_at.is_none() {
            report!("all_checks_ms", "{}", self.t0.elapsed().as_millis());
            self.finish_at = Some(Instant::now() + self.hold);
        }
    }

    fn final_report(&self) {
        let c = &self.checks;
        report!("dom_read", "{:?}", c.dom_read);
        report!("click", "{:?}", c.click);
        report!("input", "{:?}", c.input);
        report!("console", "{:?}", c.console);
        report!("snapshot", "{:?} path={}", c.snapshot, self.snapshot_path);
        report!("ime_events", "{:?}", c.ime_events);
        report!("ime_text_state", "committed={:?} preedit={:?}", self.text.committed, self.text.preedit);
        report!("term_ok", "{}", c.term_ok);
        report!("term_lines", "{:?}", self.terminal_lines().iter().filter(|l| !l.is_empty()).collect::<Vec<_>>());
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("ui0-probe")
            .with_inner_size(LogicalSize::new(WIN_W, WIN_H))
            .with_position(LogicalPosition::new(60.0, 80.0))
            .with_active(false);
        let window = Rc::new(el.create_window(attrs).expect("window"));
        window.set_ime_allowed(true);
        window.set_ime_cursor_area(LogicalPosition::new(8.0, 120.0), LogicalSize::new(10.0, 20.0));
        let ctx = softbuffer::Context::new(window.clone()).unwrap();
        self.surface = Some(softbuffer::Surface::new(&ctx, window.clone()).unwrap());
        report!("window_created_ms", "{}", self.t0.elapsed().as_millis());
        if let Ok(pos) = window.inner_position() {
            report!(
                "window_inner_px",
                "{} {} {} {} scale={}",
                pos.x,
                pos.y,
                window.inner_size().width,
                window.inner_size().height,
                window.scale_factor()
            );
        }
        self.start_webview(&window);
        report!("webview_built_ms", "{}", self.t0.elapsed().as_millis());
        // floating tooltip/menu stand-in over the webview pane
        let inner = window.inner_position().unwrap_or_default().to_logical::<f64>(window.scale_factor());
        let pattrs = Window::default_attributes()
            .with_title("ui0-popup")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_active(false)
            .with_inner_size(LogicalSize::new(100.0, 80.0))
            .with_position(LogicalPosition::new(inner.x + PANE_W * 2.0 + 120.0, inner.y + 140.0));
        let popup = Rc::new(el.create_window(pattrs).expect("popup"));
        let pctx = softbuffer::Context::new(popup.clone()).unwrap();
        self.popup_surface = Some(softbuffer::Surface::new(&pctx, popup.clone()).unwrap());
        self.popup = Some(popup);
        self.window = Some(window);
        self.start_terminal();
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEvent) {
        match ev {
            UserEvent::TermWakeup => {
                if !self.checks.term_ok
                    && self.terminal_lines().iter().any(|l| l.contains("UI0_TERM_OK 42"))
                {
                    self.checks.term_ok = true;
                    report!("term_ok_ms", "{}", self.t0.elapsed().as_millis());
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            UserEvent::PageLoaded => {
                report!("page_loaded_ms", "{}", self.t0.elapsed().as_millis());
                if !self.automation_started {
                    self.automation_started = true;
                    self.run_automation();
                }
            }
            UserEvent::Ipc(s) => {
                if let Some(rest) = s.strip_prefix("console:") {
                    self.checks.console.push(rest.to_string());
                } else {
                    report!("ipc", "{s}");
                }
            }
            UserEvent::EvalResult(tag, r) => match tag {
                "dom_read" => self.checks.dom_read = Some(r),
                "click" => self.checks.click = Some(r),
                "input" => self.checks.input = Some(r),
                _ => {}
            },
            UserEvent::Snapshot(r) => self.checks.snapshot = Some(r),
        }
        self.maybe_finish();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        if Some(id) == self.popup.as_ref().map(|p| p.id()) {
            if let WindowEvent::RedrawRequested = ev {
                self.redraw_popup();
            }
            return;
        }
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => self.redraw_main(),
            WindowEvent::Ime(ime) => {
                self.checks.ime_events.push(format!("{ime:?}"));
                match ime {
                    Ime::Preedit(s, _) => self.dispatch(Msg::ImePreedit(s)),
                    Ime::Commit(s) => self.dispatch(Msg::ImeCommit(s)),
                    _ => {}
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match &event.logical_key {
                    Key::Named(NamedKey::Backspace) => self.dispatch(Msg::Backspace),
                    _ => {
                        if let Some(t) = &event.text {
                            self.dispatch(Msg::KeyText(t.to_string()));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return; // about_to_wait runs again while the loop shuts down; report once
        }
        if let Some(at) = self.finish_at {
            if Instant::now() >= at {
                self.final_report();
                if let Some(t) = &self.terminal {
                    let _ = t.tx.send(PtyMsg::Shutdown);
                }
                el.exit();
            } else {
                el.set_control_flow(ControlFlow::WaitUntil(at));
            }
        } else if self.t0.elapsed() > Duration::from_secs(30) {
            report!("timeout", "checks incomplete after 30s");
            self.final_report();
            el.exit();
        } else {
            el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(250)));
        }
    }
}

/// Window-free checks: the Pruv-shaped text core (IME message sequence) and the terminal
/// (alacritty Term + PTY). Used when another screen test owns the display (UI0_HEADLESS=1).
#[derive(Clone)]
struct NoopListener;
impl EventListener for NoopListener {}

fn headless() {
    let mut s = TextState::default();
    for m in [
        Msg::KeyText("ab ".into()),
        Msg::ImePreedit("ㅎ".into()),
        Msg::ImePreedit("하".into()),
        Msg::ImePreedit("한".into()),
        Msg::ImeCommit("한".into()),
        Msg::ImePreedit("ㄱ".into()),
        Msg::ImePreedit("글".into()),
        Msg::ImeCommit("글".into()),
        Msg::Backspace,
    ] {
        update(&mut s, m);
    }
    let shown: String = view(&s).iter().skip(1).map(|r| r.text.as_str()).collect();
    report!("core_text", "{:?} cursor={} view_tail={:?}", s.committed, s.cursor, shown);
    report!("core_ok", "{}", s.committed == "ab 한" && s.cursor == s.committed.len());

    let t = Instant::now();
    let term = Arc::new(FairMutex::new(Term::new(TermConfig::default(), &TermSize::new(48, 30), NoopListener)));
    let opts = tty::Options {
        shell: Some(tty::Shell::new("/bin/sh".into(), vec![])),
        working_directory: None,
        drain_on_exit: false,
        env: [("PS1".to_string(), "ui0$ ".to_string()), ("LANG".to_string(), "en_US.UTF-8".to_string())].into_iter().collect(),
    };
    let ws = WindowSize { num_lines: 30, num_cols: 48, cell_width: 8, cell_height: 16 };
    let pty = tty::new(&opts, ws, 0).expect("pty");
    let lp = PtyLoop::new(term.clone(), NoopListener, pty, false, false).expect("pty loop");
    let tx = lp.channel();
    let _join = lp.spawn();
    let _ = tx.send(PtyMsg::Input(Cow::Borrowed("echo UI0_TERM_OK $((6*7)) 한글\n".as_bytes())));
    let mut ok = false;
    while t.elapsed() < Duration::from_secs(10) && !ok {
        std::thread::sleep(Duration::from_millis(20));
        let g = term.lock();
        let mut line = String::new();
        let mut last = None;
        for ind in g.grid().display_iter() {
            if last != Some(ind.point.line) {
                if line.contains("UI0_TERM_OK 42 한글") && !line.contains("echo") {
                    ok = true;
                }
                line.clear();
                last = Some(ind.point.line);
            }
            if !ind.cell.flags.contains(alacritty_terminal::term::cell::Flags::WIDE_CHAR_SPACER) {
                line.push(ind.cell.c);
            }
        }
    }
    if !ok {
        let g = term.lock();
        let all: String = g.grid().display_iter().map(|i| i.cell.c).collect();
        report!("term_grid", "{:?}", all.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    report!("term_ok", "{} ms={}", ok, t.elapsed().as_millis());
    let _ = tx.send(PtyMsg::Shutdown);
}

fn main() {
    let t0 = Instant::now();
    report!("pid", "{}", std::process::id());
    report!("start_epoch_ms", "{}", epoch_ms());
    if std::env::var("UI0_HEADLESS").as_deref() == Ok("1") {
        headless();
        report!("exit", "ok");
        return;
    }
    let el = EventLoop::<UserEvent>::with_user_event().build().expect("event loop");
    let proxy = el.create_proxy();
    let mut app = App::new(proxy, t0);
    el.run_app(&mut app).expect("run");
    report!("exit", "ok");
}
