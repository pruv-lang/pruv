# Pruv native UI library: design (UI0)

Status: design draft from bundle UI0 (2026-11-29). Probe code: bench/ui/probe0/.

## 1. Goal and layer boundary

The goal is a Lair desktop app without Electron whose screen code is written in Pruv, on a UI framework we own (no
GPUI or other third-party app framework). The framework is written first in hand Rust in the exact shape Pruv can
express, then ported to Pruv once the needed language bundles land.

| Layer | Owner | Contents | Language |
|---|---|---|---|
| App core | us | state, `Msg` enums, `update`, `view`, screen (element) tree, focus, routing of input to widgets | hand Rust now, Pruv later |
| Layout | us | box/flex/stack layout, sizes, scroll offsets, hit testing | hand Rust now, Pruv later (needs f64, P18) |
| Widgets | us | button, text input, virtual-scroll list, tabs, split pane, menu, tooltip | hand Rust now, Pruv later |
| Editor core | us | text buffer, cursor, selection, undo/redo, diff | hand Rust now, Pruv later |
| Platform glue | borrowed crates plus a thin adapter | windows and input (winit), drawing (wgpu + vello), text shaping and IME (parley or cosmic-text), accessibility (AccessKit), terminal (alacritty_terminal), browser pane (wry), highlighting (tree-sitter) | Rust, stays Rust |

The boundary rule: everything above the glue is plain data in, plain data out. The glue owns every OS handle, every
callback and every crate type; the core never sees them.

## 2. Packages and dependency direction

| Package | Contents | May depend on |
|---|---|---|
| `pruv-ui` (public) | app core, layout, widgets, editor core, the draw-list and event types | the Pruv standard library only |
| `lair-screens` (Lair only) | Lair's state, messages, screens (chat, files, terminal pane, browser pane, settings) | `pruv-ui` |
| `pruv-ui-host` (platform glue, Rust) | the event loop, the renderer, text shaping, IME, AccessKit tree, terminal and webview hosts | the borrowed crates; calls `pruv-ui`/`lair-screens` entries through the P12 host ABI |

Direction is one way: `lair-screens -> pruv-ui`, and `pruv-ui-host -> (pruv-ui, lair-screens)` through host entries.
`pruv-ui` never names Lair, and neither Pruv package names a crate of the glue. `pruv-ui` is meant to be the first
official Pruv UI library that other Pruv apps use, so nothing Lair-specific goes into it.

## 3. API shape (Pruv side)

Constraints: no stored closures, no globals, no `dyn`, no traits needed for the first version (P14 later adds
`Widget`-style conformance as static dispatch only). Events are values.

```
pub struct State { ... }                      // whole app state, owned by the host between calls
pub enum Msg { Key(KeyEv), Ime(ImeEv), Click(ElemId, Point), Scroll(ElemId, f64), Resize(Size),
               Tick(u64), TermOutput(PaneId), WebEvent(PaneId, WebEv), ... }

pub fn update(inout s: State, m: Msg) -> Vec<Cmd>   // pure state step; side effects come back as commands
pub fn view(s: State) -> Frame                       // read-only; builds the element tree and the draw list
```

- `Cmd` is an enum of requests to the host: `SetImeArea(Rect)`, `WriteTerm(PaneId, String)`, `WebEval(PaneId, u64,
  String)`, `WebNavigate(PaneId, String)`, `Clipboard(String)`, `RequestFrame`, `Quit`. Results come back as `Msg`
  values tagged with the request id (`u64`), never as callbacks.
- `Frame` is plain data: a flat element list (id, parent index, rect, role, label for AccessKit), a draw list
  (`Rect`, `RoundRect`, `Text(run id, origin, color)`, `Clip`, `Image`) and native-pane slots (`TermPane(PaneId,
  Rect)`, `WebPane(PaneId, Rect)`) that the host fills with real views. Text runs carry string and style; shaping
  happens in the glue, and the glue returns measured sizes through a `Msg::TextMeasured` or a pre-measure host call.
- Widgets are functions plus state structs, not objects: `button(id, label) -> Elem`, `list_view(ListState, rows)`,
  `on_list_msg(inout ListState, ListMsg)`. A widget's messages are an enum nested in the app's `Msg`
  (`Msg::Files(ListMsg)`), so routing is a `match`.
