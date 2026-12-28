// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
#![windows_subsystem = "windows"]
//! The window: a web page from `ui` (inside this program) that asks this side for numbers.
mod backend;
mod helper;
mod icon;
mod space;
mod tunnels;

use serde::Deserialize;
use std::borrow::Cow;
use tao::{dpi::{LogicalSize, PhysicalPosition}, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget}, platform::windows::{WindowBuilderExtWindows, WindowExtWindows}, window::{Icon, ResizeDirection, Window, WindowBuilder}};
use whoisthere_core::{model::Request, win::{perf, process, wide}};
use wry::{http::{self, Response}, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

/// What the page tells the window to do.
#[derive(Deserialize, Debug, Clone)]
enum Ask { Drag, Resize(String), Minimize, Maximize, Close, /** The small window, on or off. */ Small, /** The big one, to the front. */ Big, /** The whole screen for the page, or back. */ Full(bool), /** The small one is as large as what it shows. */ Fit(f64, f64) }

const FILES: [(&str, &str, &[u8]); 22] = [
    ("index.html", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("style.css", "text/css; charset=utf-8", include_bytes!("../ui/style.css")),
    ("app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    ("kit.js", "text/javascript; charset=utf-8", include_bytes!("../ui/kit.js")),
    ("graph.js", "text/javascript; charset=utf-8", include_bytes!("../ui/graph.js")),
    ("map.js", "text/javascript; charset=utf-8", include_bytes!("../ui/map.js")),
    ("pages.js", "text/javascript; charset=utf-8", include_bytes!("../ui/pages.js")),
    ("world.js", "text/javascript; charset=utf-8", include_bytes!("../ui/world.js")),
    ("grotesk.woff2", "font/woff2", include_bytes!("../ui/grotesk.woff2")),
    ("mono.woff2", "font/woff2", include_bytes!("../ui/mono.woff2")),
    ("small.html", "text/html; charset=utf-8", include_bytes!("../ui/small.html")),
    ("small.js", "text/javascript; charset=utf-8", include_bytes!("../ui/small.js")),
    ("mini.js", "text/javascript; charset=utf-8", include_bytes!("../ui/mini.js")),
    ("look.js", "text/javascript; charset=utf-8", include_bytes!("../ui/look.js")),
    ("flow.js", "text/javascript; charset=utf-8", include_bytes!("../ui/flow.js")),
    ("has.js", "text/javascript; charset=utf-8", include_bytes!("../ui/has.js")),
    ("ways.js", "text/javascript; charset=utf-8", include_bytes!("../ui/ways.js")),
    ("parts.js", "text/javascript; charset=utf-8", include_bytes!("../ui/parts.js")),
    ("disk.js", "text/javascript; charset=utf-8", include_bytes!("../ui/disk.js")),
    ("welcome.js", "text/javascript; charset=utf-8", include_bytes!("../ui/welcome.js")),
    ("files.js", "text/javascript; charset=utf-8", include_bytes!("../ui/files.js")),
    ("more.js", "text/javascript; charset=utf-8", include_bytes!("../ui/more.js")),
];
/// Flags, logos and file pictures, made by tools/art.mjs: one line that says where each is, then all of them.
const ART: &[u8] = include_bytes!("../ui/art.pack");
fn art(name: &str) -> Option<&'static [u8]> {
    static AT: std::sync::OnceLock<(usize, std::collections::HashMap<String, (usize, usize)>)> = std::sync::OnceLock::new();
    let (from, at) = AT.get_or_init(|| { let n = ART.iter().position(|b| *b == b'\n').unwrap_or(0); (n + 1, serde_json::from_slice(&ART[..n]).unwrap_or_default()) });
    let (start, len) = at.get(name)?;
    ART.get(from + start..from + start + len)
}
const TITLE: &str = if cfg!(debug_assertions) { "PcPiper, test" } else { "PcPiper" };
/// Only files of this program, no scripts from inside the page: names of apps and servers come from others.
const RULES: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob:; font-src 'self'; connect-src 'self'";

fn answer(status: u16, kind: &str, body: impl Into<Cow<'static, [u8]>>) -> Response<Cow<'static, [u8]>> {
    Response::builder().status(status).header("Content-Type", kind).header("Content-Security-Policy", RULES)
        .header("Cache-Control", if kind.starts_with("image/") { "max-age=3600" } else { "no-store" }).body(body.into()).unwrap()
}
fn json(v: &impl serde::Serialize) -> Response<Cow<'static, [u8]>> { answer(200, "application/json", serde_json::to_vec(v).unwrap_or_default()) }
fn result(r: Result<(), String>) -> Response<Cow<'static, [u8]>> { json(&serde_json::json!({ "error": r.err() })) }

fn handle(r: http::Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    match (r.method().as_str(), r.uri().path().trim_start_matches('/')) {
        ("POST", "ask") => match serde_json::from_slice::<Request>(r.body()) {
            Ok(q) => match backend::ask(&q) { Ok(a) => json(&a), Err(e) => json(&serde_json::json!({ "Error": e.to_string() })) },
            Err(e) => json(&serde_json::json!({ "Error": e.to_string() })),
        },
        ("POST", "end") => match serde_json::from_slice::<(u32, i64)>(r.body()) { Ok((pid, created)) => result(process::end(pid, created)), Err(e) => result(Err(e.to_string())) },
        ("POST", "closer") => match serde_json::from_slice::<(u32, i64)>(r.body()) { Ok((pid, created)) => match process::closer(pid, created) { Ok(c) => json(&c), Err(e) => result(Err(e)) }, Err(e) => result(Err(e.to_string())) },
        ("POST", "ways") => match serde_json::from_slice(r.body()).map_err(Into::into).and_then(tunnels::answer) { Ok(v) => json(&v), Err(e) => result(Err(e.to_string())) },
        ("POST", "disk") => match serde_json::from_slice(r.body()) { Ok(d) => match space::answer(d) { Ok(v) => json(&v), Err(e) => result(Err(e)) }, Err(e) => result(Err(e.to_string())) },
        ("POST", "count") => result(backend::count_traffic()),
        ("POST", "icon") => match icon::png(&String::from_utf8_lossy(r.body())) { Some(p) => answer(200, "image/png", p), None => answer(404, "text/plain", &b""[..]) },
        ("POST", "here") => json(&serde_json::json!({ "computer": perf::computer(), "country": backend::home_country(), "data": backend::data_dir() })),
        ("GET", "favicon.ico") => answer(204, "image/png", &b""[..]),
        ("GET", path) if path.starts_with("art/") => match art(&path[4..]) { Some(b) => answer(200, if path.ends_with(".svg") { "image/svg+xml" } else { "image/png" }, b), None => answer(404, "text/plain", &b""[..]) },
        ("GET", path) => {
            let path = if path.is_empty() { "index.html" } else { path };
            match FILES.iter().find(|f| f.0 == path) {
                // While developing, a changed page only needs to be loaded again.
                #[cfg(debug_assertions)] Some(f) => answer(200, f.1, std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(f.0)).unwrap_or_else(|_| f.2.to_vec())),
                #[cfg(not(debug_assertions))] Some(f) => answer(200, f.1, f.2),
                None => answer(404, "text/plain", &b""[..]),
            }
        }
        _ => answer(404, "text/plain", &b""[..]),
    }
}

/// Two windows would both write the history, and everything would count twice.
fn already_open() -> bool {
    use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW, UI::WindowsAndMessaging::*};
    unsafe {
        CreateMutexW(std::ptr::null(), 0, wide(if cfg!(debug_assertions) { "Local\\WhoIsThere-dev" } else { "Local\\WhoIsThere-window" }).as_ptr()); // Windows lets go of it when this program ends
        if GetLastError() != ERROR_ALREADY_EXISTS { return false; }
        let w = FindWindowW(std::ptr::null(), wide(TITLE).as_ptr());
        if !w.is_null() { ShowWindow(w, SW_RESTORE); SetForegroundWindow(w); }
        true
    }
}

fn round(w: &Window) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let round = DWMWCP_ROUND;
    unsafe { DwmSetWindowAttribute(w.hwnd() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&round as *const i32).cast(), 4); }
}
/// The page of a window. What it says arrives with `small`, so the right window moves.
fn page(window: &Window, context: &mut WebContext, tell: EventLoopProxy<(bool, Ask)>, small: bool) -> WebView {
    WebViewBuilder::new_with_web_context(context)
        // Each question gets its own thread, so a slow one does not hold up the window.
        .with_asynchronous_custom_protocol("wit".into(), |_, r, reply| { std::thread::spawn(move || reply.respond(handle(r))); })
        .with_ipc_handler(move |m| if let Ok(a) = serde_json::from_str::<Ask>(m.body()) { let _ = tell.send_event((small, a)); })
        .with_navigation_handler(|u| u.starts_with("http://wit.localhost/") || u.starts_with("wit://"))
        // Nothing of the browser talks to anybody by itself, and it takes less memory: one process draws both windows,
        // and pages that are not needed keep no copies.
        .with_additional_browser_args(concat!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,OptimizationHints,MediaRouter,AutofillServerCommunication,SpareRendererForSitePerProcess,BackForwardCache ",
            "--disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --no-pings --disable-extensions --renderer-process-limit=1 --js-flags=--max-semi-space-size=1"))
        .with_background_color((25, 25, 25, 255))
        .with_browser_accelerator_keys(cfg!(debug_assertions))
        .with_url(if small { "wit://localhost/small.html" } else { "wit://localhost/" }).build(window).expect("the page")
}
/// Above all others, in the lower right corner, and not in the taskbar.
fn small_window(at: &EventLoopWindowTarget<(bool, Ask)>) -> Window {
    let size = LogicalSize::new(250.0, 96.0);
    let w = WindowBuilder::new().with_title("PcPiper, small").with_decorations(false).with_undecorated_shadow(true).with_resizable(false)
        .with_always_on_top(true).with_skip_taskbar(true).with_inner_size(size).build(at).expect("a window");
    if let Some(m) = w.current_monitor() {
        let (own, k) = (size.to_physical::<i32>(m.scale_factor()), m.scale_factor());
        w.set_outer_position(PhysicalPosition::new(m.position().x + m.size().width as i32 - own.width - (16.0 * k) as i32, m.position().y + m.size().height as i32 - own.height - (64.0 * k) as i32));
    }
    round(&w);
    w
}

