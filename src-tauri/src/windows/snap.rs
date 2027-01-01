//! The window layouts of Windows 11 that appear when the mouse rests on the maximize button.
//!
//! Windows shows them only over an area that calls itself a maximize button when asked (`HTMAXBUTTON`). The title bar
//! is part of the web page, which cannot do that. So an invisible window lies exactly over the button there, answers the
//! question and passes hovering and clicks on.

use std::{ptr::null, sync::OnceLock};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::WM_MOUSELEAVE,
        Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT},
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, GetClientRect, GetParent, IsZoomed, RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, HTMAXBUTTON, HWND_TOP,
            LWA_ALPHA, SWP_NOACTIVATE, SW_MAXIMIZE, SW_RESTORE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WNDCLASSW,
            WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOREDIRECTIONBITMAP, WS_VISIBLE,
        },
    },
};

/// Size of a title bar button as in `TitleBar.svelte`; maximize is the second one from the right.
const BUTTON: (f64, f64) = (46.0, 32.0);

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy)]
pub struct Snap(HWND);
// SAFETY: The handle is only used for calls that are allowed from any thread.
unsafe impl Send for Snap {}
unsafe impl Sync for Snap {}

fn tell(state: &str) {
    if let Some(app) = APP.get() {
        let _ = app.emit("maximize-button", state);
    }
}

unsafe extern "system" fn answer(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_NCHITTEST => return HTMAXBUTTON as LRESULT,
        WM_NCMOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: The structure is filled in and valid for the call.
            unsafe { TrackMouseEvent(&mut track) };
            tell("hover");
        }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE => tell(""),
        // Windows would otherwise wait for the button to be released itself and draw an old-fashioned one meanwhile.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            tell("press");
            return 0;
        }
        WM_NCLBUTTONUP => {
            // SAFETY: The parent is the main window; it exists as long as this one.
            unsafe {
                let window = GetParent(hwnd);
                ShowWindow(window, if IsZoomed(window) == 0 { SW_MAXIMIZE } else { SW_RESTORE });
            }
            tell("");
            return 0;
        }
        _ => {}
    }
    // SAFETY: Passes on exactly what Windows handed over.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

impl Snap {
    /// Must be called on the thread of the window. `None` if Windows does not play along; then the button of the page
    /// works on its own, just without layouts.
    pub fn attach(window: &WebviewWindow) -> Option<Self> {
        let parent = window.hwnd().ok()?.0.cast();
        let _ = APP.set(window.app_handle().clone());
        let class: Vec<u16> = "GlowpingMaximize\0".encode_utf16().collect();
        // SAFETY: The class name is terminated and lives until the end of the block; `answer` fits the signature.
        let hwnd = unsafe {
            let module = GetModuleHandleW(null());
            let mut info: WNDCLASSW = std::mem::zeroed();
            info.lpfnWndProc = Some(answer);
            info.hInstance = module;
            info.lpszClassName = class.as_ptr();
            RegisterClassW(&info);
            let style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS;
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP,
                class.as_ptr(),
                null(),
                style,
                0,
                0,
                0,
                0,
                parent,
                std::ptr::null_mut(),
                module,
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            hwnd
        };
        let snap = Self(hwnd);
        snap.place(window.scale_factor().unwrap_or(1.0));
        Some(snap)
    }

    /// Without a maximize button there is nothing to lie over.
    pub fn hide(self) {
        // SAFETY: The window belongs to this program.
        unsafe { SetWindowPos(self.0, HWND_TOP, 0, 0, 0, 0, SWP_NOACTIVATE) };
    }

    /// Moves it back over the button after the window has changed its size.
    pub fn place(self, scale: f64) {
        let (width, height) = ((BUTTON.0 * scale).round() as i32, (BUTTON.1 * scale).round() as i32);
        let mut area = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: Both windows belong to this program.
        unsafe {
            GetClientRect(GetParent(self.0), &mut area);
            SetWindowPos(self.0, HWND_TOP, area.right - 2 * width, 0, width, height, SWP_NOACTIVATE);
        }
    }
}
