//! Windows implementation. This is the only file with unsafe code.
//!
//! A hidden window receives the tray clicks, the device events and the news from the device
//! thread. It lives on the main thread, so whichever message loop is running there serves it:
//! [`run_until`] while the application is only in the tray, and the window's own otherwise.
//!
//! Every event is first posted to the hidden window and handled when that message comes out
//! of the queue. Windows may deliver messages in the middle of many calls, and this way the
//! handler is never entered twice.

#![allow(unsafe_code)]

use super::{
    Event,
    icon::{self, Look},
};
use glorious_control::device::detection;
use std::{cell::RefCell, ffi::c_void, mem, path::PathBuf, ptr};
use windows_sys::Win32::{
    Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID,
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::Dialogs::{
            GetOpenFileNameW, GetSaveFileNameW, OFN_DONTADDTORECENT, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
            OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        Shell::{
            NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_ERROR, NIIF_WARNING, NIM_ADD, NIM_DELETE,
            NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONSHOW, NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFY_ICON_MESSAGE,
            NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            AllowSetForegroundWindow, AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW,
            DBT_DEVICEARRIVAL, DBT_DEVICEREMOVECOMPLETE, DBT_DEVTYP_DEVICEINTERFACE, DEV_BROADCAST_DEVICEINTERFACE_W,
            DEV_BROADCAST_HDR, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow,
            DispatchMessageW, FindWindowW, GetCursorPos, GetMessageW, GetSystemMetrics, HICON, MB_ICONERROR, MB_OK,
            MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PBT_APMRESUMEAUTOMATIC, PostMessageW, RegisterClassW,
            RegisterDeviceNotificationW, RegisterWindowMessageW, SM_CXSMICON, SetForegroundWindow, TPM_NONOTIFY,
            TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_APP, WM_CONTEXTMENU, WM_DEVICECHANGE,
            WM_ENDSESSION, WM_NULL, WM_POWERBROADCAST, WNDCLASSW,
        },
    },
};

/// Posted to the hidden window. `wParam` is one of the `CODE_` values.
const WM_EVENT: u32 = WM_APP + 1;
/// Sent by the shell when something happens to the tray icon.
const WM_TRAY: u32 = WM_APP + 2;

const CODE_OPEN: usize = 1;
const CODE_QUIT: usize = 2;
const CODE_DEVICE_CHANGED: usize = 3;
const CODE_DEVICE_STATE: usize = 4;
const CODE_MENU: usize = 5;
const CODE_RESTORE_TRAY: usize = 6;

const TRAY_ID: u32 = 1;
/// Longest device path worth looking at, in UTF-16 units.
const PATH_MAX: usize = 1024;

type Handler = Box<dyn FnMut(Event)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    /// Sent to every window when Explorer starts again, and with it an empty tray.
    static TASKBAR_CREATED: u32 = {
        let name = wide("TaskbarCreated");
        // SAFETY: `name` ends in zero and outlives the call.
        unsafe { RegisterWindowMessageW(name.as_ptr()) }
    };
}

/// UTF-16 ending in zero, as Windows wants it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|unit| *unit != 0).chain([0]).collect()
}

/// Copies `text` to a fixed field, cut if needed. The last unit is always zero.
fn copy_wide(text: &str, field: &mut [u16]) {
    field.fill(0);
    let room = field.len().saturating_sub(1);
    for (to, from) in field.iter_mut().zip(text.encode_utf16().take(room)) {
        *to = from;
    }
}

/// Keeps other copies from starting. Windows releases it when the process ends.
pub struct Instance {
    class: Vec<u16>,
}

impl Instance {
    /// `None` if a copy with this name is already running.
    pub fn acquire(name: &str) -> Option<Self> {
        let mutex = wide(&format!("Local\\{name}"));
        // SAFETY: `mutex` ends in zero and outlives the call; the attributes may be null.
        // The handle is kept open on purpose until the process ends.
        let (handle, error) = unsafe { (CreateMutexW(ptr::null(), 0, mutex.as_ptr()), GetLastError()) };
        (!handle.is_null() && error != ERROR_ALREADY_EXISTS).then(|| Self { class: wide(name) })
    }

