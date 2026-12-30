//! The sidebar on Ubuntu: a window on the right edge of the main screen that stays above others.
//!
//! It never keeps its own space. When the sidebar is off, only the round button takes clicks; the
//! rest of the window is transparent and lets them through. A normal GNOME app on Wayland may not
//! choose its place, so the app runs through XWayland, which every GNOME desktop has.
//!
//! Every function here must run on the main thread, except `before_start`.

use gtk::prelude::*;
use gtk::{cairo, gdk};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use tauri::WebviewWindow;

const WIDTH: i32 = 320;
/// Clear area around the round button, as on Windows.
const KNOB_AREA: f64 = 46.0;
const KNOB_MARGIN: f64 = 30.0;

static ON: AtomicBool = AtomicBool::new(true);
static BUSY: AtomicBool = AtomicBool::new(false);
static KNOB: AtomicU64 = AtomicU64::new(0);

/// Before any window exists.
pub fn before_start() {
    if std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11");
    }
}

pub fn start(window: &WebviewWindow, on: bool, knob: f64) {
    ON.store(on, SeqCst);
    KNOB.store(knob.clamp(0.0, 1.0).to_bits(), SeqCst);
    place(window);
}

/// The free part of the main screen: without the top bar and the dock.
fn free_area() -> Option<gdk::Rectangle> {
    let display = gdk::Display::default()?;
    Some(display.primary_monitor().or_else(|| display.monitor(0))?.workarea())
}

/// Puts the window on the right edge again when the screen changed. Does nothing when it is there.
pub fn place(window: &WebviewWindow) {
    let (Ok(gtk_window), Some(area)) = (window.gtk_window(), free_area()) else { return };
    let (x, y) = (area.x() + area.width() - WIDTH, area.y());
    if gtk_window.position() != (x, y) || gtk_window.size() != (WIDTH, area.height()) {
        gtk_window.set_size_request(WIDTH, area.height());
        gtk_window.move_(x, y);
    }
    shape(&gtk_window, area.height());
}

fn shape(window: &gtk::ApplicationWindow, height: i32) {
    if ON.load(SeqCst) || BUSY.load(SeqCst) {
        return window.input_shape_combine_region(None);
    }
    let height = f64::from(height);
    let centre = (f64::from_bits(KNOB.load(SeqCst)) * height).clamp(KNOB_MARGIN, (height - KNOB_MARGIN).max(KNOB_MARGIN));
    let side = KNOB_AREA as i32;
    let area = cairo::RectangleInt::new(WIDTH - side, (centre - KNOB_AREA / 2.0) as i32, side, side);
    window.input_shape_combine_region(Some(&cairo::Region::create_rectangle(&area)));
}

pub fn set_on(window: &WebviewWindow, on: bool) {
    ON.store(on, SeqCst);
    place(window);
}

pub fn knob_busy(window: &WebviewWindow) {
    BUSY.store(true, SeqCst);
    place(window);
}

pub fn knob_rest(window: &WebviewWindow, knob: f64) {
    KNOB.store(knob.clamp(0.0, 1.0).to_bits(), SeqCst);
    BUSY.store(false, SeqCst);
    place(window);
}
