//! The parts of the window host that differ in a browser.

use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use winit::event_loop::EventLoopProxy;
use winit::platform::web::{WindowAttributesExtWebSys, WindowExtWebSys};
use winit::window::{Window, WindowAttributes};

use crate::app::HostEvent;

/// Id of the canvas the app draws on. A page may provide one.
const CANVAS_ID: &str = "rust-glass";

/// Draws on the canvas of the page, or adds one that fills it.
pub(crate) fn attach_canvas(attrs: WindowAttributes) -> WindowAttributes {
    let canvas = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(CANVAS_ID))
        .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok());
    match canvas {
        // The size comes from the page's style sheet, not from the options.
        Some(c) => {
            let (w, h) = (c.client_width().max(1), c.client_height().max(1));
            attrs
                .with_canvas(Some(c))
                .with_min_inner_size(winit::dpi::LogicalSize::new(1, 1))
                .with_inner_size(winit::dpi::LogicalSize::new(w, h))
        }
        None => attrs.with_append(true),
    }
}

/// Lets the style sheet size the canvas again. The window pins it to its first
/// size, which would stop it from following the page.
pub(crate) fn follow_page_size(window: &Window) {
    if let Some(canvas) = window.canvas().filter(|c| c.id() == CANVAS_ID) {
        for property in ["width", "height"] {
            let _ = canvas.style().remove_property(property);
        }
    }
}

/// Whether the browser runs on a Mac or an iPad, where shortcuts use the Command key.
pub(crate) fn is_apple() -> bool {
    let platform = web_sys::window().and_then(|w| w.navigator().platform().ok());
    platform.is_some_and(|p| ["Mac", "iPad", "iPhone"].iter().any(|name| p.starts_with(name)))
}

pub(crate) fn copy(text: &str) {
    if let Some(w) = web_sys::window() {
        let done = w.navigator().clipboard().write_text(text);
        spawn_local(async move {
            if JsFuture::from(done).await.is_err() {
                log::warn!("the browser refused to copy");
            }
        });
    }
}

/// Reads the clipboard, which the browser may ask the user about first.
pub(crate) fn paste(proxy: EventLoopProxy<HostEvent>) {
    if let Some(w) = web_sys::window() {
        let text = w.navigator().clipboard().read_text();
        spawn_local(async move {
            if let Some(t) = JsFuture::from(text).await.ok().and_then(|v| v.as_string()) {
                let _ = proxy.send_event(HostEvent::Paste(t));
            }
        });
    }
}

pub(crate) fn open_url(url: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("no window")?;
    window
        .open_with_url_and_target_and_features(url, "_blank", "noopener")
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
}

/// Tells the user why nothing is drawn, most often a browser without WebGPU.
pub(crate) fn show_error(message: &str) {
    log::error!("{message}");
    if let Some(body) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.body()) {
        body.set_text_content(Some(&format!("Could not start: {message}. This page needs WebGPU.")));
    }
}
