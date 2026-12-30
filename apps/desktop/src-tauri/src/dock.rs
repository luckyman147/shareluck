//! Keeps the sidebar on the right edge of the main screen.
//!
//! The sidebar floats over other windows, or keeps its own space, as the person chooses. Keeping
//! space changes the free area of the screen, so Windows resizes every maximized window each time
//! the sidebar is shown or hidden, and all those apps redraw. Floating changes nothing for them.
//!
//! The window is always 320 px wide and as high as the work area. When the sidebar is off,
//! the window's shape is cut down to the round button, so clicks beside it reach the window
//! underneath. Off or floating, the window is not registered with Windows as a bar. It must not stay
//! registered with a width of zero: on Windows 10 Explorer then keeps one processor core busy and
//! fills the memory, gigabytes within seconds. The same happens after some thirty changes within a
//! second, so space is taken or given back once a second at most. The sidebar itself never waits.
//!
//! Every function here must run on the main thread. State is kept in atomics rather than a lock,
//! because Windows calls `on_message` again from inside `SHAppBarMessage`.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::OnceLock;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateEllipticRgn, GetMonitorInfoW, MonitorFromPoint, SetWindowRgn, HMONITOR, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{
    DefSubclassProc, SHAppBarMessage, SetWindowSubclass, ABE_RIGHT, ABM_ACTIVATE, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, ABM_WINDOWPOSCHANGED, ABN_FULLSCREENAPP, ABN_POSCHANGED, APPBARDATA,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, KillTimer, PostMessageW, RegisterWindowMessageW, SetTimer,
    SetWindowLongPtrW, SetWindowPos, SPI_SETWORKAREA, WM_SETTINGCHANGE, WM_TIMER, WS_CAPTION, GWL_EXSTYLE, GWL_STYLE, HWND_BOTTOM,
    HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WM_ACTIVATE, WM_ACTIVATEAPP, WM_APP, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_WINDOWPOSCHANGED, WS_EX_TOOLWINDOW,
};

const WIDTH: f64 = 320.0;
/// Clear area around the round button: room for it to grow when pointed at.
const KNOB_AREA: f64 = 46.0;
/// Distance kept between the button's centre and the top and bottom of the screen.
pub const KNOB_MARGIN: f64 = 30.0;

const MSG_APPBAR: u32 = WM_APP + 77;
const MSG_LAYOUT: u32 = WM_APP + 78;
const MSG_LEFT: u32 = WM_APP + 81;
/// Looks for a full-screen app while no bar is registered. When one is, Windows tells us.
const TIMER_COVERED: usize = 79;
/// Takes or gives back the space that had to wait.
const TIMER_SETTLE: usize = 80;
const SETTLE_MS: u64 = 1000;

/// The window registered with Windows as a bar, or 0 when the sidebar is off or floats.
static BAR: AtomicIsize = AtomicIsize::new(0);
/// When the space was last taken or given back, in milliseconds since Windows started.
static CHANGED: AtomicU64 = AtomicU64::new(0);
/// The space Windows gave us, so that we do not ask for the same again: left and right, top and bottom.
static GIVEN: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static CLOSING: AtomicBool = AtomicBool::new(false);
static ON: AtomicBool = AtomicBool::new(true);
/// The person chose that the sidebar keeps its own space.
static KEEPS_SPACE: AtomicBool = AtomicBool::new(false);
/// The timer box, or 0 when it is not shown.
static TIMER_BOX: AtomicIsize = AtomicIsize::new(0);
/// The button is held or settling, so the window keeps its full shape.
static KNOB_BUSY: AtomicBool = AtomicBool::new(false);
/// A full-screen app is in front, so the window stays behind it.
static BEHIND: AtomicBool = AtomicBool::new(false);
static KNOB: AtomicU64 = AtomicU64::new(0);
/// The person wants a floating sidebar to slide away when another app is clicked.
static SLIDES: AtomicBool = AtomicBool::new(false);
static WHEN_LEFT: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static LAYING_OUT: AtomicBool = AtomicBool::new(false);
static MSG_TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