- Hit testing and focus are core logic over `Frame`; the glue only reports raw pointer and key events.

### How events cross the host boundary

Per OS event the glue does: translate to `Msg` -> call `update(&mut State, msg)` -> run returned `Cmd`s -> if
needed call `view(&State)` -> diff/upload the draw list. One crossing for update, one for view per frame.

| Value | P12 position it needs | Bundle |
|---|---|---|
| `&mut State` held by the host | first `inout` parameter, public non-generic struct with no invariant (R-6p-8) | Rust: P12c (done); LLVM: P12g-2 |
| `Msg` with payloads (`String`, nested enums) | owned enum parameter | value payloads cross today; owned payloads (`String`, `Vec`) as a parameter: Rust not yet listed (only owned enum results, R-6f-3), LLVM P12g-2 plus P12g-1b. Until then `Msg` payloads stay scalar and text goes as a separate `String`/`[u16]` argument |
| `Vec<Cmd>` result | owned `Vec` of enum results | Rust: P12c; LLVM: P12g-2 |
| `Frame` result (`Vec<Elem>`, `Vec<DrawOp>`) | `Vec<pub struct>` result on the P12f descriptor (`pruv_owned_v1`, element = LLVM layout) | Rust: P12c; LLVM: P12g-2 |
| text in UTF-8 / UTF-16 offsets | `String`, `[u8]`, `[u16]` | P12a, P12d, P12g-1b |
| tuples like `(PaneId, String)` | owned tuple components | P12g-3 |

Call direction is host -> Pruv only: `trusted rust fn` (Pruv -> host) takes no user struct, enum or `inout` state, so the core never calls the glue; it returns `Cmd` values instead.

State invariants: the host cannot build or hold state that carries an invariant (P12c keeps that rejected). The checks of section 4 therefore sit on widget state inside `State` that only Pruv code writes; the host-visible `State` stays invariant-free, or the invariant moves into a `requires` that the entry checks on every call.

The first port targets the Rust backend (the glue is Rust, so the Rust-host entries of P12a–P12c are enough). The
LLVM path uses the P12f owned-buffer ABI v1 descriptor `{data, len, cap}` and needs P12g-2/-3 for structs, enums and
tuples. Cost target per crossing: O(1) descriptor handoff, zero copies of the draw list (the host reads it in place
and frees it with `pruv_owned_free_v1`).

## 4. Checks a proof can remove

The hand-Rust frame keeps these as runtime checks; in Pruv each is a `requires`/invariant the prover discharges, so the
check and its panic path disappear.

| Check | Invariant | Where |
|---|---|---|
| cursor and selection in range | `0 <= anchor, head <= buf.len()`, and on a char boundary | editor core, text input |
| undo stack index | `0 <= undo_pos <= undo.len()` | editor core |
| layout size sums | children sizes plus gaps `<= parent size` (after clamping), no negative sizes | layout (needs P18 f64 facts; P18b for sums) |
| list indices | `first_visible <= last_visible < rows.len()`, `selected < rows.len()` when set | virtual-scroll list, tabs |
| element tree links | `parent index < own index` in the flat element list, ids unique | `Frame` |
| draw-list clip stack balance | every `Clip` push has a pop | `view` |
| split ratios | `0 <= ratio <= 1` and both panes `>= min size` | split pane |
| message routing | widget id in a `Msg` refers to a live element | routing |

## 5. Trusted base (platform glue)

Trusted, unverified Rust: winit, wgpu, vello, parley or cosmic-text, AccessKit, alacritty_terminal, wry (WKWebView /
WebView2 / WebKitGTK), tree-sitter, and our adapter. Rules for keeping it thin:

- The adapter only translates: OS event -> `Msg`, `Cmd` -> crate call, `Frame` -> renderer calls. No app decisions,
  no state beyond handles and caches keyed by ids from the core.
- Callbacks (wry IPC, eval results, terminal wakeups, IME) are turned into `Msg` values on the event-loop proxy at once;
  closures never escape into the core.
