use anyhow::{ensure, Result};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use winapi::shared::minwindef::{LPARAM, LRESULT, UINT, WPARAM};
use winapi::shared::windef::HWND;
use winapi::um::consoleapi::GetConsoleMode;
use winapi::um::libloaderapi::GetModuleHandleW;
use winapi::um::processenv::GetStdHandle;
use winapi::um::shellapi::*;
use winapi::um::winbase::STD_OUTPUT_HANDLE;
use winapi::um::wincon::{FreeConsole, GetConsoleProcessList};
use winapi::um::winnt::REG_SZ;
use winapi::um::winreg::*;
use winapi::um::winuser::*;

const TRAY_EVENT: UINT = WM_APP + 1;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

// Explorer gives a console executable its own console. Keep shell sessions
// and redirected output on the one-shot CLI path.
pub fn desktop_launch() -> bool {
    unsafe {
        let mut ids = [0; 2];
        let mut mode = 0;
        GetConsoleMode(GetStdHandle(STD_OUTPUT_HANDLE), &mut mode) != 0
            && GetConsoleProcessList(ids.as_mut_ptr(), 2) == 1
    }
}

unsafe fn notify(hwnd: HWND, action: UINT) -> bool {
    let mut icon: NOTIFYICONDATAW = std::mem::zeroed();
    icon.cbSize = std::mem::size_of_val(&icon) as u32;
    icon.hWnd = hwnd;
    icon.uID = 1;
    if action == NIM_ADD {
        icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        icon.uCallbackMessage = TRAY_EVENT;
        icon.hIcon = LoadIconW(GetModuleHandleW(null()), MAKEINTRESOURCEW(2));
        if icon.hIcon.is_null() {
            icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let mut tip = [0; 128];
        let label = wide("UColor — Pick a Color");
        tip[..label.len()].copy_from_slice(&label);
        icon.szTip = tip;
    }
    Shell_NotifyIconW(action, &mut icon) != 0
}

const LOGIN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

unsafe fn login_enabled() -> bool {
    let mut size = 0;
    RegGetValueW(
        HKEY_CURRENT_USER,
        wide(LOGIN_KEY).as_ptr(),
        wide("UColor").as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        null_mut(),
        &mut size,
    ) == 0
}

unsafe fn toggle_login() -> Result<()> {
    let key = wide(LOGIN_KEY);
    let name = wide("UColor");
    let status = if login_enabled() {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
    } else {
        use std::os::windows::ffi::OsStrExt;
        let path = std::env::current_exe()?;
        let command: Vec<u16> = "\""
            .encode_utf16()
            .chain(path.as_os_str().encode_wide())
            .chain("\" --tray\0".encode_utf16())
            .collect();
        ensure!(
            command.len() <= 260,
            "UColor path is too long for Windows startup"
        );
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            (command.len() * 2) as u32,
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status).into());
    }
    Ok(())
}

unsafe fn menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    AppendMenuW(menu, MF_STRING, 1, wide("Pick a Color").as_ptr());
    let check = if login_enabled() {
        MF_CHECKED
    } else {
        MF_UNCHECKED
    };
    AppendMenuW(menu, MF_STRING | check, 3, wide("Start at Login").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, 2, wide("Quit UColor").as_ptr());
    let mut p = std::mem::zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd);
    let choice = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    match choice {
        1 => super::start_pick(),
        3 => {
            if let Err(error) = toggle_login() {
                MessageBoxW(
                    hwnd,
                    wide(&error.to_string()).as_ptr(),
                    wide("UColor — Start at Login").as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        2 => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe extern "system" fn events(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        TRAY_EVENT => match l as UINT {
            WM_LBUTTONUP => super::start_pick(),
            WM_RBUTTONUP => menu(hwnd),
            _ => {}
        },
        WM_HOTKEY if w == 1 => super::start_pick(),
        WM_DESTROY => {
            UnregisterHotKey(hwnd, 1);
            notify(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        id if id != 0 && id == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            notify(hwnd, NIM_ADD);
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

pub fn run() -> Result<()> {
    unsafe {
        let name = wide("UColorTray");
        if !FindWindowW(name.as_ptr(), null()).is_null() {
            return Ok(());
        }
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(events);
        class.hInstance = GetModuleHandleW(null());
        class.lpszClassName = name.as_ptr();
        ensure!(
            RegisterClassW(&class) != 0,
            "Could not register UColor tray window"
        );
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            Ordering::Relaxed,
        );
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            class.hInstance,
            null_mut(),
        );
        ensure!(!hwnd.is_null(), "Could not create UColor tray window");
        ensure!(
            notify(hwnd, NIM_ADD),
            "Could not add UColor to the notification area"
        );
        if RegisterHotKey(
            hwnd,
            1,
            (MOD_WIN | MOD_SHIFT | MOD_NOREPEAT) as u32,
            b'K' as u32,
        ) == 0
        {
            eprintln!(
                "Could not register Win+Shift+K: {}",
                std::io::Error::last_os_error()
            );
        }
        if desktop_launch() {
            FreeConsole();
        }
        let mut msg = std::mem::zeroed();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => anyhow::bail!("Could not read tray input"),
                0 => return Ok(()),
                _ => {
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}