    /// Asks the running copy to show its window.
    pub fn show_running(name: &str) {
        let class = wide(name);
        // SAFETY: `class` ends in zero and outlives the call. The message has no pointers, so
        // it is harmless even if the window is gone by then.
        unsafe {
            let window = FindWindowW(class.as_ptr(), ptr::null());
            if !window.is_null() {
                AllowSetForegroundWindow(u32::MAX);
                PostMessageW(window, WM_EVENT, CODE_OPEN, 0);
            }
        }
    }
}

/// The hidden window with its tray icon.
pub struct Shell {
    window: HWND,
}

impl Shell {
    /// Has to be created and used on the main thread.
    pub fn new(instance: &Instance) -> Result<Self, String> {
        let class = &instance.class;
        // SAFETY: a null name asks for the handle of this executable.
        let module = unsafe { GetModuleHandleW(ptr::null()) };
        let definition = WNDCLASSW {
            lpfnWndProc: Some(window_procedure),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        // SAFETY: `definition` and the class name it points to outlive the calls, and
        // `window_procedure` has the signature Windows expects. The window is a normal one
        // that is never shown: message-only windows do not get `TaskbarCreated`.
        let window = unsafe {
            RegisterClassW(&definition);
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                module,
                ptr::null(),
            )
        };
        if window.is_null() {
            return Err(last_error("the hidden window could not be created"));
        }
        let shell = Self { window };
        shell.watch_devices()?;
        TRAY.set(Some(Tray::new(window)));
        Ok(shell)
    }

    fn watch_devices(&self) -> Result<(), String> {
        let filter = DEV_BROADCAST_DEVICEINTERFACE_W {
            dbcc_size: mem::size_of::<DEV_BROADCAST_DEVICEINTERFACE_W>() as u32,
            dbcc_devicetype: DBT_DEVTYP_DEVICEINTERFACE,
            dbcc_classguid: GUID_DEVINTERFACE_HID,
            ..Default::default()
        };
        // SAFETY: `filter` has the size it declares and outlives the call. The registration
        // ends with the window.
        let registration = unsafe {
            RegisterDeviceNotificationW(self.window as HANDLE, (&raw const filter).cast(), DEVICE_NOTIFY_WINDOW_HANDLE)
        };
        if registration.is_null() { Err(last_error("device events are not available")) } else { Ok(()) }
    }

    /// Lets another thread announce news.
    pub fn waker(&self) -> Waker {
        Waker(self.window as usize)
    }

    pub fn set_tray(&self, look: Look, tooltip: &str) {
        TRAY.with_borrow_mut(|tray| {
            if let Some(tray) = tray {
                tray.set(look, tooltip);
            }
        });
    }

    /// Shows a native Windows notification.
    pub fn notify(&self, title: &str, text: &str, urgent: bool) {
        TRAY.with_borrow(|tray| {
            if let Some(tray) = tray {
                tray.notify(title, text, urgent);
            }
        });
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        TRAY.set(None);
        // SAFETY: the window belongs to this thread and is destroyed only here.
        unsafe { DestroyWindow(self.window) };
    }
}

pub struct Waker(usize);

impl Waker {
    pub fn device_state(&self) {
        post(self.0 as HWND, CODE_DEVICE_STATE);
    }
}

fn post(window: HWND, code: usize) {
    // SAFETY: the message has no pointers. Posting is allowed from any thread, and to a
    // window that no longer exists it just fails.
    unsafe { PostMessageW(window, WM_EVENT, code, 0) };
}

/// Sets what is called for each event, on the main thread.
pub fn set_handler(handler: impl FnMut(Event) + 'static) {
    HANDLER.set(Some(Box::new(handler)));
}