- Each borrowed crate sits behind one small module with a fixed list of operations, so a crate can be swapped
  (for example parley vs cosmic-text) without touching Pruv code.
- Line count of the adapter is tracked as a number; growth needs a reason.

## 6. What each language bundle unlocks

| Bundle | Unlocks for the UI port |
|---|---|
| P12 finish (P12g-1b, P12g-2, P12g-3, P12h) | `String`, `Vec<struct>`, owned enums, state and tuples across the LLVM host boundary; Rust host already works (P12c) |
| P16 mutable traversal | in-place updates of element lists, list rows and buffers (`iter_mut`, `retain`, `drain`, map `entry`) |
| P17 text | number formatting and parsing for labels, sizes and status lines |
| P18a f64 | layout, scroll, pointer coordinates, animations |
| Minimum line for a first real Pruv screen | P12 finish + P16 + P17 + P18a |
| P14 traits | widget conformance and `Eq`/`Ord` on ids, static dispatch only |
| P15 iterators | `map`/`filter` over rows without hand loops |
| P13 closures (non-escaping) | local helpers inside `view`; stored closures stay out by design |
| P18b f64 range contracts | proving the layout size-sum invariants of section 4 |
| P19 search and sort | sorted lists, binary search in virtual scrolling and line tables |

## 7. Stage plan

| Stage | Content | Exit |
|---|---|---|
| UI0 | Mac risk probe: text + IME wiring, terminal, webview automation, overlay, startup/RSS (bench/ui/probe0) | section 9 |
| UI1 | the same probe on Windows (WebView2, menu occlusion) and Linux (X11 and Wayland, WebKitGTK), plus real Korean typing in the VMs | section 10 |
| UI2 | hand-Rust frame: app core, layout, glue on wgpu+vello, in the section 3 shape | a demo screen and the perf baseline |
| UI3 | hand-Rust widgets and editor core; AccessKit tree | widget gallery, accessibility check |
| UI4 | hand-Rust Lair screens on the frame next to Electron Lair | feature parity list, startup/memory numbers |
| UI5 | Pruv port of `pruv-ui`, then `lair-screens`, once the minimum line of section 6 is done | 1.0x of the hand-Rust frame |

## 8. Performance targets

- Pruv `pruv-ui` and `lair-screens` run at 1.0x of the hand-Rust frame or better (update, view and frame time); the
  project rule of 1.0x as the floor applies.
- Against Electron Lair: time to first window at most 1/3 of Electron's, and total RSS of the app process tree at most
  1/2 of Electron's with the same screens open, counting WebKit helper processes of the browser pane.
- Frame budget: 60 fps (16.6 ms) on a 4K display for update + view + draw in steady scrolling.

## 9. Probe 0 results

Mac16,10 (4K display, scale 2), macOS 26.5, release build of bench/ui/probe0 (winit 0.30.13, softbuffer 0.4.8,
cosmic-text 0.19.0, wry 0.58.2, alacritty_terminal 0.26.0, objc2 0.6). Windowed run 2026-11-29 with
`UI0_HOLD_SECS=8`; every action is driven inside the process (no screen clicks, no paste, no input-source change).
Window-free checks also run with `UI0_HEADLESS=1`.