fn bar(hwnd: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: MSG_APPBAR,
        uEdge: ABE_RIGHT,
        ..Default::default()
    }
}

/// `knob` is the height of the button's centre, from 0 (top) to 1 (bottom).
pub fn start(hwnd: HWND, on: bool, keeps_space: bool, knob: f64) {
    KEEPS_SPACE.store(keeps_space, SeqCst);
    ON.store(on, SeqCst);
    KNOB.store(knob.clamp(0.0, 1.0).to_bits(), SeqCst);
    unsafe {
        MSG_TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), SeqCst);
        let _ = SetWindowSubclass(hwnd, Some(on_message), 1, 0);
        SetTimer(Some(hwnd), TIMER_COVERED, 1000, None);
    }
    CLOSING.store(false, SeqCst);
    layout(hwnd);
}

/// A tool window does not appear in Alt+Tab. Windows also leaves it alone when the free space
/// changes; it would push an ordinary window out of the space that was just reserved for it.
/// The window library writes its own style when it shows a window, so call this after that.
pub fn hide_from_alt_tab(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style & WS_EX_TOOLWINDOW.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_TOOLWINDOW.0 as isize);
        }
    }
}

/// The timer box steps behind full-screen apps together with the sidebar.
pub fn timer_box(hwnd: Option<HWND>) {
    TIMER_BOX.store(hwnd.map_or(0, |h| h.0 as isize), SeqCst);
    if let Some(hwnd) = hwnd {
        hide_from_alt_tab(hwnd);
    }
}

fn register(hwnd: HWND) {
    if BAR.swap(hwnd.0 as isize, SeqCst) == 0 {
        BEHIND.store(false, SeqCst);
        CHANGED.store(unsafe { GetTickCount64() }, SeqCst);
        GIVEN.iter().for_each(|g| g.store(0, SeqCst));
        unsafe { SHAppBarMessage(ABM_NEW, &mut bar(hwnd)) };
    }
}

fn unregister() {
    let held = BAR.swap(0, SeqCst);
    if held != 0 {
        CHANGED.store(unsafe { GetTickCount64() }, SeqCst);
        unsafe { SHAppBarMessage(ABM_REMOVE, &mut bar(HWND(held as _))) };
    }
}

pub fn set_on(hwnd: HWND, on: bool) {
    ON.store(on, SeqCst);
    layout(hwnd);
}

pub fn set_keeps_space(hwnd: HWND, keeps_space: bool) {
    KEEPS_SPACE.store(keeps_space, SeqCst);
    layout(hwnd);
}

/// What to do when the person goes from the sidebar to another app. The screen slides out and then
/// calls `set_on`, so nothing happens to the space here.
pub fn when_left(run: impl Fn() + Send + Sync + 'static) {
    let _ = WHEN_LEFT.set(Box::new(run));
}

pub fn set_slides(slides: bool) {
    SLIDES.store(slides, SeqCst);
}

/// True when the window in front belongs to another program.
fn left_for_another_app() -> bool {
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process));
        process != 0 && process != GetCurrentProcessId()
    }
}

/// While the button is held, the window needs its full shape to draw the drag.
pub fn knob_busy(hwnd: HWND) {
    KNOB_BUSY.store(true, SeqCst);
    shape(hwnd, None);
}

pub fn knob_rest(hwnd: HWND, knob: f64) {
    KNOB.store(knob.clamp(0.0, 1.0).to_bits(), SeqCst);
    KNOB_BUSY.store(false, SeqCst);
    layout(hwnd);
}

/// Gives the space back. Call it before the app closes: Windows does not always notice by itself.
pub fn stop() {
    CLOSING.store(true, SeqCst);
    unregister();
}

fn order() -> HWND {
    if BEHIND.load(SeqCst) {
        HWND_BOTTOM
    } else {
        HWND_TOPMOST
    }
}

/// What the layout depends on besides the screen.
fn wanted() -> (bool, bool, bool, u64) {
    (ON.load(SeqCst), KEEPS_SPACE.load(SeqCst), KNOB_BUSY.load(SeqCst), KNOB.load(SeqCst))
}