pub fn clear_handler() {
    HANDLER.set(None);
}

fn dispatch(event: Event) {
    HANDLER.with(|handler| match handler.try_borrow_mut() {
        Ok(mut handler) => {
            if let Some(handler) = handler.as_mut() {
                handler(event);
            }
        }
        Err(_) => log::error!("event=nested_event event={event:?}"),
    });
}

/// Waits for messages, without using any CPU, until `done` is true after one of them.
pub fn run_until(done: impl Fn() -> bool) {
    let mut message = MSG::default();
    while !done() {
        // SAFETY: `message` is valid for writing, and what is dispatched is what Windows
        // stored in it.
        unsafe {
            if GetMessageW(&mut message, ptr::null_mut(), 0, 0) < 0 {
                log::error!("event=message_loop_failed");
                return;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Called by Windows for each message to the hidden window.
///
/// # Safety
///
/// Only Windows may call it, with the arguments that go with each message.
unsafe extern "system" fn window_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_EVENT => match wparam {
            CODE_OPEN => dispatch(Event::OpenWindow),
            CODE_QUIT => dispatch(Event::Quit),
            CODE_DEVICE_CHANGED => dispatch(Event::DeviceChanged),
            CODE_DEVICE_STATE => dispatch(Event::DeviceState),
            CODE_MENU => show_menu(window),
            CODE_RESTORE_TRAY => TRAY.with_borrow_mut(|tray| {
                if let Some(tray) = tray {
                    tray.add();
                }
            }),
            _ => {}
        },
        // With version 4 of the protocol, the low word says what happened.
        WM_TRAY => match lparam as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => post(window, CODE_OPEN),
            WM_CONTEXTMENU => post(window, CODE_MENU),
            NIN_BALLOONSHOW => log::debug!("event=notification_shown"),
            _ => {}
        },
        WM_DEVICECHANGE => {
            let is_change = matches!(wparam as u32, DBT_DEVICEARRIVAL | DBT_DEVICEREMOVECOMPLETE);
            // SAFETY: for these two events `lparam` comes from Windows and points to the
            // device's description, valid until this function returns.
            let path = if is_change { unsafe { device_path(lparam) } } else { None };
            if path.is_some_and(|path| detection::is_mouse_path(&path)) {
                post(window, CODE_DEVICE_CHANGED);
            }
            return 1;
        }
        WM_POWERBROADCAST if wparam as u32 == PBT_APMRESUMEAUTOMATIC => {
            post(window, CODE_DEVICE_CHANGED);
            return 1;
        }
        WM_ENDSESSION if wparam != 0 => dispatch(Event::SessionEnding),
        _ if message == TASKBAR_CREATED.with(|id| *id) => post(window, CODE_RESTORE_TRAY),
        // SAFETY: the arguments are the ones Windows gave.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

/// `NIN_SELECT` with the keyboard: `NIN_SELECT | NINF_KEY`.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

/// # Safety
///
/// `lparam` must be zero or point to a `DEV_BROADCAST_HDR` followed by as many bytes as it
/// declares.
unsafe fn device_path(lparam: LPARAM) -> Option<String> {
    let header = lparam as *const DEV_BROADCAST_HDR;
    if header.is_null() {
        return None;
    }
    // SAFETY: not null, and valid as the caller promises.
    let (kind, size) = unsafe { ((*header).dbch_devicetype, (*header).dbch_size as usize) };
    let name_at = mem::offset_of!(DEV_BROADCAST_DEVICEINTERFACE_W, dbcc_name);
    if kind != DBT_DEVTYP_DEVICEINTERFACE || size <= name_at {
        return None;
    }
    let length = ((size - name_at) / 2).min(PATH_MAX);
    // SAFETY: the name starts at `name_at`, an even offset, and `length` units of it are
    // inside the `size` bytes that the caller promises.
    let name = unsafe { std::slice::from_raw_parts(header.byte_add(name_at).cast::<u16>(), length) };
    Some(until_zero(name))
}

fn until_zero(units: &[u16]) -> String {
    let end = units.iter().position(|unit| *unit == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

fn show_menu(window: HWND) {
    let (open, quit) = (wide("Open"), wide("Quit"));
    let mut cursor = POINT::default();
    // SAFETY: the texts end in zero and outlive the menu, `cursor` is valid for writing, and
    // the menu is destroyed once. The window has to be in front for the menu to close when
    // the user clicks elsewhere, and the empty message makes that work a second time.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, CODE_OPEN, open.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, CODE_QUIT, quit.as_ptr());
        GetCursorPos(&mut cursor);
        SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, cursor.x, cursor.y, 0, window, ptr::null());
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    if chosen > 0 {
        post(window, chosen as usize);
    }
}

struct Tray {
    window: HWND,
    look: Look,
    tooltip: String,
    icon: HICON,
}

impl Tray {
    fn new(window: HWND) -> Self {
        let look = Look::Disconnected;
        let mut tray = Self { window, look, tooltip: "Glorious Control".into(), icon: load_icon(look) };
        tray.add();
        tray
    }

    fn data(&self, flags: u32) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: TRAY_ID,
            uFlags: flags,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        copy_wide(&self.tooltip, &mut data.szTip);
        data
    }

    fn send(message: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
        // SAFETY: `data` has the size it declares and outlives the call.
        let done = unsafe { Shell_NotifyIconW(message, data) } != 0;
        if !done {
            log::warn!("event=tray_failed message={message}");
        }
        done
    }

    fn add(&mut self) {
        let mut data = self.data(NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP);
        if Self::send(NIM_ADD, &data) {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Self::send(NIM_SETVERSION, &data);
        }
    }

    fn set(&mut self, look: Look, tooltip: &str) {
        if self.look == look && self.tooltip == tooltip {
            return;
        }
        let old = mem::replace(&mut self.icon, load_icon(look));
        self.look = look;
        tooltip.clone_into(&mut self.tooltip);
        Self::send(NIM_MODIFY, &self.data(NIF_ICON | NIF_TIP | NIF_SHOWTIP));
        // SAFETY: `old` was created by `load_icon`, and the tray no longer uses it.
        unsafe { DestroyIcon(old) };
    }

    fn notify(&self, title: &str, text: &str, urgent: bool) {
        let mut data = self.data(NIF_INFO);
        copy_wide(title, &mut data.szInfoTitle);
        copy_wide(text, &mut data.szInfo);
        data.dwInfoFlags = if urgent { NIIF_ERROR } else { NIIF_WARNING };
        Self::send(NIM_MODIFY, &data);
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        Self::send(NIM_DELETE, &self.data(0));
        // SAFETY: created by `load_icon` and no longer used by the tray.
        unsafe { DestroyIcon(self.icon) };
    }
}

/// Null if it fails, which the tray shows as an empty space.
fn load_icon(look: Look) -> HICON {
    // SAFETY: no pointers involved.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 128);
    let bytes = icon::to_resource(&icon::draw(size as u32, look));
    const FORMAT_VERSION: u32 = 0x0003_0000;
    // SAFETY: `bytes` is a complete icon of the given length and outlives the call.
    unsafe { CreateIconFromResourceEx(bytes.as_ptr(), bytes.len() as u32, 1, FORMAT_VERSION, size, size, 0) }
}

/// Asks for a profile to open. Blocks its thread until the user answers.
pub fn ask_file_to_open() -> Option<PathBuf> {
    file_dialog("Import profile", "", OFN_FILEMUSTEXIST, |dialog| {
        // SAFETY: `file_dialog` passes a complete structure whose buffers outlive the call.
        unsafe { GetOpenFileNameW(dialog) != 0 }
    })
}

/// Asks where to save a profile. Blocks its thread until the user answers.
pub fn ask_file_to_save(suggested: &str) -> Option<PathBuf> {
    file_dialog("Export profile", suggested, OFN_OVERWRITEPROMPT, |dialog| {
        // SAFETY: `file_dialog` passes a complete structure whose buffers outlive the call.
        unsafe { GetSaveFileNameW(dialog) != 0 }
    })
}

fn file_dialog(
    title: &str,
    suggested: &str,
    flags: u32,
    show: impl FnOnce(&mut OPENFILENAMEW) -> bool,
) -> Option<PathBuf> {
    // Pairs of name and pattern, each ending in zero, and one more zero at the end.
    let filter: Vec<u16> = "Mouse profile (*.toml)\0*.toml\0\0".encode_utf16().collect();
    let (title, extension) = (wide(title), wide("toml"));
    let mut file = vec![0; 32 * 1024];
    copy_wide(suggested, &mut file);
    let mut dialog = OPENFILENAMEW {
        lStructSize: mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: flags | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT | OFN_HIDEREADONLY,
        ..Default::default()
    };
    show(&mut dialog).then(|| PathBuf::from(until_zero(&file)))
}

/// For errors that leave nowhere else to show them.
pub fn show_error(text: &str) {
    let (title, text) = (wide("Glorious Control"), wide(text));
    // SAFETY: both texts end in zero and outlive the call.
    unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

fn last_error(what: &str) -> String {
    format!("{what}: {}", std::io::Error::last_os_error())
}

const _: () = {
    // `Waker` carries the window as a number to cross threads.
    assert!(mem::size_of::<HWND>() == mem::size_of::<usize>());
    assert!(mem::size_of::<*const c_void>() == 8);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_fields_always_end_in_zero() {
        let mut field = [7; 4];
        copy_wide("abcdef", &mut field);
        assert_eq!(field, [97, 98, 99, 0]);
        copy_wide("", &mut field);
        assert_eq!(field, [0; 4]);
        assert_eq!(wide("a\0b"), [97, 98, 0]);
    }

    /// A description like the ones Windows sends, declaring `size` bytes.
    fn announce(name: &str, kind: u32, size: Option<u32>) -> Option<String> {
        #[repr(C)]
        struct Announcement {
            header: [u32; 3],
            class: [u32; 4],
            name: [u16; 200],
        }
        let mut announcement = Announcement { header: [0; 3], class: [0; 4], name: [0; 200] };
        copy_wide(name, &mut announcement.name);
        announcement.header = [size.unwrap_or(mem::size_of::<Announcement>() as u32), kind, 0];
        // SAFETY: `announcement` holds at least the bytes it declares and outlives the call.
        unsafe { device_path((&raw const announcement) as LPARAM) }
    }

    #[test]
    fn device_announcements() {
        let path = r"\\?\HID#VID_258A&PID_2012&MI_02#8&1&0&0000#{4d1e55b2}";
        assert_eq!(announce(path, DBT_DEVTYP_DEVICEINTERFACE, None).as_deref(), Some(path));
        assert_eq!(announce(path, DBT_DEVTYP_DEVICEINTERFACE, Some(28)), None);
        assert_eq!(announce(path, DBT_DEVTYP_DEVICEINTERFACE, Some(0)), None);
        assert_eq!(announce(path, DBT_DEVTYP_DEVICEINTERFACE, Some(34)).as_deref(), Some(r"\\?"));
        assert_eq!(announce(path, 2, None), None);
        // SAFETY: zero is allowed.
        assert_eq!(unsafe { device_path(0) }, None);
    }

    #[test]
    fn icons_load_at_every_size() {
        for look in [Look::App, Look::Disconnected, Look::Battery { percent: 50, charging: false, low: false }] {
            let icon = load_icon(look);
            assert!(!icon.is_null());
            // SAFETY: just created, and not used anywhere.
            unsafe { DestroyIcon(icon) };
        }
    }
}