| Item | Result | Method / measured value |
|---|---|---|
| Build on macOS | pass | all five crates in one binary (wry on objc2 0.6 and winit on objc2 0.5 coexist), 95 s cold release build |
| Webview DOM read | pass | `evaluate_script_with_callback` returns the JSON-encoded value (`"UI0 webview pane 웹뷰"`) |
| Webview click | pass | JS `element.click()` runs the page handler (counter 1, IPC `clicked` received); no native mouse event |
| Webview input | pass | JS sets `value` and dispatches `input`; page echo shows `typed 한글 ok`. Native key events into the webview are not covered |
| Webview screenshot | pass | `WKWebView takeSnapshotWithConfiguration:completionHandler:` via `WebViewExtMacOS::webview()`, TIFF -> PNG, 143,838 bytes; wry has no API for this |
| Webview console collection | pass | initialization script wraps `console.*` and posts through `window.ipc.postMessage`; got the page-load `log` plus `warn` and `error` from an eval |
| Overlay: parent-surface drawing under the webview | hidden (as expected) | the red square drawn by the window surface under the webview never shows; the WKWebView is a native child view on top |
| Overlay: borderless always-on-top window over the webview | visible (pass) | `WindowLevel::AlwaysOnTop` 100x80 window shows above the webview in `screencapture`; menus and tooltips over a webview must be separate windows |
| Startup, cold (first run from the external disk) | window 471 ms, first frame 964 ms, page loaded 1288 ms, all checks 1371 ms | from `main`; process launch to first frame 1406 ms. Font database load alone 215 ms |
| Startup, warm (second run) | first frame 323 ms, page loaded 414 ms, all checks 497 ms | |
| RSS during the hold | 240.1 MiB total | probe 158.2 MiB + WebKit GPU 32.0 + Networking 13.9 + WebContent 36.0 (`ps`, the three helpers started by the probe) |
| RSS reference: Electron Lair | 2048.2 MiB (12 processes) at the same time; 1324.5 MiB earlier in the day | installed Lair Preview app tree, `ps` only; the probe is about 12-18% of it (not the same screens) |
| IME (simulated) | pass | `setMarkedText:` then `insertText:` sent to winit's `NSView`: `Enabled`, `Preedit("ㅎ")`, `Preedit("하")`, `Preedit("한")`, `Preedit("")`, `Commit("한")`, same for `글`; text state `한글`, preedit drawn as its own amber run. Commit only follows marked text and `set_ime_allowed(true)` |
| Terminal (alacritty_terminal + PTY, /bin/sh) | pass | `UI0_TERM_OK 42` read from the grid 1017 ms after start (34 ms in the window-free run) |
| Terminal Hangul | pass only with `LANG=en_US.UTF-8` in the PTY env | without a UTF-8 locale the shell dropped the Hangul bytes; the glue must set the locale. Wide-char spacer cells must be skipped when reading text |
| Focus | probe took the foreground while running even with `with_active(false)`; focus returned to Lair on exit | a real app is foreground anyway; tests must expect this |

Verdict: pass. No blocker for the Mac platform layer. Gaps: webview click and input are synthesized in JS, not native
events; the IME check is simulated through the `NSTextInputClient` selectors, not typed with the OS input method.

Carried to UI1:
- Windows: WebView2 automation (`ExecuteScriptAsync`, `CapturePreviewAsync`, DevTools console), menu and tooltip
  occlusion over the WebView2 child (known airspace issue), ConPTY code page for Hangul.
- Linux: WebKitGTK on X11 and Wayland (child webview on Wayland needs a GTK container), IME via winit on both.
- Real Korean typing with the OS IME in the VMs, preedit placement through `set_ime_cursor_area`.
- Native (OS-level) click and key delivery into the webview, if automation needs trusted events.
- Font database load (215 ms here) is the largest cold-start item outside the webview; check it per OS.

## 10. Probe 1 results

Same probe (bench/ui/probe0) with OS glue behind `cfg`: WebView2 `CapturePreview` to PNG and IMM32 readback on Windows,
`gtk::init` plus GTK event pumping and the WebKitGTK `snapshot` to PNG on Linux, a PowerShell ConPTY shell on Windows,
a UTF-8 PTY locale on both. `UI1_NATIVE=1` adds an OS-level input plan after the in-process checks: click the page
button and the input, type `a b`, click the text pane, type `g k s r m f` and `space` with the OS Korean IME
(SendInput on Windows, `xdotool` on X11). Runs 2026-11-29 in Hyper-V VMs on the home PC, driven over SSH inside each
VM's own logged-in session; evidence files stay in the bundle notes (work/ui1/).

### 10.1 Windows

VM LairLowSpec-B348-20261027: 2 vCPU capped at 50%, 4 GB, Windows NT 10.0.26300, WebView2 158.0.4370.45,
1024x768 at scale 1. MSVC release build on the host PC, binary copied into the VM.

