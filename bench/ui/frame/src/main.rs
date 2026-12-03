//! UI2 demo and perf harness: the platform glue around `ui2_frame::core`.
//! Per OS event: translate to `Msg` -> `update` -> run `Cmd`s -> `view` -> draw the `Frame` with vello.
//!
//! Env (all optional):
//!   UI2_SIZE=WxH        logical window size (default 1920x1080; 3840x2160 physical on a scale-2 4K display)
//!   UI2_MSGS=n          demo messages (default 3000)
//!   UI2_BENCH_FRAMES=n  after the warm-up, auto-scroll the message list for n frames, then exit
//!   UI2_IME_SIM=1       inject a Korean IME preedit/commit sequence through `update` once fonts are ready
//!   UI2_SHOT=path.png   save a screenshot of the rendered frame (GPU readback) before the bench
//!   UI2_OUT=path.json   write the result JSON there (always printed as one `UI2_RESULT` line)
//!   UI2_VSYNC=1         present with Fifo instead of AutoNoVsync
//!   UI2_HOLD_MS=n       in interactive mode, exit after n ms

mod text;

use std::sync::Arc;
use std::time::Instant;
use text::{Fonts, TextCache};
use ui2_frame::core::{self, Cmd, DrawOp, ImeEv, KeyEv, Msg, State};
use ui2_frame::layout::{Point, Size};
use vello::kurbo::{Affine, RoundedRect};
use vello::peniko::{Color, Fill};
use vello::util::{RenderContext, RenderSurface};
use vello::wgpu;
use vello::{AaConfig, Renderer, RendererOptions, Scene};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

enum UserEv {
    Fonts(Box<Fonts>),
}

fn env_u64(k: &str) -> Option<u64> {
    std::env::var(k).ok().and_then(|v| v.parse().ok())
}

fn ms(t0: Instant) -> f64 {
    t0.elapsed().as_secs_f64() * 1e3
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    WaitFonts,
    Settle(u32),
    Bench(u64),
    Done,
}

struct Gpu {
    surface: RenderSurface<'static>,
    renderer: Renderer,
}

struct App {
    t0: Instant,
    proxy: Option<EventLoopProxy<UserEv>>,
    state: State,
    window: Option<Arc<Window>>,
    rcx: RenderContext,
    gpu: Option<Gpu>,
    scene: Scene,
    fonts: Option<Box<Fonts>>,
    cache: TextCache,
    scale: f64,
    cursor: Point,
    frame_no: u64,
    phase: Phase,
    bench_frames: u64,
    ime_sim: bool,
    shot: Option<String>,
    shot_done: bool,
    scroll_dir: f64,
    // Timings in ms from `main`.
    t_window: f64,
    t_gpu: f64,
    t_first_frame: f64,
    t_fonts: f64,
    t_first_text: f64,
    font_load_ms: f64,
    t_web_start: Option<f64>,
    // Per-frame samples in microseconds: update, view, scene build, render+present+gpu wait, total.
    samples: Vec<[f64; 5]>,
    rss_shot: u64,
    adapter: String,
    phys: (u32, u32),
}

impl App {
    fn run_cmds(&mut self, cmds: Vec<Cmd>) {
        let Some(w) = self.window.clone() else { return };
        for c in cmds {
            match c {
                Cmd::SetImeAllowed(on) => w.set_ime_allowed(on),
                Cmd::SetImeArea(r) => w.set_ime_cursor_area(LogicalPosition::new(r.x, r.y), LogicalSize::new(r.w, r.h)),
                Cmd::StartWebPane(id, _r) => {
                    // UI2: lazy start is a placeholder slot; the webview host (wry) is created here in UI4.
                    self.t_web_start = Some(ms(self.t0));
                    eprintln!("UI2 web pane {id} requested at {:.0} ms (placeholder)", ms(self.t0));
                }
                Cmd::RequestFrame => w.request_redraw(),
                Cmd::Quit => {}
            }
        }
    }

    fn send(&mut self, m: Msg) {
        let cmds = core::update(&mut self.state, m);
        self.run_cmds(cmds);
    }