fn main() {
    if let Some(code) = helper::run() { std::process::exit(code); }
    whoisthere_core::parts::keep_in(backend::data_dir().join("programs"));
    if already_open() { return; }
    std::thread::spawn(tunnels::tidy);
    let events = EventLoopBuilder::<(bool, Ask)>::with_user_event().build();
    let window = WindowBuilder::new().with_title(TITLE).with_decorations(false).with_undecorated_shadow(true)
        .with_inner_size(LogicalSize::new(1280.0, 840.0)).with_min_inner_size(LogicalSize::new(940.0, 640.0)).build(&events).expect("a window");
    { use tao::platform::windows::IconExtWindows; if let Ok(i) = Icon::from_resource(1, None) { window.set_window_icon(Some(i)); } }
    round(&window);
    let mut context = WebContext::new(Some(backend::data_dir().join("webview")));
    let tell = events.create_proxy();
    let big = page(&window, &mut context, tell.clone(), false);
    let mut small: Option<(WebView, Window)> = None;
    let mut was_large = false;
    events.run(move |e, at, flow| {
        *flow = ControlFlow::Wait;
        // A page nobody sees asks for nothing.
        let show = |on: bool| { let _ = big.set_visible(on); window.set_visible(on); if on { window.set_minimized(false); window.set_focus(); } };
        let small_open = small.as_ref().is_some_and(|s| s.1.is_visible());
        let is_small = |id| small.as_ref().is_some_and(|s| s.1.id() == id);
        match e {
            Event::WindowEvent { event: WindowEvent::Focused(true), window_id, .. } if window_id == window.id() => { let _ = big.set_visible(true); }
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } => { let _ = tell.send_event((is_small(window_id), Ask::Close)); }
            // While one of the two is open, the counting goes on.
            Event::UserEvent((false, Ask::Close)) if small_open => show(false),
            Event::UserEvent((true, Ask::Close)) if window.is_visible() => if let Some((p, w)) = &small { let _ = p.set_visible(false); w.set_visible(false); },
            Event::UserEvent((_, Ask::Close)) => { window.set_visible(false); if let Some((_, w)) = &small { w.set_visible(false); } tunnels::close(); backend::close(); *flow = ControlFlow::Exit; }
            Event::UserEvent((_, Ask::Big)) => show(true),
            Event::UserEvent((_, Ask::Small)) => match &small {
                None => { let w = small_window(at); small = Some((page(&w, &mut context, tell.clone(), true), w)); }
                Some((p, w)) => { let _ = p.set_visible(!small_open); w.set_visible(!small_open); }
            },
            Event::UserEvent((true, Ask::Drag)) => if let Some((_, w)) = &small { let _ = w.drag_window(); },
            Event::UserEvent((_, Ask::Drag)) => { let _ = window.drag_window(); }
            Event::UserEvent((true, Ask::Fit(w, t))) => if let Some((_, s)) = &small {
                // The lower edge stays where it is, so the window does not grow out of the screen.
                let (k, old) = (s.scale_factor(), s.outer_size());
                let new = LogicalSize::new(w.clamp(150.0, 600.0), t.clamp(40.0, 600.0)).to_physical::<u32>(k);
                if let Ok(p) = s.outer_position() { s.set_outer_position(PhysicalPosition::new(p.x + old.width as i32 - new.width as i32, p.y + old.height as i32 - new.height as i32)); }
                s.set_inner_size(new);
            },
            // A maximised window would keep the taskbar free, so it is made normal first and large again after.
            Event::UserEvent((false, Ask::Full(on))) => if on != window.fullscreen().is_some() {
                if on { was_large = window.is_maximized(); if was_large { window.set_maximized(false); } }
                window.set_fullscreen(on.then_some(tao::window::Fullscreen::Borderless(None)));
                if !on && was_large { was_large = false; window.set_maximized(true); }
            },
            Event::UserEvent((false, Ask::Minimize)) => window.set_minimized(true),
            Event::UserEvent((false, Ask::Maximize)) => window.set_maximized(!window.is_maximized()),
            Event::UserEvent((false, Ask::Resize(to))) => {
                use ResizeDirection::*;
                let to = match to.as_str() { "n" => North, "s" => South, "e" => East, "w" => West, "ne" => NorthEast, "nw" => NorthWest, "se" => SouthEast, _ => SouthWest };
                let _ = window.drag_resize_window(to);
            }
            _ => {}
        }
    });
}