| Item | Result | Method / measured value |
|---|---|---|
| Build (x86_64-pc-windows-msvc) | pass | 1 m 45 s cold release build; added `webview2-com 0.39`, `windows 0.62` (the versions wry 0.58.2 uses) |
| Webview DOM read | pass | `"UI0 webview pane 웹뷰"` |
| Webview click | pass | JS click: counter 1, `trusted=false` |
| Webview input | pass | JS value + `input` event: `typed 한글 ok` |
| Webview screenshot | pass | `ICoreWebView2::CapturePreview` (PNG) into an `SHCreateMemStream` stream, read back: 9,266 bytes |
| Webview console collection | pass | same init-script hook as Mac: `log`, `warn`, `error` |
| Overlay: parent drawing under the webview | hidden (as expected) | the red square never shows; WebView2 child HWND covers it |
| Overlay: always-on-top window over the webview | visible (pass) | blue 100x80 popup drawn over WebView2 in the screen grab |
| Startup, cold (first run after VM boot) | font DB 1359 ms, window 1462 ms; webview not ready in 60 s | WebView2 controller creation dominates; `msedgewebview2` starts 0.5-0.7 s after launch |
| Startup, warm | font DB 172 ms, window 207 ms, webview 53.6 s, first frame 54.3 s, page loaded 55.4 s, all checks 56.0 s | 51-54 s in four runs; `--no-proxy-server` same (51.0 s); `--disable-gpu` worse (not ready in 90 s) |
| RSS at all checks | 399.5 MiB, 10 processes | probe + 6 `msedgewebview2` + `powershell` + `conhost`; peak 426.1 MiB with the native plan |
| Terminal (ConPTY, `powershell.exe -NoLogo -NoProfile`) | pass | `UI0_TERM_OK 42` in 2211 ms (window-free run, 97.5 MiB peak) |
| Terminal Hangul | pass | `UI0_TERM_OK 42 한글` read from the grid; no code page setting needed with PowerShell on ConPTY |
| Native click into the webview | pass | `SetCursorPos` + `SendInput`: page sees `clicked trusted=true`, counter 2 |
| Native keys into the webview | pass | `SendInput` VK keys: `key a trusted=true`, `key b trusted=true`, echo ends with `ab` |
| IME, real (Microsoft Korean IME) | pass | after adding ko-KR to the user language list: `Preedit ㅎ/하/한`, `Commit 한`, `Preedit ㄱ/그/글`, `Commit 글`; text state `한글 ` |
| IME candidate placement | pass | IMM32 readback: candidate form `CFS_EXCLUDE` at (8,120), area (8,120)-(18,140) = `set_ime_cursor_area` (8,120, 10x20); composition form at (8,140) |

The 50 s WebView2 start is a property of this low-spec VM right after boot (Defender scan, about 44% CPU load), not
of the probe: it is not the proxy and not the GPU path. It needs a re-measure on a normal Windows machine before any
startup target is judged.

### 10.2 Linux

VM LairLinuxStudio-20261009: Ubuntu 24.04, GNOME session on **Wayland** (gdm auto-login, Xwayland on demand), 1024x768
at scale 1, WebKitGTK 2.52.6 (webkit2gtk-4.1), GTK 3.24.41, IBus with `ibus-hangul`. Release build inside the VM.
"X11" below is the X11 protocol through Xwayland (`DISPLAY=:0`, `GDK_BACKEND=x11`); no Xorg session was started.

