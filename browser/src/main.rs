#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

use std::{borrow::Cow, collections::HashMap};

use serde::Deserialize;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{ResizeDirection, Window, WindowBuilder},
};
use wry::{
    dpi::{LogicalPosition as WPos, LogicalSize as WSize},
    http::Response,
    Rect, WebView, WebViewBuilder,
};

const UI_HTML: &str = include_str!("../ui/index.html");
const LOGO_PNG: &[u8] = include_bytes!("../ui/logo.png");
const BLOCKLIST: &str = include_str!("../blocklist.txt");

// Space the UI keeps around the page: sidebar left, bars on top, thin edge for window resizing.
const LEFT: f64 = 64.0;
const TOP: f64 = 96.0;
const EDGE: f64 = 6.0;

enum Ev {
    Nav { id: u32, url: String },
    Title { id: u32, title: String },
    NewWin(String),
    Ipc(String),
}

#[derive(Deserialize)]
struct Cmd {
    cmd: String,
    id: Option<u32>,
    url: Option<String>,
    dir: Option<String>,
    on: Option<bool>,
}

fn logical(w: &Window) -> (f64, f64) {
    let s = w.inner_size().to_logical::<f64>(w.scale_factor());
    (s.width, s.height)
}

fn full(w: &Window) -> Rect {
    let (x, y) = logical(w);
    Rect { position: WPos::new(0.0, 0.0).into(), size: WSize::new(x, y).into() }
}

fn content(w: &Window) -> Rect {
    let (x, y) = logical(w);
    Rect {
        position: WPos::new(LEFT, TOP).into(),
        size: WSize::new((x - LEFT - EDGE).max(1.0), (y - TOP - EDGE).max(1.0)).into(),
    }
}

/// Built-in ad/tracker blocker injected into every page (best-effort, host-list based).
fn block_script() -> String {
    let hosts: Vec<&str> = BLOCKLIST.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let list = serde_json::to_string(&hosts).unwrap();
    format!(
        r#"(()=>{{const B=new Set({list});
const bad=u=>{{try{{const h=new URL(u,location.href).hostname.split('.');return h.some((_,i)=>B.has(h.slice(i).join('.')))}}catch(e){{return false}}}};
const of=window.fetch;window.fetch=function(i){{if(bad(i&&i.url||i))return Promise.reject(new TypeError('blocked'));return of.apply(this,arguments)}};
const ox=XMLHttpRequest.prototype.open;XMLHttpRequest.prototype.open=function(m,u){{if(bad(u)){{this.send=()=>{{}}}}return ox.apply(this,arguments)}};
new MutationObserver(ms=>{{for(const m of ms)for(const n of m.addedNodes){{if(n.src&&bad(n.src)&&['SCRIPT','IFRAME','IMG'].includes(n.tagName))n.remove()}}}}).observe(document,{{childList:true,subtree:true}});
const s=document.createElement('style');s.textContent='ins.adsbygoogle,[id^="google_ads"],[class*="ad-banner"],[aria-label="Advertisement"]{{display:none!important}}';
document.addEventListener('DOMContentLoaded',()=>document.head.appendChild(s));}})();"#
    )
}

fn make_tab(window: &Window, proxy: &EventLoopProxy<Ev>, id: u32, url: &str, adblock: bool) -> WebView {
    let (p1, p2, p3) = (proxy.clone(), proxy.clone(), proxy.clone());
    let mut b = WebViewBuilder::new()
        .with_bounds(content(window))
        .with_url(url)
        .with_navigation_handler(move |u| {
            p1.send_event(Ev::Nav { id, url: u }).ok();
            true
        })
        .with_document_title_changed_handler(move |t| {
            p2.send_event(Ev::Title { id, title: t }).ok();
        })
        .with_new_window_req_handler(move |u| {
            p3.send_event(Ev::NewWin(u)).ok();
            false
        });
    if adblock {
        b = b.with_initialization_script(block_script());
    }
    b.build_as_child(window).expect("tab webview")
}

