//! The setup window: frameless, DPI-aware, painted from [`crate::ui`].

use std::mem::{size_of, zeroed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, ScreenToClient, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::install::{self, to_wide, Options};
use crate::strings::Strings;
use crate::ui::{Command, Job, Screen, Ui, HEIGHT, WIDTH};

const FRAME_MS: u32 = 16;
const TIMER: usize = 1;

enum Event {
    Progress(f32, String),
    Done(Result<(), String>),
}

struct App {
    ui: Ui,
    s: &'static Strings,
    scale: f32,
    last: Instant,
    /// The updater started this setup: keep shortcuts as they are.
    auto_update: bool,
    sender: Sender<Event>,
    receiver: Receiver<Event>,
}

unsafe fn app<'a>(hwnd: HWND) -> Option<&'a mut App> {
    (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App).as_mut()
}

impl App {
    fn start(&mut self, job: Job) {
        self.ui.begin(job);
        let (sender, s) = (self.sender.clone(), self.s);
        let remove_data = self.ui.remove_data;
        let options = if self.auto_update { Options::update() } else { Options { shortcuts: Some((self.ui.desktop, self.ui.start_menu)), wait_for_exit: false } };
        std::thread::spawn(move || {
            let report = |percent: i32, status: &str| {
                let _ = sender.send(Event::Progress(percent as f32, status.to_owned()));
            };
            let result = match job {
                Job::Uninstall => install::perform_uninstall(remove_data, s, report),
                Job::Install | Job::Update => install::perform_install(options, s, report),
            };
            let _ = sender.send(Event::Done(result));
        });
    }

    unsafe fn run(&mut self, hwnd: HWND, command: Command) {
        match command {
            Command::None => {}
            Command::Minimize => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            Command::Close => {
                let _ = DestroyWindow(hwnd);
            }
            Command::Install => {
                let job = if install::is_installed() { Job::Update } else { Job::Install };
                self.start(job);
            }
            Command::Uninstall => self.start(Job::Uninstall),
            Command::OpenAndClose => {
                install::launch_client();
                let _ = DestroyWindow(hwnd);
            }
        }
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                Event::Progress(percent, status) => self.ui.progress(percent, &status),
                Event::Done(result) => self.ui.finish(result),
            }
        }
        let mut cursor = POINT::default();
        let over = GetCursorPos(&mut cursor).is_ok() && WindowFromPoint(cursor) == hwnd;
        self.ui.hover = if over && ScreenToClient(hwnd, &mut cursor).as_bool() { self.hit(cursor.x, cursor.y) } else { None };
        let command = self.ui.tick(dt);
        if IsIconic(hwnd).as_bool() {
            self.run(hwnd, command);
            return;
        }
        let _ = InvalidateRect(Some(hwnd), None, false);
        self.run(hwnd, command);
    }

    fn hit(&self, x: i32, y: i32) -> Option<crate::ui::Hit> {
        self.ui.hit(x as f32 / self.scale, y as f32 / self.scale)
    }

    unsafe fn paint(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut pixmap = self.ui.render(self.scale);
        let (width, height) = (pixmap.width(), pixmap.height());
        // RGBA to the BGRA order GDI expects.
        for pixel in pixmap.data_mut().chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        SetDIBitsToDevice(hdc, 0, 0, width, height, 0, 0, 0, height, pixmap.data().as_ptr().cast(), &info, DIB_RGB_COLORS);
        let _ = EndPaint(hwnd, &ps);
    }
}

fn point(lparam: LPARAM) -> (i32, i32) {
    ((lparam.0 & 0xFFFF) as i16 as i32, ((lparam.0 >> 16) & 0xFFFF) as i16 as i32)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(app) = app(hwnd) else { return DefWindowProcW(hwnd, msg, wparam, lparam) };
    match msg {
        WM_TIMER => app.tick(hwnd),
        WM_PAINT => app.paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        // Anything that is not a control drags the window.
        WM_NCHITTEST => {
            let (x, y) = point(lparam);
            let mut p = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut p);
            return LRESULT(if app.hit(p.x, p.y).is_some() { HTCLIENT } else { HTCAPTION } as isize);
        }
        // No maximize on a double click over the drag area.
        WM_NCLBUTTONDBLCLK => {}
        WM_SETCURSOR if (lparam.0 & 0xFFFF) as u32 == HTCLIENT => {
            if let Ok(hand) = LoadCursorW(None, IDC_HAND) {
                SetCursor(Some(hand));
            }
            return LRESULT(1);
        }
        WM_LBUTTONUP => {
            let (x, y) = point(lparam);
            if let Some(hit) = app.hit(x, y) {
                let command = app.ui.activate(hit);
                app.run(hwnd, command);
            }
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            if key == VK_TAB.0 {
                app.ui.focus_next(GetKeyState(VK_SHIFT.0 as i32) < 0);
            } else if key == VK_RETURN.0 || key == VK_SPACE.0 {
                let command = app.ui.press(key == VK_RETURN.0);
                app.run(hwnd, command);
            } else if key == VK_ESCAPE.0 && !app.ui.is_busy() {
                app.run(hwnd, Command::Close);
            }
        }
        WM_DPICHANGED => {
            app.scale = (wparam.0 & 0xFFFF) as f32 / 96.0;
            let r = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_CLOSE => {
            if !app.ui.is_busy() {
                let _ = DestroyWindow(hwnd);
            }
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

pub fn run(s: &'static Strings, uninstall: bool, auto_update: bool) {
    let mut ui = Ui::new(s, install::is_installed(), uninstall);
    if install::is_installed() {
        (ui.desktop, ui.start_menu) = install::existing_shortcuts();
    }
    let (sender, receiver) = channel();
    // SAFETY: single-threaded window code. `app` outlives the message loop and
    // is reachable from `wnd_proc` only through the window's user data.
    unsafe {
        let mut animations = windows::core::BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut animations).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        ui.reduced_motion = !animations.as_bool();

        let scale = GetDpiForSystem().max(96) as f32 / 96.0;
        let app = Box::into_raw(Box::new(App { ui, s, scale, last: Instant::now(), auto_update, sender, receiver }));

        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = to_wide("GuguSetupWindow");
        RegisterClassW(&WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance.into(),
            lpszClassName: PCWSTR(class.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as *const u16)).unwrap_or_default(),
            ..zeroed()
        });
        let size = |scale: f32| ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32);
        let (width, height) = size(scale);
        let title = to_wide("Gugu Client Setup");
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
            ((GetSystemMetrics(SM_CXSCREEN) - width) / 2).max(0),
            ((GetSystemMetrics(SM_CYSCREEN) - height) / 2).max(0),
            width,
            height,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .expect("create setup window");

        let real = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        if real != scale {
            (*app).scale = real;
            let (width, height) = size(real);
            let _ = SetWindowPos(hwnd, None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER);
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
        let corners = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const corners).cast(), size_of::<i32>() as u32);
        if auto_update {
            (*app).start(Job::Update);
        }
        SetTimer(Some(hwnd), TIMER, FRAME_MS, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let app = Box::from_raw(app);
        if app.ui.screen == Screen::Removed {
            install::remove_folder_after_exit();
        }
    }
}