    fn ime_sim(&mut self) {
        // Same event sequence winit delivered from the real OS IMEs in UI1 (section 10), then a visible preedit.
        let seq: [(&str, bool); 10] = [
            ("ㅎ", false), ("하", false), ("한", false), ("", false), ("한", true),
            ("ㄱ", false), ("그", false), ("글", false), ("", false), ("글", true),
        ];
        self.send(Msg::Ime(ImeEv::Enabled));
        for (t, commit) in seq {
            let ev = if commit { ImeEv::Commit(t.into()) } else { ImeEv::Preedit(t.into(), None) };
            self.send(Msg::Ime(ev));
        }
        self.send(Msg::Key(KeyEv::Char(" 입력 ok ".into())));
        self.send(Msg::Ime(ImeEv::Preedit("테".into(), Some((0, 3)))));
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_none() {
            return;
        }
        let ta = Instant::now();
        // Steady scroll drives the real input path: a wheel message routed by the core.
        if let Phase::Bench(_) = self.phase {
            let p = Point { x: 600.0, y: 300.0 };
            let before = self.state.chat_scroll;
            self.send(Msg::Wheel(p, 8.0 * self.scroll_dir));
            if self.state.chat_scroll == before {
                self.scroll_dir = -self.scroll_dir;
            }
        }
        self.send(Msg::Tick(self.frame_no));
        let tb = Instant::now();
        let frame = core::view(&self.state);
        let tc = Instant::now();

        self.scene.reset();
        self.cache.begin_frame();
        let xf = Affine::scale(self.scale);
        let mut measured = Vec::new();
        let mut drew_text = false;
        for op in &frame.ops {
            match op {
                DrawOp::Rect { r, color } => {
                    let rect = vello::kurbo::Rect::new(r.x, r.y, r.x + r.w, r.y + r.h);
                    self.scene.fill(Fill::NonZero, xf, rgba(*color), None, &rect);
                }
                DrawOp::RoundRect { r, radius, color } => {
                    let rr = RoundedRect::new(r.x, r.y, r.x + r.w, r.y + r.h, *radius);
                    self.scene.fill(Fill::NonZero, xf, rgba(*color), None, &rr);
                }
                DrawOp::Text { key, text, origin, max_w, size, color, mono } => {
                    if let Some(f) = self.fonts.as_mut() {
                        drew_text = true;
                        if let Some(m) = self.cache.draw(
                            f, &mut self.scene, xf, *key, text, origin.x, origin.y, *max_w, *size, *color, *mono,
                        ) {
                            measured.push(m);
                        }
                    }
                }
                DrawOp::ClipPush(r) => {
                    let rect = vello::kurbo::Rect::new(r.x, r.y, r.x + r.w, r.y + r.h);
                    self.scene.push_clip_layer(Fill::NonZero, xf, &rect);
                }
                DrawOp::ClipPop => self.scene.pop_layer(),
            }
        }
        let td = Instant::now();

        let gpu = self.gpu.as_mut().unwrap();
        let dh = &self.rcx.devices[gpu.surface.dev_id];
        let (w, h) = (gpu.surface.config.width, gpu.surface.config.height);
        let params = vello::RenderParams {
            base_color: Color::from_rgba8(0x1e, 0x1f, 0x24, 0xff),
            width: w,
            height: h,
            antialiasing_method: AaConfig::Area,
        };
        gpu.renderer
            .render_to_texture(&dh.device, &dh.queue, &self.scene, &gpu.surface.target_view, &params)
            .expect("render");
        let st = match gpu.surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Some(t),
            _ => None,
        };
        if let Some(st) = st {
            let view = st.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut enc = dh.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            gpu.surface.blitter.copy(&dh.device, &mut enc, &gpu.surface.target_view, &view);
            dh.queue.submit([enc.finish()]);
            dh.queue.present(st);
        } else {
            self.rcx.configure_surface(&gpu.surface);
        }
        let _ = dh.device.poll(wgpu::PollType::wait_indefinitely());
        let te = Instant::now();