| Item | X11 (Xwayland) | Wayland (native) |
|---|---|---|
| Build | pass, 83 s cold release build; added `gtk 0.19`, `webkit2gtk 3` (v2_38), `cairo-rs 0.22` (png); apt: `libwebkit2gtk-4.1-dev libgtk-3-dev build-essential pkg-config` | same binary |
| Webview child | pass (`build_as_child` on the winit X11 window) | fail: `the window handle kind is not supported`; needs `build_gtk` with a GTK container |
| Webview DOM read / click / input | pass / pass (JS, `trusted=false`) / pass | not run (no webview) |
| Webview screenshot | pass, `webkit2gtk::WebView::snapshot` -> cairo `ImageSurface` -> PNG, 10,462 bytes | not run |
| Webview console collection | pass (`log`, `warn`, `error`) | not run |
| Overlay: parent drawing under the webview | hidden (as expected) in the window grab | not run |
| Overlay: always-on-top window over the webview | not verified: root-window grab fails on rootless Xwayland, the window grab shows only the main window | not run |
| Startup, cold (first run after build) | font DB 180 ms, window 194 ms, webview 391 ms, first frame 406 ms, page loaded 690 ms, all checks 716 ms | window 36 ms, first frame 113 ms (no webview) |
| Startup, warm | font DB 6-7 ms, window 17 ms, webview 113-124 ms, first frame 128-161 ms, page loaded 292 ms | |
| RSS at all checks | 470.9 MiB, 4 processes (probe + `WebKitWebProcess` + `WebKitNetworkProcess` + `sh`); peak 493 MiB | 64.8 MiB peak without a webview |
| Terminal (`/bin/sh`, `LANG=C.UTF-8`) | pass, 21 ms window-free, 150-434 ms windowed | pass |
| Terminal Hangul | pass | pass |
| Native click into the webview | pass, `xdotool click` (XTEST works on Xwayland without a prompt): `clicked trusted=true`, counter 2 | not run: no XTEST; needs uinput (`ydotool`) or the RemoteDesktop portal with user consent |
| Native keys into the webview | fail: keys after a native click do not reach the page, also after `WebView::focus()`; X input focus stays on the winit toplevel | not run |
| IME, real (IBus Hangul over XIM) | pass with `XMODIFIERS=@im=ibus`, engine `hangul`, `Hangul` key: `Preedit ㅎ/하/한`, `Commit 한`, `Preedit ㄱ/그/글`, `Commit 글`; preedit `글` drawn in the text pane | not run (no key injection) |
| IME candidate placement | not checkable here: IBus runs with `--panel disable` and Hangul input has no candidate window (only Hanja) | not run |

### 10.3 Verdict and carried to UI2

Verdict: pass with three platform gaps, none blocking UI2. Real Korean IME typing (the UI0 gap) works through winit
on Windows and X11 with the same `Preedit`/`Commit` sequence as the simulated Mac run, and the Windows candidate window
follows `set_ime_cursor_area`. Terminal and Hangul work on all three OSes. Gaps: (1) wry cannot embed a child webview
in a winit window on Wayland; (2) native key delivery into the WebKitGTK child fails on X11; (3) WebView2 startup on
the low-spec VM is about 50 s and is not yet measured on normal hardware.

Carried to UI2:
- Linux Wayland: the browser pane needs its own GTK path (`build_gtk` in a GTK container/window, or a GTK-owned
  toplevel); decide whether the frame owns a GTK window on Linux or the webview lives in a separate surface.
- Linux X11 keyboard focus: route key focus into the reparented GTK webview window (XSetInputFocus on its XID, or
  forward key events) when the user clicks the browser pane; JS automation is unaffected.
- WebView2 startup: re-measure on a normal Windows PC; create the controller early and in parallel with the frame,
  and share one WebView2 environment/user-data folder per app.
- Windows IME needs the Korean input language in the user list; the frame only calls `set_ime_allowed` and
  `set_ime_cursor_area`. Candidate placement on Linux needs a visible IBus panel (or fcitx5) to check.
- Overlays over a webview stay separate always-on-top windows on Windows; verify on Linux with a real screen grab.
- Font database: 172 ms warm on the slow Windows VM, 7 ms warm on Linux, 215 ms on Mac cold; load it off the first
  frame path.
- RSS budget: webview helpers dominate (WebView2 about 400 MiB with 6 helpers, WebKitGTK about 470 MiB); the browser
  pane should start lazily.

## 11. UI2 results

Crate `bench/ui/frame` (release build, winit 0.30.13, wgpu 30.0.2, vello 0.12.0, parley/fontique 0.14.0). Runs
2026-12-04. `cargo build --release` and `cargo test` (7 tests) pass on macOS, Windows (home PC, MSVC) and Linux (WSL
pruv-ubuntu, Ubuntu 24.04).

### 11.1 What the frame is

- `src/core.rs` (the part Pruv will own): `State`, `update(&mut State, Msg) -> Vec<Cmd>`, `view(&State) -> Frame`
  in the section 3 shape. Plain data only: `Frame { elems, ops, panes }`, `DrawOp` is `Rect`, `RoundRect`, `Text`,
  `ClipPush`, `ClipPop`; colors are `u32` RGBA; text runs carry a stable `u64` key. No closures, traits or crate types.
  `check_frame` checks the section 4 frame properties (parent before child, unique ids, balanced clips) in tests.