fn layout(hwnd: HWND) {
    if CLOSING.load(SeqCst) || LAYING_OUT.swap(true, SeqCst) {
        return;
    }
    // A change that arrives while Windows is being asked for space must not get lost.
    loop {
        let now = wanted();
        place(hwnd, now);
        if wanted() == now || CLOSING.load(SeqCst) {
            break;
        }
    }
    LAYING_OUT.store(false, SeqCst);
}

fn main_screen() -> Option<(HMONITOR, MONITORINFO)> {
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(monitor, &mut info).as_bool().then_some((monitor, info))
    }
}

/// True when the window in front fills the whole main screen, taskbar included.
fn covered(own: HWND) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        let mut class = [0u16; 16];
        let length = GetClassNameW(front, &mut class) as usize;
        // The desktop itself fills the screen too.
        if front.is_invalid() || front == own || front.0 as isize == TIMER_BOX.load(SeqCst) || ["Progman", "WorkerW"].contains(&String::from_utf16_lossy(&class[..length]).as_str()) {
            return false;
        }
        // With a taskbar that hides itself, a maximized window is as large as a full-screen one, but it has a title bar.
        if GetWindowLongPtrW(front, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 {
            return false;
        }
        let mut r = RECT::default();
        let Some((_, info)) = main_screen() else { return false };
        let m = info.rcMonitor;
        GetWindowRect(front, &mut r).is_ok() && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

fn step_back(hwnd: HWND, behind: bool) {
    if BEHIND.swap(behind, SeqCst) != behind {
        for window in [hwnd, HWND(TIMER_BOX.load(SeqCst) as _)] {
            if !window.is_invalid() {
                let _ = unsafe { SetWindowPos(window, Some(order()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            }
        }
    }
}

fn place(hwnd: HWND, (on, keeps_space, busy, knob): (bool, bool, bool, u64)) {
    hide_from_alt_tab(hwnd);
    unsafe {
        let mut keeps = on && keeps_space;
        let since = GetTickCount64() - CHANGED.load(SeqCst);
        if keeps != (BAR.load(SeqCst) != 0) && since < SETTLE_MS {
            keeps = !keeps;
            SetTimer(Some(hwnd), TIMER_SETTLE, (SETTLE_MS - since) as u32, None);
        }
        if !keeps {
            unregister();
        }
        if let Some((monitor, info)) = main_screen() {
            let (mut dpi, mut dpi_y) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
            let scale = dpi as f64 / 96.0;
            let width = (WIDTH * scale).round() as i32;

            // The space the taskbar and other bars leave free.
            let mut place = info.rcWork;
            if keeps {
                register(hwnd);
                let mut data = bar(hwnd);
                data.rc = RECT { left: info.rcMonitor.right - width, ..info.rcMonitor };
                SHAppBarMessage(ABM_QUERYPOS, &mut data);
                data.rc.left = data.rc.right - width;
                let pack = |a: i32, b: i32| (a as u32 as u64) << 32 | b as u32 as u64;
                let given = [pack(data.rc.left, data.rc.right), pack(data.rc.top, data.rc.bottom)];
                if given != [GIVEN[0].load(SeqCst), GIVEN[1].load(SeqCst)] {
                    SHAppBarMessage(ABM_SETPOS, &mut data);
                    GIVEN[0].store(given[0], SeqCst);
                    GIVEN[1].store(given[1], SeqCst);
                }
                place = data.rc;
            }
            place.left = place.right - width;

            let _ = SetWindowPos(
                hwnd,
                Some(order()),
                place.left,
                place.top,
                width,
                place.bottom - place.top,
                SWP_NOACTIVATE,
            );
            let area = (!on && !busy).then(|| {
                let height = (place.bottom - place.top) as f64;
                knob_area(width as f64, height, scale, f64::from_bits(knob))
            });
            shape(hwnd, area);
        }
    }
}

/// The square around the round button, in window pixels.
fn knob_area(width: f64, height: f64, scale: f64, knob: f64) -> RECT {
    let half = KNOB_AREA * scale / 2.0;
    let margin = KNOB_MARGIN * scale;
    let centre = (knob * height).clamp(margin, (height - margin).max(margin));
    RECT {
        left: (width - 2.0 * half).floor() as i32,
        top: (centre - half).floor() as i32,
        right: width.ceil() as i32 + 2,
        bottom: (centre + half).ceil() as i32 + 1,
    }
}

fn shape(hwnd: HWND, circle: Option<RECT>) {
    unsafe {
        // Windows takes ownership of the region.
        let region = circle.map(|r| CreateEllipticRgn(r.left, r.top, r.right, r.bottom));
        SetWindowRgn(hwnd, region, true);
    }
}

unsafe extern "system" fn on_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        MSG_APPBAR if wp.0 as u32 == ABN_POSCHANGED => layout(hwnd),
        MSG_APPBAR if wp.0 as u32 == ABN_FULLSCREENAPP => {
            // Step behind full-screen videos, games and presentations, then come back.
            step_back(hwnd, lp.0 != 0);
        }
        MSG_LAYOUT => layout(hwnd),
        WM_TIMER if wp.0 == TIMER_SETTLE => {
            let _ = KillTimer(Some(hwnd), TIMER_SETTLE);
            layout(hwnd);
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == TIMER_COVERED => {
            if BAR.load(SeqCst) == 0 {
                step_back(hwnd, covered(hwnd));
            }
            return LRESULT(0);
        }
        // The taskbar moved or another bar came. When registered, ABN_POSCHANGED says so.
        WM_SETTINGCHANGE if wp.0 as u32 == SPI_SETWORKAREA.0 && BAR.load(SeqCst) == 0 => {
            let _ = PostMessageW(Some(hwnd), MSG_LAYOUT, WPARAM(0), LPARAM(0));
        }
        // Wait until the window library has finished its own handling.
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            let _ = PostMessageW(Some(hwnd), MSG_LAYOUT, WPARAM(0), LPARAM(0));
        }
        // Every window of the app hears this, so it does not matter which one had the focus. The other
        // program is in front only after this message.
        WM_ACTIVATEAPP if wp.0 == 0 && SLIDES.load(SeqCst) && ON.load(SeqCst) && !KEEPS_SPACE.load(SeqCst) => {
            let _ = PostMessageW(Some(hwnd), MSG_LEFT, WPARAM(0), LPARAM(0));
        }
        MSG_LEFT if left_for_another_app() => {
            if let Some(run) = WHEN_LEFT.get() {
                run();
            }
        }
        WM_ACTIVATE if BAR.load(SeqCst) != 0 => {
            SHAppBarMessage(ABM_ACTIVATE, &mut bar(hwnd));
        }
        WM_WINDOWPOSCHANGED if BAR.load(SeqCst) != 0 => {
            SHAppBarMessage(ABM_WINDOWPOSCHANGED, &mut bar(hwnd));
        }
        WM_DESTROY => stop(),
        // Explorer restarted and forgot every bar.
        _ if msg != 0 && msg == MSG_TASKBAR_CREATED.load(SeqCst) => {
            BAR.store(0, SeqCst);
            layout(hwnd);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_area_touches_the_edge_and_stays_on_screen() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let (width, height) = (320.0 * scale, 834.0 * scale);
            for knob in [0.0, 0.3, 0.5, 1.0] {
                let r = knob_area(width, height, scale, knob);
                assert!(r.right as f64 >= width && r.left as f64 >= width - 47.0 * scale, "{scale} {knob}");
                assert!(r.top >= 0 && r.bottom as f64 <= height, "{scale} {knob} {r:?}");
            }
            let middle = knob_area(width, height, scale, 0.5);
            assert!(((middle.top + middle.bottom) as f64 / 2.0 - height / 2.0).abs() < 2.0);
        }
    }

    /// Uses the real desktop for about two seconds, so it only runs when asked:
    /// cargo test -- --ignored
    #[test]
    #[ignore = "reserves space on the real screen"]
    fn reserves_the_edge_and_gives_it_back() {
        use windows::core::PCWSTR;
        use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
        use windows::Win32::UI::WindowsAndMessaging::*;

        /// Handles window messages until the condition holds, for 4 seconds at most.
        fn wait(what: &str, done: impl Fn() -> bool) {
            let start = std::time::Instant::now();
            loop {
                let mut msg = MSG::default();
                while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&msg) };
                }
                if done() {
                    return;
                }
                assert!(start.elapsed().as_secs() < 4, "{what}: work area {:?}", work_area());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        fn work_area() -> RECT {
            let mut r = RECT::default();
            unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), Default::default()) }.unwrap();
            r
        }
        fn rect(h: HWND) -> RECT {
            let mut r = RECT::default();
            unsafe { GetWindowRect(h, &mut r) }.unwrap();
            r
        }
        fn window(class: PCWSTR, style: WINDOW_STYLE) -> HWND {
            unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), class, w!("Team Day test"), style, 50, 50, 300, 300, None, None, None, None) }.unwrap()
        }
        let hit = |x: i32, y: i32, h: HWND| unsafe { WindowFromPoint(POINT { x, y }) } == h;

        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.unwrap();
        let before = work_area();
        let bar = window(w!("ListBox"), WS_POPUP);
        // Floating leaves the free space alone, so no other window is resized.
        start(bar, true, false, 0.5);
        unsafe { _ = ShowWindow(bar, SW_SHOWNOACTIVATE) };
        let mid = (before.top + before.bottom) / 2;
        wait("a floating sidebar can be clicked", || hit(before.right - 200, mid, bar));
        for on in [false, true] {
            set_on(bar, on);
            let start = std::time::Instant::now();
            wait("floating is watched for a moment", || {
                assert_eq!(work_area(), before);
                start.elapsed().as_millis() > 400
            });
            assert_eq!(BAR.load(SeqCst), 0);
        }
        set_keeps_space(bar, true);
        unsafe { _ = ShowWindow(bar, SW_SHOWNOACTIVATE) };
        wait("space is reserved", || work_area().right < before.right);

        let on = work_area();
        let r = rect(bar);
        let width = before.right - on.right;
        println!("work area {before:?} -> {on:?}, bar {r:?}");
        assert!(width >= 320 && r.left == on.right && r.right == before.right);
        // The taskbar can overlap the work area by a few pixels.
        assert!((r.top - before.top).abs() <= 4 && (r.bottom - before.bottom).abs() <= 4);
        wait("the sidebar can be clicked", || hit(r.left + 5, mid, bar));

        // A maximized window ends where the sidebar begins, give or take its hidden border.
        let other = window(w!("ListBox"), WS_OVERLAPPEDWINDOW);
        unsafe { _ = ShowWindow(other, SW_SHOWMAXIMIZED) };
        wait("a maximized window stays beside it", || (rect(other).right - on.right).abs() <= 12);

        set_on(bar, false);
        wait("the space is given back", || work_area() == before);
        assert_eq!(BAR.load(SeqCst), 0, "no bar of zero width stays registered");
        wait("the maximized window grows back", || (rect(other).right - before.right).abs() <= 12);
        let centre = r.right - width / 16;
        wait("only the button is left", || hit(centre, mid, bar) && !hit(r.left + 5, mid, bar));
        for (x, y) in [(r.left + 5, mid), (centre, mid - width / 8), (centre, mid + width / 8), (centre, r.top + 5)] {
            assert!(!hit(x, y, bar), "clicks at {x},{y} reach the window underneath");
        }

        knob_busy(bar);
        wait("the whole window is there during a drag", || hit(r.left + 5, mid, bar));
        knob_rest(bar, 0.2);
        let high = r.top + (r.bottom - r.top) / 5;
        wait("the button moved", || hit(centre, high, bar) && !hit(centre, mid, bar));

        set_on(bar, true);
        wait("the space is reserved again", || work_area() == on);
        unsafe {
            DestroyWindow(bar).unwrap();
            DestroyWindow(other).unwrap();
        }
        wait("closing gives the space back", || work_area() == before);
    }
}
