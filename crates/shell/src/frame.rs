//! The settings window: an ordinary window of Windows, with a place on the bar, in Alt+Tab and in Win+Tab. It shows the page that
//! the screen under it draws, so that one renderer does all, and what Windows asks about its frame is answered in `win`.
use crate::win;
use smooth_compose::glass::ui_color;
use smooth_compose::Gfx;
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::image;
use smooth_platform::util::{hwnd, id};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The gear of the icon font: the settings on the bar, in Alt+Tab and in the corner of the window.
pub const GEAR: char = '\u{E713}';

pub struct Window {
    pub hwnd: isize,
    _target: DesktopWindowTarget,
    /// What shows where the page has not come to yet, as while the window grows.
    floor: SpriteVisual,
    /// Holds the page at its place on the screen that draws it.
    pub holder: ContainerVisual,
    icons: [HICON; 2],
}

impl Window {
    /// Made out of sight at `r`, pixels of the desktop, so that it takes the scaling of that screen from the start.
    pub fn new(gfx: &Rc<Gfx>, r: RECT, dark: bool, solid: Color) -> Result<Window> {
        let h = unsafe {
            let hi = GetModuleHandleW(None)?;
            let style = WS_OVERLAPPEDWINDOW;
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
                win::FRAME,
                &HSTRING::from(tr("Settings")),
                style,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                None,
                None,
                Some(hi.into()),
                None,
            )?
        };
        Self::inside(gfx, id(h), dark, solid).inspect_err(|_| win::destroy(id(h)))
    }
    fn inside(gfx: &Rc<Gfx>, h: isize, dark: bool, solid: Color) -> Result<Window> {
        // Before it is shown, or the bar has taken it for one of the others of Smooth.
        let me = std::env::current_exe().map(|p| format!("\"{}\"", p.display())).unwrap_or_default();
        smooth_platform::wins::own_app(h, smooth_core::frame::ID, &me, tr("Settings"))?;
        let w = hwnd(h);
        unsafe {
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(w, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            // Its shadow and its outline stay with Windows, though Windows draws nothing else of the frame.
            let _ = DwmExtendFrameIntoClientArea(w, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
            let _ = SetWindowPos(w, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(w, false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let floor = c.CreateSpriteVisual()?;
        floor.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        let holder = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&floor)?;
        root.Children()?.InsertAtTop(&holder)?;
        let window = Window { hwnd: h, _target: target, floor, holder, icons: [icon(w, SM_CXSMICON), icon(w, SM_CXICON)] };
        for (k, i) in [(ICON_SMALL, window.icons[0]), (ICON_BIG, window.icons[1])] {
            unsafe { SendMessageW(w, WM_SETICON, Some(WPARAM(k as usize)), Some(LPARAM(i.0 as isize))) };
        }
        window.theme(gfx, dark, solid)?;
        Ok(window)
    }
    /// The colours of the settings: of the frame Windows draws, and of what shows before the page.
    pub fn theme(&self, gfx: &Gfx, dark: bool, solid: Color) -> Result<()> {
        let dark = BOOL(dark as i32);
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd(self.hwnd), DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        }
        self.floor.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(solid))?)
    }
    /// In another language.
    pub fn title(&self, s: &str) {
        unsafe {
            let _ = SetWindowTextW(hwnd(self.hwnd), &HSTRING::from(s));
        }
    }
    /// Show it for the first time. `keys`: give it the keyboard, as whoever asked for it expects.
    pub fn show(&self, maximized: bool, keys: bool) {
        let how = match (maximized, keys) {
            (true, _) => SW_SHOWMAXIMIZED,
            (false, true) => SW_SHOWNORMAL,
            (false, false) => SW_SHOWNOACTIVATE,
        };
        unsafe {
            let _ = ShowWindow(hwnd(self.hwnd), how);
        }
        if keys {
            self.front();
        }
    }
    /// Bring it back if it was minimised, and to the front with the keyboard.
    pub fn front(&self) {
        let w = hwnd(self.hwnd);
        unsafe {
            if IsIconic(w).as_bool() {
                let _ = ShowWindow(w, SW_RESTORE);
            }
            smooth_platform::util::foreground(w);
            let _ = SetFocus(Some(w));
        }
    }
    pub fn minimize(&self) {
        unsafe {
            let _ = ShowWindow(hwnd(self.hwnd), SW_MINIMIZE);
        }
    }
    /// Fill the screen, or come back from that.
    pub fn toggle(&self) {
        unsafe {
            let _ = ShowWindow(hwnd(self.hwnd), if self.maximized() { SW_RESTORE } else { SW_MAXIMIZE });
        }
    }
    pub fn minimized(&self) -> bool {
        unsafe { IsIconic(hwnd(self.hwnd)).as_bool() }
    }
    pub fn maximized(&self) -> bool {
        unsafe { IsZoomed(hwnd(self.hwnd)).as_bool() }
    }
    /// It lies in one half or a corner of the screen, where Windows put it, or fills it: then dragging its title makes it
    /// smaller first.
    pub fn arranged(&self) -> bool {
        self.maximized() || win::is_arranged(self.hwnd)
    }
    pub fn focused(&self) -> bool {
        unsafe { GetForegroundWindow() == hwnd(self.hwnd) }
    }
    /// Where the window is, in pixels of the desktop.
    pub fn rect(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd(self.hwnd), &mut r);
        }
        r
    }
    /// What it shows, in pixels of the desktop. Smaller than `rect` only while it fills the screen.
    pub fn client(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd(self.hwnd), &mut r);
            let mut corners = [POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom }];
            MapWindowPoints(Some(hwnd(self.hwnd)), None, &mut corners);
            RECT { left: corners[0].x, top: corners[0].y, right: corners[1].x, bottom: corners[1].y }
        }
    }
    /// Move and size it, as when one of its edges is dragged.
    pub fn place(&self, r: RECT) {
        unsafe {
            let _ = SetWindowPos(hwnd(self.hwnd), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    /// Where the page lies: its screen's corner, from the corner of the window.
    pub fn hang(&self, x: f32, y: f32) -> Result<()> {
        self.holder.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })
    }
    /// A window that fills the screen gets smaller under the pointer and is then dragged on by Windows, all in one go: Windows
    /// must not play its own animation in between.
    pub fn restore_at(&self, r: RECT) {
        let w = hwnd(self.hwnd);
        let quiet = |on: bool| unsafe {
            let on = BOOL(on as i32);
            let _ = DwmSetWindowAttribute(w, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4);
        };
        quiet(true);
        unsafe {
            let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let _ = GetWindowPlacement(w, &mut p);
            p.showCmd = SW_SHOWNORMAL.0 as u32;
            let _ = SetWindowPlacement(w, &p);
            let _ = SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        quiet(false);
    }
    /// Let Windows drag it on from here, as if its title had just been pressed.
    pub fn drag_on(&self) {
        unsafe {
            let _ = ReleaseCapture();
            // SC_MOVE | HTCAPTION
            let _ = PostMessageW(Some(hwnd(self.hwnd)), WM_SYSCOMMAND, WPARAM(0xF012), LPARAM(0));
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        win::destroy(self.hwnd);
        for i in self.icons {
            if !i.is_invalid() {
                unsafe {
                    let _ = DestroyIcon(i);
                }
            }
        }
    }
}

/// Pixels of the desktop as the decisions in `smooth_core::frame` take them.
pub fn exact(r: RECT) -> Rect {
    rect(r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}
/// And back, to the pixel.
pub fn whole(r: Rect) -> RECT {
    let (x, y) = (r.x.round() as i32, r.y.round() as i32);
    RECT { left: x, top: y, right: x + r.w.round() as i32, bottom: y + r.h.round() as i32 }
}
/// The room for windows on a screen: what the taskbar and the bars leave of it.
pub fn room(monitor: isize) -> Rect {
    let whole_screen = || smooth_platform::util::monitors().into_iter().find(|m| m.id == monitor).map(|m| (m.x, m.y, m.x + m.w, m.y + m.h));
    let (l, t, r, b) = smooth_platform::taskbar::work_area(monitor).or_else(whole_screen).unwrap_or((0, 0, 1280, 800));
    exact(RECT { left: l, top: t, right: r, bottom: b })
}

/// The gear as an icon of that size of the screen the window is on.
fn icon(w: HWND, size: SYSTEM_METRICS_INDEX) -> HICON {
    let n = unsafe { GetSystemMetricsForDpi(size, GetDpiForWindow(w)) }.max(16) as u32;
    image::sign(GEAR, n).and_then(|p| image::to_hicon(&p)).unwrap_or_default()
}