- `src/layout.rs`: f64 boxes, fixed and ratio splits whose parts sum to the parent, and `visible_range` for a virtual
  list over per-row heights.
- Glue (`src/main.rs`, `src/text.rs`): winit window and events -> `Msg`, `Cmd` -> winit (`set_ime_allowed`,
  `set_ime_cursor_area`, redraw), `Frame` -> vello `Scene` -> wgpu surface. parley shapes and wraps text; a layout
  cache keyed by the run key returns `Msg::TextMeasured(key, w, h)` to the core only on a miss, and the core stores
  row heights from it (text sizes cross the boundary as plain numbers).
- Demo screen (screenshots in the bundle notes, work/ui2/): sidebar with 40 sessions, a chat list of 3000 mixed
  Korean/English messages (every 7th very long) drawn virtually with a scrollbar, an input box with the IME preedit
  as an amber underlined run and a caret, a terminal-like mono pane, and the browser pane as a lazy placeholder.

### 11.2 Perf baseline

Bench: logical window sized for a 4K surface, 3000 messages, 30 settle frames, then 600 frames of steady scrolling
driven through the real input path (`Msg::Wheel` 8 px per frame, reversing at the ends), present without vsync,
each frame waits for the GPU. Frame time = update + view + scene encode + render + present + GPU wait. Startup is
from `main`. RSS is the process after the bench (no webview started). Raw runs: work/ui2/perf.json.

| OS / GPU | Surface | First window | First frame with text | Frame p50 / p95 / max | RSS |
|---|---|---|---|---|---|
| Windows 11, RTX 5090 (Vulkan) | 3840x2160 (scale 1.5) | 235-267 ms | 609-663 ms | 3.3 / 4.1-4.4 / 5.4-6.7 ms | 139-140 MiB |
| Windows 11, RTX 5090 (Vulkan) | 5760x3240 | 219-247 ms (warm) | 560-615 ms (warm) | 4.1 / 4.7 / 6.0 ms | 139-140 MiB |
| macOS 26.5, M4 (Metal), load 22 (functional run, not perf) | 3840x2160 (scale 2) | 827 ms | 2257 ms | not measured | 179 MiB (after a screenshot) |
| macOS 26.5, M4 (Metal), load 3.98-4.31 (UI2b perf run) | 3840x2160 (scale 2) | 144-165 ms warm, 604 ms first | 219-236 ms warm, 750 ms first | 8.32 / 8.64-8.77 / 9.1-20.6 ms (120 Hz paced) | 123-125 MiB |
| Linux VM, Wayland, llvmpipe (no GPU) | 958x701 | 61-145 ms | 321 ms warm, 3505 ms cold | 17.8 / 20.7 / 23 ms | 363-429 MiB |
| Linux VM, X11 (Xwayland), llvmpipe | 958x699 | 41 ms | 261 ms | 16.4 / 20.4 / 22 ms | 362 MiB |
| Linux WSLg (Wayland), llvmpipe | 2560x1440 | 63-378 ms | 354 ms warm, 4436 ms cold | 28.2-28.6 / 34.7-35.2 / 43 ms | 434-512 MiB |

Against section 8:
- 4K frame budget (16.6 ms): pass on Windows with a real GPU, with about 4x headroom (p95 4.4 ms); update + view are
  under 0.04 ms p95 and scene encode under 0.6 ms, so the GPU render dominates. Not met on software rendering
  (llvmpipe at a quarter of 4K is 20 ms p95), which is the expected floor for GPU-less VMs, not a target.
- First window and RSS against Electron: the Electron reference is RSS only (section 9: 1324-2048 MiB for the Lair
  Preview tree); the frame at 140 MiB is 7-11 % of it without a webview. With the lazy WebView2 (about 400 MiB,
  section 10) it would be about 540 MiB, under 1/2. Electron's time to first window has not been measured; the frame
  shows its window at 235-267 ms and its first text frame at about 0.6 s on Windows. The ratio waits for UI4, where
  both apps run the same screens.
