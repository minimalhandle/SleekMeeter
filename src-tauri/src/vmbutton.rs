//! The Sleekmeeter button on Voicemeeter Potato's own window, which opens the mixer.
//!
//! Voicemeeter 3.1.2.9 lets an API app put two buttons above Potato's FX buttons
//! (VBVMR_SetCustomButton). A click posts WM_COMMAND to a window we name, so this keeps a
//! hidden window on its own thread to receive it and bring the mixer forward.
//! Voicemeeter forgets the button when it closes, so it's set again on every connect.

use crate::vm::Api;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

/// Which of Potato's two custom buttons we use.
const INDEX: i32 = 0;
/// The WM_COMMAND id Voicemeeter posts back when the button is clicked.
const COMMAND_ID: i32 = 0x5EE1;
/// Potato's custom buttons fit about 11 characters; "Open Sleekmeeter" was cut off at both ends.
const LABEL: &str = "Sleekmeeter";

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The message window's handle, 0 until its thread has made it.
static HWND: AtomicIsize = AtomicIsize::new(0);
/// The window couldn't be made, so there's nothing to wait for.
static FAILED: AtomicBool = AtomicBool::new(false);
/// When the last click was handled (ms), so a press and its release open the mixer once.
static LAST_CLICK: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Make the message window. Call once at startup.
pub fn start(app: &AppHandle) {
    let _ = APP.set(app.clone());
    #[cfg(windows)]
    std::thread::Builder::new()
        .name("vm-button".into())
        .spawn(window_thread)
        .map_err(|_| FAILED.store(true, Ordering::Relaxed))
        .ok();
}

/// The message window's handle, waiting up to `limit` for its thread to make it. 0 if it didn't.
fn window_handle(limit: Duration) -> isize {
    let until = Instant::now() + limit;
    loop {
        let hwnd = HWND.load(Ordering::Relaxed);
        if hwnd != 0 || FAILED.load(Ordering::Relaxed) || Instant::now() >= until {
            return hwnd;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Show or remove the button to match `on`. Only Potato has custom buttons, and only from
/// Voicemeeter 3.1.2.9; on anything else this does nothing.
pub fn sync(api: &Api, edition: i32, on: bool) {
    if edition != 3 {
        return;
    }
    let result = if on {
        // Right after Sleekmeeter starts, Voicemeeter can connect before the window thread
        // has made its window. Wait for it: it takes milliseconds.
        let hwnd = window_handle(Duration::from_secs(3));
        if hwnd == 0 {
            log_warn!("The window for the Sleekmeeter button in Voicemeeter wasn't ready");
            return;
        }
        api.set_custom_button(INDEX, 1, LABEL, hwnd as *mut _, COMMAND_ID)
    } else {
        api.set_custom_button(INDEX, -1, "", std::ptr::null_mut(), 0)
    };
    match result {
        None => {}
        Some(Ok(())) if on => {
            log_info!("Added the Sleekmeeter button to Voicemeeter")
        }
        Some(Ok(())) => log_info!("Removed the Sleekmeeter button from Voicemeeter"),
        Some(Err(e)) => log_warn!("Couldn't set the Sleekmeeter button in Voicemeeter: {e}"),
    }
}

fn clicked() {
    let now = now_ms();
    if now.saturating_sub(LAST_CLICK.swap(now, Ordering::Relaxed)) < 600 {
        return;
    }
    if let Some(app) = APP.get() {
        log_info!("Sleekmeeter button clicked in Voicemeeter");
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || crate::show_main(&handle));
    }
}

#[cfg(windows)]
fn window_thread() {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassW, MSG, WM_COMMAND, WNDCLASSW,
        WS_EX_TOOLWINDOW, WS_POPUP,
    };
    let class: Vec<u16> = "SleekmeeterVmButton\0".encode_utf16().collect();
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // A plain top-level window that is never shown, rather than a message-only window
        // (HWND_MESSAGE), in case Voicemeeter checks the handle like a normal window.
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            log_warn!("Couldn't make the window for the Sleekmeeter button in Voicemeeter");
            FAILED.store(true, Ordering::Relaxed);
            return;
        }
        HWND.store(hwnd as isize, Ordering::Relaxed);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            // Potato 3.1.3.3 posts each click to the window (lParam 1, once per click), so
            // wndproc gets it. The API doc says "in the thread associated with" the window,
            // so a click posted to the thread instead, which has no window, is caught here.
            if msg.hwnd.is_null() && msg.message == WM_COMMAND {
                if (msg.wParam & 0xFFFF) as i32 == COMMAND_ID {
                    clicked();
                }
                continue;
            }
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn wndproc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_COMMAND};
    if msg == WM_COMMAND && (wparam & 0xFFFF) as i32 == COMMAND_ID {
        clicked();
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