        self.frame_no += 1;
        if self.t_first_frame == 0.0 {
            self.t_first_frame = ms(self.t0);
        }
        if drew_text && self.t_first_text == 0.0 {
            self.t_first_text = ms(self.t0);
        }
        let us = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1e6;
        if let Phase::Bench(_) = self.phase {
            self.samples.push([us(ta, tb), us(tb, tc), us(tc, td), us(td, te), us(ta, te)]);
        }
        for m in measured {
            if m.key & core::KIND_MASK == core::K_MSG
                || m.key & core::KIND_MASK == core::K_INPUT
                || m.key & core::KIND_MASK == core::K_PREEDIT
            {
                self.send(Msg::TextMeasured(m.key, m.w, m.h));
            }
        }
        self.advance(el);
    }

    fn advance(&mut self, el: &ActiveEventLoop) {
        let w = self.window.clone().unwrap();
        self.phase = match self.phase {
            Phase::WaitFonts => {
                if self.fonts.is_some() {
                    if self.ime_sim {
                        self.ime_sim();
                    }
                    Phase::Settle(0)
                } else {
                    Phase::WaitFonts
                }
            }
            Phase::Settle(n) if n < 30 => Phase::Settle(n + 1),
            Phase::Settle(_) => {
                if let (Some(path), false) = (self.shot.clone(), self.shot_done) {
                    self.screenshot(&path);
                    self.shot_done = true;
                    self.rss_shot = rss();
                }
                if self.bench_frames > 0 {
                    Phase::Bench(0)
                } else {
                    Phase::Done
                }
            }
            Phase::Bench(n) if n + 1 < self.bench_frames => Phase::Bench(n + 1),
            Phase::Bench(_) => {
                self.finish(el);
                Phase::Done
            }
            Phase::Done => Phase::Done,
        };
        match self.phase {
            Phase::Done if self.bench_frames == 0 && self.shot.is_some() => self.finish(el),
            Phase::Done => {}
            _ => w.request_redraw(),
        }
    }

    fn screenshot(&mut self, path: &str) {
        let gpu = self.gpu.as_ref().unwrap();
        let dh = &self.rcx.devices[gpu.surface.dev_id];
        let (w, h) = (gpu.surface.config.width, gpu.surface.config.height);
        let row = (w * 4).div_ceil(256) * 256;
        let buf = dh.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = dh.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        enc.copy_texture_to_buffer(
            gpu.surface.target_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        dh.queue.submit([enc.finish()]);
        buf.map_async(wgpu::MapMode::Read, .., |r| r.expect("map"));
        let _ = dh.device.poll(wgpu::PollType::wait_indefinitely());
        let data = buf.get_mapped_range(..).expect("mapped");
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let s = (y * row) as usize;
            px.extend_from_slice(&data[s..s + (w * 4) as usize]);
        }
        let file = std::fs::File::create(path).expect("shot file");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&px).unwrap();
        eprintln!("UI2 screenshot {path} {w}x{h}");
    }

    fn finish(&mut self, el: &ActiveEventLoop) {
        let pct = |col: usize, p: f64| -> f64 {
            let mut v: Vec<f64> = self.samples.iter().map(|s| s[col]).collect();
            if v.is_empty() {
                return 0.0;
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[((v.len() as f64 - 1.0) * p).round() as usize] / 1e3
        };
        let mut cols = String::new();
        for (i, name) in ["update", "view", "scene", "render", "frame"].iter().enumerate() {
            cols.push_str(&format!(
                "\"{name}_ms\":{{\"p50\":{:.3},\"p95\":{:.3},\"max\":{:.3}}},",
                pct(i, 0.5),
                pct(i, 0.95),
                pct(i, 1.0)
            ));
        }
        let mib = |b: u64| b as f64 / 1048576.0;
        let json = format!(
            "{{\"os\":\"{}\",\"adapter\":\"{}\",\"physical\":[{},{}],\"scale\":{},\"messages\":{},\
\"startup_ms\":{{\"window\":{:.1},\"gpu_ready\":{:.1},\"first_frame\":{:.1},\"fonts_ready\":{:.1},\"font_load\":{:.1},\"first_text_frame\":{:.1}}},\
\"frames\":{},{}\"text_cache_misses\":{},\"rss_mib\":{{\"after_shot\":{:.1},\"after_bench\":{:.1}}}}}",
            std::env::consts::OS,
            self.adapter.replace('"', "'"),
            self.phys.0,
            self.phys.1,
            self.scale,
            self.state.messages.len(),
            self.t_window,
            self.t_gpu,
            self.t_first_frame,
            self.t_fonts,
            self.font_load_ms,
            self.t_first_text,
            self.samples.len(),
            cols,
            self.cache.misses,
            mib(self.rss_shot),
            mib(rss())
        );
        println!("UI2_RESULT {json}");
        if let Ok(p) = std::env::var("UI2_OUT") {
            std::fs::write(p, &json).expect("write UI2_OUT");
        }
        el.exit();
    }
}