- Mac 4K (UI2b, 2026-12-04): three runs of the same bench (UI2_BENCH_FRAMES=600, 3000 messages, 1920x1080 logical =
  3840x2160 physical) under `/tmp/pruv-perf.lock`, started only when the 1-minute load was under 6 (3.98-4.31 during
  the runs). Frame p50 8.32 ms and p95 8.64-8.77 ms across runs: within the 16.6 ms budget. The p50 sits exactly on
  the 120 Hz refresh of the display (8.33 ms), so the frame is paced by the drawable/present on Metal even with
  AutoNoVsync; the true GPU cost is at most this and the number is a ceiling, not a GPU-bound figure. update + view
  are under 0.02 ms p95 and scene encode about 0.25 ms; render + present + GPU wait is the rest. One run had a single
  20.6 ms max frame. Raw runs: work/ui2b/NOTES.md.
- Linux 4K on a real GPU: still open. Both Linux environments here (Studio VM, WSLg) are llvmpipe only.
- Startup is dominated by GPU setup, not fonts: on Windows `create_surface` + vello `Renderer::new` take about
  350 ms of the 600 ms (pipeline creation); the font database is ready before the GPU every time.

### 11.3 Carried items settled at the frame level

- Font database off the first-frame path: done. `FontContext` and the first Korean/Latin/mono fallback resolution
  are built on a worker thread and handed to the event loop as a user event; frames before that draw boxes without
  text. Measured font load: 4-22 ms warm on Windows, 21-42 ms on Linux, 716 ms on the loaded Mac (cold); in every run
  the fonts were ready before or within one frame of the GPU.
- Browser pane lazily: done as a placeholder. The pane is a label until it is clicked; the click emits
  `Cmd::StartWebPane(pane, rect)` once (test `web_pane_starts_lazily_once`), and the view then reserves a pane slot.
  The glue logs the request; creating the wry webview in that `Cmd` is UI4 work.
- Linux Wayland webview path (decision, not built): the Linux app runs its window through Xwayland (winit X11
  backend) whenever the browser pane is in use, with the same native-child webview model as Windows and macOS (wry
  child on X11 works, section 10.2). A native Wayland browser pane is a later item and goes through an off-screen
  engine whose frames the frame composites itself (WPE WebKit with its buffer export, input forwarded by the glue),
  not through a GTK-owned toplevel: Wayland clients cannot place a second toplevel over a pane, and a GTK-owned app
  window would put the whole frame under GTK on one OS. The frame itself runs native Wayland fine (measured above).
- Fontconfig is loaded at run time (`fontique` feature `fontconfig-dlopen`), so Linux builds need no `-dev` package.

### 11.4 Findings

- On Wayland (GNOME, VM) the simulated preedit is gone in the screenshot while the committed text stays; the most
  likely cause is a clearing IME event (empty `Preedit`) that winit's Wayland backend sends when the text-input focus
  settles after the window maps (not traced). On X11, Windows and macOS the same sequence leaves the preedit drawn.
  Real typing with IBus on Wayland is not checked here.
- vello's helper render target has no `COPY_SRC`; the glue recreates it to read back screenshots.
- wgpu's GL backend found no compatible device for the surface on WSLg (`WGPU_BACKEND=gl`), so WSL has no GPU path
  for this stack; Linux GPU numbers need real Linux hardware.

### 11.5 Carried to UI3

- Measure on a Linux machine with a real GPU (Vulkan) at 4K; the two Linux environments here are software only.
- Mac 4K perf run under the perf lock (UI2b): the Mac stayed above load 6 during the bundle and through a 50-minute
  wait after it (load 7-22, sibling pruvc runs), so no Mac frame times were taken.
- Measure Electron Lair's time to first window on each OS so the 1/3 target has a reference.
- GPU startup: about 350 ms of pipeline creation on Windows; try a wgpu pipeline cache and starting device setup in
  parallel with window creation.
- Real IME typing on the frame (Korean input language on Windows, IBus on X11 and Wayland) and the candidate window
  position from `set_ime_cursor_area`.
- Text: selection, hit testing inside runs and the caret position inside the input come from parley in UI3 (the
  demo's caret is at the end of the text).