fn main() {
    // Child webviews need X11 on Linux (XWayland is fine on Wayland desktops).
    #[cfg(target_os = "linux")]
    std::env::set_var("GDK_BACKEND", "x11");

    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = el.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Nova")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(720.0, 480.0))
        .build(&el)
        .unwrap();

    let ui_url = if cfg!(windows) { "http://nova.localhost/" } else { "nova://localhost/" };
    let ipc_proxy = proxy.clone();
    let ui = WebViewBuilder::new()
        .with_bounds(full(&window))
        .with_custom_protocol("nova".into(), |_id, req| {
            let (ctype, body): (&str, Cow<'static, [u8]>) = match req.uri().path() {
                "/logo.png" => ("image/png", Cow::Borrowed(LOGO_PNG)),
                _ => ("text/html", Cow::Borrowed(UI_HTML.as_bytes())),
            };
            Response::builder().header("Content-Type", ctype).body(body).unwrap()
        })
        .with_ipc_handler(move |req| {
            ipc_proxy.send_event(Ev::Ipc(req.body().clone())).ok();
        })
        .with_url(ui_url)
        .build_as_child(&window)
        .expect("ui webview");

    let mut tabs: HashMap<u32, WebView> = HashMap::new();
    let mut active: Option<u32> = None;
    let mut adblock = true;

    el.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                ui.set_bounds(full(&window)).ok();
                for w in tabs.values() {
                    w.set_bounds(content(&window)).ok();
                }
            }
            Event::UserEvent(Ev::Nav { id, url }) => {
                let js = format!("window.nova&&window.nova.onNav({},{})", id, serde_json::to_string(&url).unwrap());
                ui.evaluate_script(&js).ok();
            }
            Event::UserEvent(Ev::Title { id, title }) => {
                let js = format!("window.nova&&window.nova.onTitle({},{})", id, serde_json::to_string(&title).unwrap());
                ui.evaluate_script(&js).ok();
            }
            Event::UserEvent(Ev::NewWin(url)) => {
                let js = format!("window.nova&&window.nova.openTab({})", serde_json::to_string(&url).unwrap());
                ui.evaluate_script(&js).ok();
            }
            Event::UserEvent(Ev::Ipc(msg)) => {
                let Ok(c) = serde_json::from_str::<Cmd>(&msg) else { return };
                let show = |tabs: &HashMap<u32, WebView>, target: Option<u32>| {
                    for (k, w) in tabs {
                        w.set_visible(Some(*k) == target).ok();
                    }
                };
                match c.cmd.as_str() {
                    "show" => {
                        active = c.id;
                        show(&tabs, c.id);
                    }
                    "nav" => {
                        if let (Some(id), Some(url)) = (c.id, c.url) {
                            if let Some(w) = tabs.get(&id) {
                                w.load_url(&url).ok();
                            } else {
                                tabs.insert(id, make_tab(&window, &proxy, id, &url, adblock));
                            }
                            active = Some(id);
                            show(&tabs, Some(id));
                        }
                    }
                    "close" => {
                        if let Some(id) = c.id {
                            tabs.remove(&id);
                        }
                    }
                    "back" | "fwd" | "reload" => {
                        if let Some(w) = active.and_then(|id| tabs.get(&id)) {
                            let js = match c.cmd.as_str() {
                                "back" => "history.back()",
                                "fwd" => "history.forward()",
                                _ => "location.reload()",
                            };
                            w.evaluate_script(js).ok();
                        }
                    }
                    "adblock" => adblock = c.on.unwrap_or(true),
                    "min" => window.set_minimized(true),
                    "max" => window.set_maximized(!window.is_maximized()),
                    "quit" => *flow = ControlFlow::Exit,
                    "drag" => {
                        window.drag_window().ok();
                    }
                    "resize" => {
                        let d = match c.dir.as_deref() {
                            Some("N") => ResizeDirection::North,
                            Some("S") => ResizeDirection::South,
                            Some("E") => ResizeDirection::East,
                            Some("W") => ResizeDirection::West,
                            Some("NE") => ResizeDirection::NorthEast,
                            Some("NW") => ResizeDirection::NorthWest,
                            Some("SE") => ResizeDirection::SouthEast,
                            Some("SW") => ResizeDirection::SouthWest,
                            _ => return,
                        };
                        window.drag_resize_window(d).ok();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    });
}