fn rgba(c: u32) -> Color {
    Color::from_rgba8((c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn rss() -> u64 {
    memory_stats::memory_stats().map(|m| m.physical_mem as u64).unwrap_or(0)
}

/// Vello's helper target lacks COPY_SRC; recreate it so the screenshot can read it back.
fn readable_target(dev: &wgpu::Device, s: &mut RenderSurface<'static>) {
    let t = dev.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui2 target"),
        size: wgpu::Extent3d { width: s.config.width, height: s.config.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_formats: &[],
    });
    s.target_view = t.create_view(&wgpu::TextureViewDescriptor::default());
    s.target_texture = t;
}

impl ApplicationHandler<UserEv> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (lw, lh) = std::env::var("UI2_SIZE")
            .ok()
            .and_then(|v| v.split_once('x').map(|(a, b)| (a.parse().ok(), b.parse().ok())))
            .and_then(|(a, b)| Some((a?, b?)))
            .unwrap_or((1920.0, 1080.0));
        let attrs = Window::default_attributes().with_title("Pruv UI2 frame demo").with_inner_size(LogicalSize::new(lw, lh));
        let w = Arc::new(el.create_window(attrs).expect("window"));
        self.t_window = ms(self.t0);
        self.scale = w.scale_factor();
        let size = w.inner_size();
        self.phys = (size.width, size.height);
        let pm = if std::env::var("UI2_VSYNC").is_ok() { wgpu::PresentMode::Fifo } else { wgpu::PresentMode::AutoNoVsync };
        let mut surface = pollster::block_on(self.rcx.create_surface(w.clone(), size.width, size.height, pm)).expect("surface");
        let dh = &self.rcx.devices[surface.dev_id];
        let info = dh.adapter().get_info();
        self.adapter = format!("{} ({:?})", info.name, info.backend);
        readable_target(&dh.device, &mut surface);
        let renderer = Renderer::new(
            &dh.device,
            RendererOptions { antialiasing_support: vello::AaSupport::area_only(), ..Default::default() },
        )
        .expect("renderer");
        self.gpu = Some(Gpu { surface, renderer });
        self.t_gpu = ms(self.t0);
        self.window = Some(w.clone());
        let logical = size.to_logical::<f64>(self.scale);
        self.send(Msg::Resize(Size { w: logical.width, h: logical.height }));
        self.send(Msg::Click(Point { x: logical.width * 0.4, y: logical.height - 40.0 })); // focus the input
        w.request_redraw();
        let _ = self.proxy.take(); // the font thread owns its own proxy clone
    }

    fn user_event(&mut self, _el: &ActiveEventLoop, ev: UserEv) {
        match ev {
            UserEv::Fonts(f) => {
                self.t_fonts = ms(self.t0);
                self.font_load_ms = f.load_ms;
                self.fonts = Some(f);
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(sz) => {
                if sz.width == 0 || sz.height == 0 {
                    return;
                }
                self.phys = (sz.width, sz.height);
                if let Some(gpu) = self.gpu.as_mut() {
                    self.rcx.resize_surface(&mut gpu.surface, sz.width, sz.height);
                    readable_target(&self.rcx.devices[gpu.surface.dev_id].device, &mut gpu.surface);
                }
                let l = sz.to_logical::<f64>(self.scale);
                self.send(Msg::Resize(Size { w: l.width, h: l.height }));
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => self.scale = scale_factor,
            WindowEvent::RedrawRequested => self.redraw(el),
            WindowEvent::CursorMoved { position, .. } => {
                let l = position.to_logical::<f64>(self.scale);
                self.cursor = Point { x: l.x, y: l.y };
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.send(Msg::Click(self.cursor));
                self.request();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => -y as f64 * 40.0,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => -y / self.scale,
                };
                self.send(Msg::Wheel(self.cursor, dy));
                self.request();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let k = match &event.logical_key {
                    Key::Named(NamedKey::Enter) => Some(KeyEv::Enter),
                    Key::Named(NamedKey::Backspace) => Some(KeyEv::Backspace),
                    Key::Named(NamedKey::ArrowUp) => Some(KeyEv::Up),
                    Key::Named(NamedKey::ArrowDown) => Some(KeyEv::Down),
                    Key::Named(NamedKey::PageUp) => Some(KeyEv::PageUp),
                    Key::Named(NamedKey::PageDown) => Some(KeyEv::PageDown),
                    Key::Named(NamedKey::Home) => Some(KeyEv::Home),
                    Key::Named(NamedKey::End) => Some(KeyEv::End),
                    Key::Named(NamedKey::Space) => Some(KeyEv::Char(" ".into())),
                    _ => event.text.as_ref().map(|t| KeyEv::Char(t.to_string())),
                };
                if let Some(k) = k {
                    self.send(Msg::Key(k));
                    self.request();
                }
            }
            WindowEvent::Ime(ime) => {
                let ev = match ime {
                    winit::event::Ime::Enabled => ImeEv::Enabled,
                    winit::event::Ime::Preedit(t, c) => ImeEv::Preedit(t, c),
                    winit::event::Ime::Commit(t) => ImeEv::Commit(t),
                    winit::event::Ime::Disabled => ImeEv::Disabled,
                };
                self.send(Msg::Ime(ev));
                self.request();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if let Some(hold) = env_u64("UI2_HOLD_MS") {
            if self.bench_frames == 0 && self.shot.is_none() && ms(self.t0) > hold as f64 {
                el.exit();
            }
        }
    }
}

impl App {
    fn request(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    let t0 = Instant::now();
    let el = EventLoop::<UserEv>::with_user_event().build().expect("event loop");
    el.set_control_flow(ControlFlow::Wait);
    let proxy = el.create_proxy();
    // Font database off the first-frame path (UI_SPEC 10.3 carried item).
    let fp = proxy.clone();
    std::thread::spawn(move || {
        let f = text::load_fonts();
        let _ = fp.send_event(UserEv::Fonts(Box::new(f)));
    });
    let n = env_u64("UI2_MSGS").unwrap_or(3000) as usize;
    let mut app = App {
        t0,
        proxy: Some(proxy),
        state: core::new_state(Size { w: 1920.0, h: 1080.0 }, n),
        window: None,
        rcx: RenderContext::new(),
        gpu: None,
        scene: Scene::new(),
        fonts: None,
        cache: TextCache::default(),
        scale: 1.0,
        cursor: Point::default(),
        frame_no: 0,
        phase: Phase::WaitFonts,
        bench_frames: env_u64("UI2_BENCH_FRAMES").unwrap_or(0),
        ime_sim: std::env::var("UI2_IME_SIM").is_ok(),
        shot: std::env::var("UI2_SHOT").ok(),
        shot_done: false,
        scroll_dir: 1.0,
        t_window: 0.0,
        t_gpu: 0.0,
        t_first_frame: 0.0,
        t_fonts: 0.0,
        t_first_text: 0.0,
        font_load_ms: 0.0,
        t_web_start: None,
        samples: Vec::new(),
        rss_shot: 0,
        adapter: String::new(),
        phys: (0, 0),
    };
    el.run_app(&mut app).expect("run");
}
